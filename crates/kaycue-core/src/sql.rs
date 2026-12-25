//! The SQL backends. Both databases share one writer, because they differ only in how a few
//! expressions are written.
//!
//! Each plan step becomes one nested subquery. This keeps the meaning of every step separate,
//! and the databases merge the subqueries when they optimize. Inner columns are named `c0`,
//! `c1`, and so on, and user-visible names appear only in the outermost SELECT.

use crate::datetime::format_datetime;
use crate::plan::*;
use crate::types::{ScalarType, Value};

/// A database that KayCue can generate queries for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Dialect {
    /// Postgres 14 or later. Parameters are written `$1`, `$2`, and so on.
    Postgres,
    /// MySQL 8.0.17 or later. Parameters are written `?`.
    MySql,
}

impl Dialect {
    /// The statement that the application must run once on each connection.
    ///
    /// Without it, the database converts some datetimes to its local time zone, and
    /// queries can return wrong results.
    pub fn session_setup(self) -> &'static str {
        match self {
            Dialect::Postgres => "SET TIME ZONE 'UTC'",
            Dialect::MySql => "SET time_zone = '+00:00'",
        }
    }
}

/// One column that the row order depends on, carried under a hidden name.
struct OrderColumn {
    name: String,
    ty: ScalarType,
    descending: bool,
    nulls_first: bool,
}

/// Marks a parameter until the final order is known. Names cannot contain this character.
const PLACEHOLDER: &str = "\0";

struct Writer {
    dialect: Dialect,
    params: Vec<Value>,
}

pub(crate) fn generate(plan: &Plan, dialect: Dialect) -> (String, Vec<Value>) {
    let mut w = Writer { dialect, params: Vec::new() };
    let mut sql = w.scan(plan);
    let mut order: Vec<OrderColumn> = Vec::new();
    // MySQL parameters are positional, so `params` must follow the order of the text. The parts
    // after a subquery can simply append. A SELECT list comes before its subquery, so its
    // parameters are collected separately and placed first.
    for (index, step) in plan.steps.iter().enumerate() {
        let from = format!("({sql}) AS q{index}");
        sql = match step {
            Step::Filter(predicate) => format!("SELECT * FROM {from} WHERE {}", w.truth(predicate)),
            Step::Compute(columns) => {
                let inner = std::mem::take(&mut w.params);
                let list: Vec<_> = columns.iter().map(|(id, e)| format!("{} AS c{id}", w.value(e))).collect();
                w.params.extend(inner);
                format!("SELECT q{index}.*, {} FROM {from}", list.join(", "))
            }
            Step::Sort(keys) => {
                let inner = std::mem::take(&mut w.params);
                let list: Vec<_> =
                    keys.iter().enumerate().map(|(k, key)| format!("{} AS s{index}_{k}", w.value(&key.expr))).collect();
                w.params.extend(inner);
                order = keys
                    .iter()
                    .enumerate()
                    .map(|(k, key)| OrderColumn {
                        name: format!("s{index}_{k}"),
                        ty: key.expr.ty,
                        descending: key.descending,
                        nulls_first: key.nulls_first,
                    })
                    .collect();
                format!("SELECT q{index}.*, {} FROM {from}", list.join(", "))
            }
            Step::Limit(rows) => {
                let limit = w.limit(*rows);
                format!("SELECT * FROM {from}{} LIMIT {limit}", w.order_by(&order))
            }
            Step::Aggregate { keys, aggregates } => {
                order.clear();
                let inner = std::mem::take(&mut w.params);
                let keys: Vec<_> = keys.iter().map(|id| format!("c{id}")).collect();
                let mut list = keys.clone();
                for (id, aggregate) in aggregates {
                    list.push(format!("{} AS c{id}", w.aggregate(aggregate)));
                }
                w.params.extend(inner);
                let group = if keys.is_empty() { String::new() } else { format!(" GROUP BY {}", keys.join(", ")) };
                format!("SELECT {} FROM {from}{group}", list.join(", "))
            }
        };
    }
    let output: Vec<_> = plan.output.iter().map(|c| format!("c{} AS {}", c.id, w.quote(&c.name))).collect();
    let sql = format!("SELECT {} FROM ({sql}) AS q{}{}", output.join(", "), plan.steps.len(), w.order_by(&order));
    (number_placeholders(&sql, dialect), w.params)
}

