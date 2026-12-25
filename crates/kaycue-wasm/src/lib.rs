//! Exposes the KayCue core to JavaScript as a WebAssembly module.
//!
//! WebAssembly functions can pass only numbers, so requests and responses are JSON text in a
//! shared buffer. The caller asks for space with [`kaycue_reserve`], writes the request there,
//! and calls [`kaycue_call`]. The response is then at [`kaycue_response`].
//!
//! A module instance holds one schema. JavaScript creates one instance per schema, so the
//! garbage collector frees it, and nothing here needs a handle.
//!
//! All offsets in the JSON are in UTF-16 units, like JavaScript string indexes.

use std::cell::RefCell;

use kaycue_core::{
    byte_offset, utf16_offset, AccessPolicy, CompletionKind, Diagnostic, Dialect, RowFilter, ScalarType, Schema, Span,
    Table, Translator, Value,
};
use serde::Deserialize;
use serde_json::{json, Value as Json};

#[derive(Default)]
struct State {
    buffer: Vec<u8>,
    schema: Schema,
    /// The column types again, because the core does not expose them.
    tables: Vec<TableConfig>,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::default();
}

/// Makes room for a request of `len` bytes and returns its address.
#[no_mangle]
pub extern "C" fn kaycue_reserve(len: usize) -> *mut u8 {
    STATE.with_borrow_mut(|state| {
        state.buffer = vec![0; len];
        state.buffer.as_mut_ptr()
    })
}

/// Handles the request in the buffer and returns the length of the response.
#[no_mangle]
pub extern "C" fn kaycue_call() -> usize {
    STATE.with_borrow_mut(|state| {
        let request = std::mem::take(&mut state.buffer);
        let response = handle(state, &request).unwrap_or_else(|message| json!({ "configError": message }));
        state.buffer = response.to_string().into_bytes();
        state.buffer.len()
    })
}

/// Returns the address of the response.
#[no_mangle]
pub extern "C" fn kaycue_response() -> *const u8 {
    STATE.with_borrow(|state| state.buffer.as_ptr())
}