fn number_placeholders(sql: &str, dialect: Dialect) -> String {
    let mut parts = sql.split(PLACEHOLDER);
    let mut out = parts.next().unwrap_or_default().to_owned();
    for (index, part) in parts.enumerate() {
        match dialect {
            Dialect::Postgres => out.push_str(&format!("${}", index + 1)),
            Dialect::MySql => out.push('?'),
        }
        out.push_str(part);
    }
    out
}

impl Writer {
    fn is_postgres(&self) -> bool {
        self.dialect == Dialect::Postgres
    }

    fn quote(&self, name: &str) -> String {
        match self.dialect {
            Dialect::Postgres => format!("\"{}\"", name.replace('"', "\"\"")),
            Dialect::MySql => format!("`{}`", name.replace('`', "``")),
        }
    }

    /// Reads the table and converts each column to the one form that the rest of the query expects.
    fn scan(&self, plan: &Plan) -> String {
        let columns: Vec<_> = plan
            .scan
            .iter()
            .map(|c| {
                let name = format!("t.{}", self.quote(&c.name));
                let value = match (self.dialect, c.ty) {
                    (_, ScalarType::Long) => name,
                    (Dialect::Postgres, ScalarType::Bool) => name,
                    (Dialect::Postgres, ScalarType::Real) => format!("CAST({name} AS double precision)"),
                    // Casting text to text does nothing, so Postgres can still use an index.
                    (Dialect::Postgres, ScalarType::String) => format!("CAST({name} AS text)"),
                    (Dialect::Postgres, _) => format!("CAST({name} AS timestamptz)"),
                    (Dialect::MySql, ScalarType::Bool) => format!("({name} <> 0)"),
                    (Dialect::MySql, ScalarType::Real) => format!("CAST({name} AS DOUBLE)"),
                    // The default collations ignore case, accents, and trailing spaces.
                    (Dialect::MySql, ScalarType::String) => exact_text(&name),
                    (Dialect::MySql, _) => name,
                };
                format!("{value} AS c{}", c.id)
            })
            .collect();
        let source: Vec<_> = plan.source.iter().map(|part| self.quote(part)).collect();
        format!("SELECT {} FROM {} AS t", columns.join(", "), source.join("."))
    }

    fn param(&mut self, value: Value) -> String {
        self.params.push(value);
        PLACEHOLDER.to_owned()
    }

    fn limit(&mut self, rows: i64) -> String {
        let param = self.param(Value::Long(rows));
        if self.is_postgres() {
            format!("CAST({param} AS bigint)")
        } else {
            param
        }
    }

    fn order_by(&self, order: &[OrderColumn]) -> String {
        let mut keys = Vec::new();
        for column in order {
            let name = &column.name;
            let direction = if column.descending { "DESC" } else { "ASC" };
            if self.is_postgres() {
                // Compare text by code point, like KQL, and not by the database's locale.
                let collate = if column.ty == ScalarType::String { " COLLATE \"C\"" } else { "" };
                let nulls = if column.nulls_first { "FIRST" } else { "LAST" };
                keys.push(format!("{name}{collate} {direction} NULLS {nulls}"));
            } else {
                // MySQL treats null as the smallest value.
                if column.nulls_first == column.descending {
                    let nulls = if column.nulls_first { "DESC" } else { "ASC" };
                    keys.push(format!("{name} IS NULL {nulls}"));
                }
                keys.push(format!("{name} {direction}"));
            }
        }
        if keys.is_empty() {
            String::new()
        } else {
            format!(" ORDER BY {}", keys.join(", "))
        }
    }