#[derive(Deserialize)]
#[serde(tag = "method", rename_all = "camelCase", rename_all_fields = "camelCase", deny_unknown_fields)]
enum Request {
    SetSchema { tables: Vec<TableConfig> },
    CheckAccess { access: Vec<Access> },
    Compile { access: Vec<Access>, max_rows: Option<u32>, query: String, dialect: String },
    Check { access: Vec<Access>, query: String },
    Complete { access: Vec<Access>, query: String, offset: usize },
    Hover { access: Vec<Access>, query: String, offset: usize },
    SessionSetup { dialect: String },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TableConfig {
    name: String,
    source: Vec<String>,
    /// Pairs, because the column order matters.
    columns: Vec<(String, String)>,
}

/// What the user may read in one table.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Access {
    table: String,
    /// `None` allows every row.
    filters: Option<Vec<Filter>>,
    hide: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Filter {
    column: String,
    values: Vec<WireValue>,
    /// Whether the application gave a list, which can be empty.
    list: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
enum WireValue {
    Bool(bool),
    Number(f64),
    /// A decimal integer, because JSON numbers in JavaScript lose precision after 2^53.
    BigInt(String),
    String(String),
}

fn parse_type(name: &str) -> Option<ScalarType> {
    Some(match name {
        "bool" => ScalarType::Bool,
        "long" => ScalarType::Long,
        "real" => ScalarType::Real,
        "string" => ScalarType::String,
        "datetime" => ScalarType::DateTime,
        _ => return None,
    })
}

fn parse_dialect(name: &str) -> Result<Dialect, String> {
    match name {
        "postgres" => Ok(Dialect::Postgres),
        "mysql" => Ok(Dialect::MySql),
        "sqlite" => Ok(Dialect::Sqlite),
        _ => Err(format!("Unknown dialect '{name}'. Use 'postgres', 'mysql', or 'sqlite'.")),
    }
}

fn build_schema(tables: &[TableConfig]) -> Result<Schema, String> {
    let mut built = Vec::new();
    for config in tables {
        let mut table = Table::new(&config.name).source(&config.source);
        for (name, ty) in &config.columns {
            let ty = parse_type(ty).ok_or_else(|| {
                format!(
                    "Table '{}': Column '{name}' has the unknown type '{ty}'. Use bool, long, real, string, or datetime.",
                    config.name
                )
            })?;
            table = table.column(name, ty);
        }
        built.push(table);
    }
    Schema::new(built).map_err(|e| e.to_string())
}

impl State {
    fn column_type(&self, table: &str, column: &str) -> Option<ScalarType> {
        let table = self.tables.iter().find(|t| t.name == table)?;
        parse_type(&table.columns.iter().find(|(name, _)| name == column)?.1)
    }

    fn policy(&self, access: Vec<Access>) -> Result<AccessPolicy, String> {
        let mut policy = AccessPolicy::new();
        for rule in access {
            policy = policy.allow_all_rows(&rule.table);
            for filter in rule.filters.unwrap_or_default() {
                let ty = self.column_type(&rule.table, &filter.column);
                let mut values = Vec::new();
                for value in filter.values {
                    values.push(core_value(value, ty).ok_or_else(|| {
                        format!("The value for '{}' in '{}' does not fit the column's type.", filter.column, rule.table)
                    })?);
                }
                let filter = match (filter.list, values.pop()) {
                    (false, Some(value)) if values.is_empty() => RowFilter::Equals(filter.column, value),
                    (false, _) => return Err(format!("The filter on '{}' needs one value.", filter.column)),
                    (true, last) => {
                        values.extend(last);
                        RowFilter::In(filter.column, values)
                    }
                };
                policy = policy.allow_rows(&rule.table, filter);
            }
            for column in rule.hide {
                policy = policy.hide_column(&rule.table, column);
            }
        }
        Ok(policy)
    }
}

/// JavaScript has one number type, so the column decides what a number means. For an unknown
/// column, any value will do, because the core reports the column.
fn core_value(value: WireValue, ty: Option<ScalarType>) -> Option<Value> {
    // The largest integer that a JavaScript number always represents exactly.
    const MAX_SAFE: f64 = 9_007_199_254_740_991.0;
    Some(match value {
        WireValue::Bool(v) => Value::Bool(v),
        WireValue::String(v) => Value::String(v),
        WireValue::BigInt(v) => Value::Long(v.parse().ok()?),
        WireValue::Number(v) if ty == Some(ScalarType::Real) => Value::Real(v),
        WireValue::Number(v) if v.fract() == 0.0 && v.abs() <= MAX_SAFE => Value::Long(v as i64),
        WireValue::Number(_) => return None,
    })
}

fn handle(state: &mut State, request: &[u8]) -> Result<Json, String> {
    let request: Request = serde_json::from_slice(request).map_err(|e| format!("Invalid request: {e}"))?;
    match request {
        Request::SetSchema { tables } => {
            state.schema = build_schema(&tables)?;
            state.tables = tables;
            Ok(json!({}))
        }
        Request::SessionSetup { dialect } => Ok(json!({ "sql": parse_dialect(&dialect)?.session_setup() })),
        Request::CheckAccess { access } => with_translator(state, access, |_| json!({})),
        Request::Compile { access, max_rows, query, dialect } => {
            let dialect = parse_dialect(&dialect)?;
            with_translator(state, access, |mut translator| {
                if let Some(rows) = max_rows {
                    translator = translator.max_rows(rows);
                }
                match translator.compile(&query, dialect) {
                    Ok(out) => json!({
                        "sql": out.sql,
                        "params": out.params.iter().map(param).collect::<Vec<_>>(),
                        "columns": out.columns.iter()
                            .map(|c| json!({ "name": c.name, "type": c.ty.as_str() }))
                            .collect::<Vec<_>>(),
                    }),
                    Err(errors) => json!({ "diagnostics": diagnostics(&query, &errors) }),
                }
            })
        }
        Request::Check { access, query } => with_translator(
            state,
            access,
            |translator| json!({ "diagnostics": diagnostics(&query, &translator.check(&query)) }),
        ),
        Request::Complete { access, query, offset } => with_translator(state, access, |translator| {
            let found = translator.complete(&query, byte_offset(&query, offset));
            let items: Vec<_> = found
                .items
                .into_iter()
                .map(|i| {
                    json!({
                        "label": i.label,
                        "insertText": i.insert_text,
                        "kind": completion_kind(i.kind),
                        "detail": i.detail,
                        "documentation": i.documentation,
                    })
                })
                .collect();
            json!({ "replace": span(&query, found.replace), "items": items })
        }),
        Request::Hover { access, query, offset } => with_translator(state, access, |translator| {
            let found = translator.hover(&query, byte_offset(&query, offset));
            json!({ "hover": found.map(|h| {
                json!({ "span": span(&query, h.span), "title": h.title, "documentation": h.documentation })
            }) })
        }),
    }
}

fn with_translator(state: &State, access: Vec<Access>, f: impl FnOnce(Translator<'_>) -> Json) -> Result<Json, String> {
    let policy = state.policy(access)?;
    Ok(f(Translator::new(&state.schema, &policy).map_err(|e| e.to_string())?))
}

fn span(query: &str, span: Span) -> Json {
    json!({ "start": utf16_offset(query, span.start), "end": utf16_offset(query, span.end) })
}

fn diagnostics(query: &str, found: &[Diagnostic]) -> Vec<Json> {
    found
        .iter()
        .map(|d| json!({ "code": d.code.as_str(), "message": d.message, "span": span(query, d.span) }))
        .collect()
}

/// Integers become text, and JavaScript turns them into BigInt values.
fn param(value: &Value) -> Json {
    match value {
        Value::Bool(v) => json!(v),
        Value::Long(v) => json!({ "bigInt": v.to_string() }),
        Value::Real(v) => json!(v),
        Value::String(v) => json!(v),
    }
}

fn completion_kind(kind: CompletionKind) -> &'static str {
    match kind {
        CompletionKind::Table => "table",
        CompletionKind::Column => "column",
        CompletionKind::Operator => "operator",
        CompletionKind::Function => "function",
        CompletionKind::Aggregate => "aggregate",
        _ => "keyword",
    }
}