    fn aggregate(&mut self, aggregate: &Aggregate) -> String {
        match aggregate {
            Aggregate::Count => "COUNT(*)".into(),
            Aggregate::CountIf(e) => format!("COUNT(CASE WHEN {} THEN 1 END)", self.truth(e)),
            Aggregate::CountDistinct(e) => format!("COUNT(DISTINCT {})", self.value(e)),
            Aggregate::Avg(e) => format!("AVG({})", self.value(e)),
            Aggregate::Min(e) => format!("MIN({})", self.value(e)),
            Aggregate::Max(e) => format!("MAX({})", self.value(e)),
            Aggregate::Sum(e) if e.ty == ScalarType::Real => format!("COALESCE(SUM({}), 0)", self.value(e)),
            Aggregate::Sum(e) if self.is_postgres() => format!("CAST(COALESCE(SUM({}), 0) AS bigint)", self.value(e)),
            Aggregate::Sum(e) => {
                // A MySQL cast silently clamps a sum that is too large. Adding the limit again
                // in that case makes MySQL report an overflow instead.
                let mut sum = || format!("SUM({})", self.value(e));
                let (a, b, c) = (sum(), sum(), sum());
                format!(
                    "(CAST(COALESCE({a}, 0) AS SIGNED) + CASE WHEN {b} > 9223372036854775807 THEN 9223372036854775807 \
                     WHEN {c} < -9223372036854775808 THEN -9223372036854775807 ELSE 0 END)"
                )
            }
        }
    }

    fn literal(&mut self, literal: &Literal) -> String {
        let postgres = self.is_postgres();
        match literal {
            Literal::Bool(v) => {
                let p = self.param(Value::Bool(*v));
                if postgres {
                    format!("CAST({p} AS boolean)")
                } else {
                    format!("CAST({p} AS SIGNED)")
                }
            }
            Literal::Long(v) | Literal::Timespan(v) => {
                let p = self.param(Value::Long(*v));
                if postgres {
                    format!("CAST({p} AS bigint)")
                } else {
                    format!("CAST({p} AS SIGNED)")
                }
            }
            Literal::Real(v) => {
                let p = self.param(Value::Real(*v));
                if postgres {
                    format!("CAST({p} AS double precision)")
                } else {
                    format!("CAST({p} AS DOUBLE)")
                }
            }
            Literal::String(v) => {
                let p = self.param(Value::String(v.clone()));
                if postgres {
                    format!("CAST({p} AS text)")
                } else {
                    exact_text(&p)
                }
            }
            Literal::DateTime(v) => {
                let text = format_datetime(*v);
                if postgres {
                    let p = self.param(Value::String(format!("{text}+00")));
                    format!("CAST(CAST({p} AS text) AS timestamptz)")
                } else {
                    let p = self.param(Value::String(text));
                    format!("CAST({p} AS DATETIME(6))")
                }
            }
        }
    }

    /// Writes a condition where null and false have the same effect. This allows simpler SQL
    /// than [`Self::value`], and the databases can use indexes for it.
    fn truth(&mut self, e: &Expr) -> String {
        match &e.kind {
            ExprKind::And(items) if !items.is_empty() => {
                format!("({})", items.iter().map(|i| self.truth(i)).collect::<Vec<_>>().join(" AND "))
            }
            ExprKind::Or(items) if !items.is_empty() => {
                format!("({})", items.iter().map(|i| self.truth(i)).collect::<Vec<_>>().join(" OR "))
            }
            ExprKind::Equal { left, right, negated } => {
                let (l, r) = (self.value(left), self.value(right));
                if *negated {
                    self.null_safe_equal(&l, &r, true)
                } else {
                    format!("({l} = {r})")
                }
            }
            ExprKind::In { item, list, negated: false } => self.in_list(item, list, false),
            _ => self.value(e),
        }
    }

    fn null_safe_equal(&self, l: &str, r: &str, negated: bool) -> String {
        match (self.dialect, negated) {
            (Dialect::Postgres, false) => format!("({l} IS NOT DISTINCT FROM {r})"),
            (Dialect::Postgres, true) => format!("({l} IS DISTINCT FROM {r})"),
            (Dialect::MySql, false) => format!("({l} <=> {r})"),
            (Dialect::MySql, true) => format!("(NOT ({l} <=> {r}))"),
        }
    }

    fn in_list(&mut self, item: &Expr, list: &[Expr], negated: bool) -> String {
        let item = self.value(item);
        let not = if negated { "NOT " } else { "" };
        format!("({item} {not}IN ({}))", self.values(list))
    }

    fn values(&mut self, items: &[Expr]) -> String {
        items.iter().map(|e| self.value(e)).collect::<Vec<_>>().join(", ")
    }

    /// Writes text with null replaced by an empty string.
    fn text(&mut self, e: &Expr) -> String {
        let value = self.value(e);
        if e.is_literal() {
            value
        } else {
            format!("COALESCE({value}, '')")
        }
    }

    /// Writes an operand of `long` arithmetic.
    fn operand(&mut self, e: &Expr) -> String {
        let value = self.value(e);
        // A Postgres `integer` column would overflow at 32 bits.
        if self.is_postgres() && e.ty == ScalarType::Long && matches!(e.kind, ExprKind::Column(_)) {
            format!("CAST({value} AS bigint)")
        } else {
            value
        }
    }

    fn divisor(&mut self, e: &Expr) -> String {
        let value = self.operand(e);
        match e.kind {
            ExprKind::Literal(Literal::Long(v)) if v != 0 => value,
            _ => format!("NULLIF({value}, 0)"),
        }
    }

    /// Writes an expression with exactly the null behavior that the plan defines.
    fn value(&mut self, e: &Expr) -> String {
        let postgres = self.is_postgres();
        match &e.kind {
            ExprKind::Column(id) => format!("c{id}"),
            ExprKind::Literal(literal) => self.literal(literal),
            ExprKind::Now => if postgres { "now()" } else { "UTC_TIMESTAMP(6)" }.into(),
            ExprKind::And(items) if items.is_empty() => "(1 = 1)".into(),
            ExprKind::Or(items) if items.is_empty() => "(1 = 0)".into(),
            ExprKind::And(items) => {
                format!("({})", items.iter().map(|i| self.value(i)).collect::<Vec<_>>().join(" AND "))
            }
            ExprKind::Or(items) => {
                format!("({})", items.iter().map(|i| self.value(i)).collect::<Vec<_>>().join(" OR "))
            }
            ExprKind::Not(inner) => format!("(NOT {})", self.value(inner)),
            ExprKind::Equal { left, right, negated } => {
                if left.is_literal() || right.is_literal() {
                    let (l, r) = (self.value(left), self.value(right));
                    return self.null_safe_equal(&l, &r, *negated);
                }
                let (l, r) = (self.value(left), self.value(right));
                let nulls = format!("{l} IS NULL AND {r} IS NULL");
                let (l, r) = (self.value(left), self.value(right));
                format!("(CASE WHEN {nulls} THEN NULL ELSE {} END)", self.null_safe_equal(&l, &r, *negated))
            }
            ExprKind::In { item, list, negated } => {
                let test = self.in_list(item, list, *negated);
                format!("COALESCE({test}, {})", if *negated { "TRUE" } else { "FALSE" })
            }
            ExprKind::Compare { op, left, right } => {
                let op = match op {
                    CompareOp::Lt => "<",
                    CompareOp::Le => "<=",
                    CompareOp::Gt => ">",
                    CompareOp::Ge => ">=",
                };
                format!("({} {op} {})", self.value(left), self.value(right))
            }
            ExprKind::Between { item, low, high } => {
                format!("({} BETWEEN {} AND {})", self.value(item), self.value(low), self.value(high))
            }
            ExprKind::Text { op: TextOp::Contains, left, right } => {
                if postgres {
                    format!("(strpos({}, {}) > 0)", self.text(left), self.text(right))
                } else {
                    let needle_first = (self.text(right), self.text(left));
                    format!("(LOCATE({}, {}) > 0)", needle_first.0, needle_first.1)
                }
            }
            ExprKind::Text { op, left, right } => {
                let side = if *op == TextOp::StartsWith { "LEFT" } else { "RIGHT" };
                let (text, part, same) = (self.text(left), self.text(right), self.text(right));
                format!("({side}({text}, CHAR_LENGTH({part})) = {same})")
            }
            ExprKind::FoldCase { text, letters } => {
                let mut value = self.value(text);
                if postgres {
                    // In the C collation, LOWER converts only ASCII letters.
                    return format!("LOWER({value} COLLATE \"C\")");
                }
                // MySQL has no ASCII-only LOWER, and its REPLACE is case-sensitive.
                for letter in letters.chars() {
                    value = format!("REPLACE({value}, '{letter}', '{}')", letter.to_ascii_lowercase());
                }
                value
            }
            ExprKind::IsNull(inner) => format!("({} IS NULL)", self.value(inner)),
            ExprKind::IsEmpty(inner) => format!("({} = '')", self.text(inner)),
            ExprKind::Negate(inner) => format!("(- {})", self.operand(inner)),
            ExprKind::ToReal(inner) => {
                format!("CAST({} AS {})", self.value(inner), if postgres { "double precision" } else { "DOUBLE" })
            }
            ExprKind::Arith { op: ArithOp::Mod, left, right } => {
                let (l, a, b, c) = (self.operand(left), self.divisor(right), self.divisor(right), self.divisor(right));
                format!("((({l} % {a}) + ABS({b})) % ABS({c}))")
            }
            ExprKind::Arith { op, left, right } => {
                let l = self.operand(left);
                let r = if *op == ArithOp::Div { self.divisor(right) } else { self.operand(right) };
                let symbol = match op {
                    ArithOp::Add => "+",
                    ArithOp::Sub => "-",
                    ArithOp::Mul => "*",
                    ArithOp::Div if !postgres && e.ty == ScalarType::Long => "DIV",
                    _ => "/",
                };
                format!("({l} {symbol} {r})")
            }
            ExprKind::AddTime { time, span } => {
                let (time, span) = (self.value(time), self.value(span));
                if postgres {
                    format!("({time} + {span} * INTERVAL '1 microsecond')")
                } else {
                    format!("({time} + INTERVAL {span} MICROSECOND)")
                }
            }
            ExprKind::TimeBetween { left, right } => {
                if postgres {
                    let (l, r) = (self.value(left), self.value(right));
                    format!("CAST(EXTRACT(EPOCH FROM ({l} - {r})) * 1000000 AS bigint)")
                } else {
                    let (r, l) = (self.value(right), self.value(left));
                    format!("TIMESTAMPDIFF(MICROSECOND, {r}, {l})")
                }
            }
            ExprKind::Bin { value, size } => self.bin(value, size),
            ExprKind::If { condition, then, otherwise } => {
                let condition = self.truth(condition);
                format!("(CASE WHEN {condition} THEN {} ELSE {} END)", self.value(then), self.value(otherwise))
            }
            ExprKind::Coalesce(items) => format!("COALESCE({})", self.values(items)),
            ExprKind::TextLength(inner) => format!("CHAR_LENGTH({})", self.text(inner)),
            ExprKind::Concat(items) => {
                format!("CONCAT({})", items.iter().map(|i| self.text(i)).collect::<Vec<_>>().join(", "))
            }
        }
    }

    fn bin(&mut self, value: &Expr, size: &Expr) -> String {
        match (value.ty, self.is_postgres()) {
            (ScalarType::DateTime, true) => {
                let (s, v) = (self.value(size), self.value(value));
                format!("date_bin({s} * INTERVAL '1 microsecond', {v}, TIMESTAMPTZ '0001-01-01 00:00:00+00')")
            }
            (ScalarType::DateTime, false) => {
                let (v, w, s) = (self.value(value), self.value(value), self.value(size));
                format!("({v} - INTERVAL (TIMESTAMPDIFF(MICROSECOND, '0001-01-01', {w}) % {s}) MICROSECOND)")
            }
            (ScalarType::Real, _) => {
                let (v, a, b) = (self.value(value), self.value(size), self.value(size));
                format!("(FLOOR({v} / {a}) * {b})")
            }
            _ => {
                let (v, w) = (self.operand(value), self.operand(value));
                let (a, b, c) = (self.value(size), self.value(size), self.value(size));
                format!("({v} - ((({w} % {a}) + {b}) % {c}))")
            }
        }
    }
}

/// Makes MySQL compare text exactly, whatever the character set and collation of the value.
fn exact_text(value: &str) -> String {
    format!("CONVERT({value} USING utf8mb4) COLLATE utf8mb4_0900_bin")
}
