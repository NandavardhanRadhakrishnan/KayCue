//! Runs each query on Postgres and on MySQL, and requires both to return the expected rows.
//!
//! Set KAYCUE_POSTGRES_URL and KAYCUE_MYSQL_URL to databases that the tests can write to.

use std::time::UNIX_EPOCH;

use kaycue_core::{AccessPolicy, CompiledQuery, Dialect, RowFilter, ScalarType, Schema, Table, Translator, Value};
use mysql::prelude::Queryable;

const TABLE: &str = "kaycue_test_events";

/// The column types and values are chosen to differ from the defaults that queries could
/// wrongly rely on: 32-bit integers, 32-bit floats, a case-insensitive collation, and nulls.
fn rows(yes: &str, no: &str) -> String {
    format!(
        "(1, 1, 'Error', '2024-01-01 00:00:00', 1.5, {yes}, 2000000000, 0.1),
         (1, 2, 'error', '2024-01-01 00:59:59.999999', -2.5, {no}, 2000000000, 0.1),
         (1, 3, 'ERROR ', '2024-01-01 01:00:00', NULL, NULL, -7, 0.1),
         (1, 4, '', '2024-02-29 12:00:00', 0, {yes}, 0, 0.1),
         (1, 5, NULL, NULL, 4, {no}, NULL, NULL),
         (1, NULL, 'É_é%', '1969-12-31 23:59:59', 4, {yes}, 7, 0.1),
         (2, 6, 'other tenant', '2024-01-01 00:00:00', 100, {yes}, 1, 0.1)"
    )
}

fn env(name: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| panic!("Set {name} to run the database tests. See CLAUDE.md."))
}

struct Databases {
    postgres: postgres::Client,
    mysql: mysql::Conn,
}

fn connect() -> Databases {
    let mut postgres = postgres::Client::connect(&env("KAYCUE_POSTGRES_URL"), postgres::NoTls).unwrap();
    let mut mysql = mysql::Conn::new(mysql::Opts::from_url(&env("KAYCUE_MYSQL_URL")).unwrap()).unwrap();
    // Start from a time zone other than UTC, to prove that `session_setup` is enough.
    postgres.batch_execute("SET TIME ZONE 'Asia/Kolkata'").unwrap();
    postgres.batch_execute(Dialect::Postgres.session_setup()).unwrap();
    mysql.query_drop("SET time_zone = '+05:30'").unwrap();
    mysql.query_drop(Dialect::MySql.session_setup()).unwrap();
    // A temporary table keeps test runs independent.
    postgres
        .batch_execute(&format!(
            "CREATE TEMPORARY TABLE {TABLE} (tenant int, id int, name varchar(50), ts timestamp, v numeric(10, 2),
             ok boolean, big int, f real); INSERT INTO {TABLE} VALUES {}",
            rows("true", "false")
        ))
        .unwrap();
    mysql
        .query_drop(format!(
            "CREATE TEMPORARY TABLE {TABLE} (tenant int, id int, name varchar(50) CHARACTER SET latin1, ts datetime(6),
             v decimal(10, 2), ok tinyint(1), big int, f float)"
        ))
        .unwrap();
    // 2 is also true, so the queries must not compare Booleans with 1.
    mysql.query_drop(format!("INSERT INTO {TABLE} VALUES {}", rows("2", "0"))).unwrap();
    Databases { postgres, mysql }
}

fn show_real(v: f64) -> String {
    format!("{v}")
}

impl Databases {
    fn postgres(&mut self, q: &CompiledQuery) -> Result<Vec<String>, String> {
        let params: Vec<&(dyn postgres::types::ToSql + Sync)> = q
            .params
            .iter()
            .map(|p| match p {
                Value::Bool(v) => v as &(dyn postgres::types::ToSql + Sync),
                Value::Long(v) => v,
                Value::Real(v) => v,
                Value::String(v) => v,
            })
            .collect();
        let rows = self.postgres.query(&q.sql, &params).map_err(|e| format!("{e:?}"))?;
        let cell = |row: &postgres::Row, i: usize| -> Option<String> {
            assert_eq!(row.columns()[i].name(), q.columns[i].name);
            match q.columns[i].ty {
                ScalarType::Bool => row.get::<_, Option<bool>>(i).map(|v| v.to_string()),
                ScalarType::Real => row.get::<_, Option<f64>>(i).map(show_real),
                ScalarType::String => row.get::<_, Option<String>>(i).map(|v| format!("'{v}'")),
                ScalarType::DateTime => {
                    row.get::<_, Option<std::time::SystemTime>>(i).map(|v| match v.duration_since(UNIX_EPOCH) {
                        Ok(d) => format!("{}us", d.as_micros()),
                        Err(e) => format!("-{}us", e.duration().as_micros()),
                    })
                }
                _ if *row.columns()[i].type_() == postgres::types::Type::INT4 => {
                    row.get::<_, Option<i32>>(i).map(|v| v.to_string())
                }
                _ => row.get::<_, Option<i64>>(i).map(|v| v.to_string()),
            }
        };
        Ok(rows
            .iter()
            .map(|r| (0..q.columns.len()).map(|i| cell(r, i).unwrap_or("null".into())).collect::<Vec<_>>().join(" "))
            .collect())
    }

    fn mysql(&mut self, q: &CompiledQuery) -> Result<Vec<String>, String> {
        let params: Vec<mysql::Value> = q
            .params
            .iter()
            .map(|p| match p {
                Value::Bool(v) => (*v).into(),
                Value::Long(v) => (*v).into(),
                Value::Real(v) => (*v).into(),
                Value::String(v) => v.into(),
            })
            .collect();
        let rows: Vec<mysql::Row> =
            self.mysql.exec(&q.sql, mysql::Params::Positional(params)).map_err(|e| e.to_string())?;
        let cell = |row: &mysql::Row, i: usize| -> String {
            assert_eq!(row.columns_ref()[i].name_str(), q.columns[i].name);
            match (&row[i], q.columns[i].ty) {
                (mysql::Value::NULL, _) => "null".into(),
                (mysql::Value::Int(v), ScalarType::Bool) => (*v != 0).to_string(),
                (mysql::Value::Int(v), ScalarType::Long | ScalarType::Timespan) => v.to_string(),
                (mysql::Value::Double(v), ScalarType::Real) => show_real(*v),
                (mysql::Value::Bytes(v), ScalarType::String) => format!("'{}'", String::from_utf8(v.clone()).unwrap()),
                (mysql::Value::Date(y, m, d, h, min, s, us), ScalarType::DateTime) => {
                    let days = days_from_civil(i64::from(*y), i64::from(*m), i64::from(*d));
                    let secs = days * 86400 + i64::from(*h) * 3600 + i64::from(*min) * 60 + i64::from(*s);
                    format!("{}us", secs * 1_000_000 + i64::from(*us))
                }
                (value, ty) => panic!("unexpected {value:?} for {ty}"),
            }
        };
        Ok(rows.iter().map(|r| (0..q.columns.len()).map(|i| cell(r, i)).collect::<Vec<_>>().join(" ")).collect())
    }
}

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let doy = (153 * ((m + 9) % 12) + 2) / 5 + d - 1;
    y * 365 + y / 4 - y / 100 + y / 400 + doy - 719_468
}

fn schema() -> Schema {
    Schema::new([Table::new("T")
        .source([TABLE])
        .column("tenant", ScalarType::Long)
        .column("id", ScalarType::Long)
        .column("name", ScalarType::String)
        .column("ts", ScalarType::DateTime)
        .column("v", ScalarType::Real)
        .column("ok", ScalarType::Bool)
        .column("big", ScalarType::Long)
        .column("f", ScalarType::Real)])
    .unwrap()
}

fn policy() -> AccessPolicy {
    AccessPolicy::new().allow_rows("T", RowFilter::equals("tenant", 1)).hide_column("T", "tenant")
}

/// Runs each query on both databases. The rows are in order, and separated by `;`.
#[track_caller]
fn expect(cases: &[(&str, &str)]) {
    let (schema, policy) = (schema(), policy());
    let translator = Translator::new(&schema, &policy).unwrap();
    let mut db = connect();
    let mut failures = Vec::new();
    for (query, expected) in cases {
        let compile = |d| translator.compile(query, d).unwrap_or_else(|e| panic!("{query}: {e:?}"));
        let (pg, my) = (compile(Dialect::Postgres), compile(Dialect::MySql));
        for (name, sql, result) in [("postgres", &pg.sql, db.postgres(&pg)), ("mysql", &my.sql, db.mysql(&my))] {
            let actual = result.map_or_else(|e| format!("error: {e}"), |rows| rows.join("; "));
            if actual != *expected {
                failures.push(format!("{query}\n  {name}\n  expected {expected}\n  actual   {actual}\n  {sql}"));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

/// Each condition with the ids of the rows it keeps. The row without an id appears as -1.
#[track_caller]
fn expect_ids(cases: &[(&str, &str)]) {
    let cases: Vec<_> = cases
        .iter()
        .map(|(c, ids)| {
            (format!("T | where {c} | project id = coalesce(id, -1) | sort by id asc"), ids.replace(' ', "; "))
        })
        .collect();
    expect(&cases.iter().map(|(q, e)| (q.as_str(), e.as_str())).collect::<Vec<_>>());
}

#[test]
fn text_comparison() {
    expect_ids(&[
        ("name == 'error'", "2"),
        ("name == 'ERROR'", ""),
        ("name == 'ERROR '", "3"),
        ("name =~ 'eRRor'", "1 2"),
        ("name =~ name", "-1 1 2 3 4"),
        ("name !~ 'error'", "-1 3 4 5"),
        ("name != 'error'", "-1 1 3 4 5"),
        ("name in ('error', '')", "2 4"),
        ("name !in ('error', '')", "-1 1 3 5"),
        ("name in~ ('ERROR')", "1 2"),
        ("name contains 'RR'", "1 2 3"),
        ("name contains_cs 'RR'", "3"),
        ("name !contains 'rr'", "-1 4 5"),
        ("name contains ''", "-1 1 2 3 4 5"),
        ("name startswith 'E'", "1 2 3"),
        ("name startswith_cs 'E'", "1 3"),
        ("name endswith 'R'", "1 2"),
        ("name endswith_cs ' '", "3"),
        ("name endswith name", "-1 1 2 3 4 5"),
        ("'my error log' contains name and isnotempty(name)", "1 2 3"),
        // Only ASCII letters ignore case, and % and _ are ordinary characters.
        ("name =~ 'é_é%'", ""),
        ("name =~ 'É_é%'", "-1"),
        ("name contains '%'", "-1"),
        ("name contains '_'", "-1"),
        ("isempty(name)", "4 5"),
        ("isnull(name)", "5"),
        ("strlen(name) == 4", "-1"),
    ]);
}

#[test]
fn null_logic() {
    expect_ids(&[
        ("id == 1", "1"),
        ("id != 1", "-1 2 3 4 5"),
        ("not(id == 1)", "-1 2 3 4 5"),
        ("not(id != 1)", "1"),
        ("not(id == id)", ""),
        ("not(id < 3)", "3 4 5"),
        ("id in (1, 2)", "1 2"),
        ("id !in (1, 2)", "-1 3 4 5"),
        ("not(id in (1, 2))", "-1 3 4 5"),
        ("id between (2 .. 4)", "2 3 4"),
        ("id !between (2 .. 4)", "1 5"),
        ("ok", "-1 1 4"),
        ("ok == true", "-1 1 4"),
        ("not(ok)", "2 5"),
        ("ok != true", "2 3 5"),
        ("ok == (id < 3)", "1 5"),
        ("isnull(ok) or v == 4", "-1 3 5"),
        ("iff(ok, false, true)", "2 3 5"),
    ]);
    expect(&[
        ("T | where id == 3 | project a = v == 1.0, b = v == v, c = v != 1.0, d = v < 1.0, e = v in (1.0), f = v !in (1.0)", "false null true null false true"),
        ("T | where id == 3 | project a = v < 1.0 and false, b = v < 1.0 and true, c = v < 1.0 or true, d = v < 1.0 or false", "false null true null"),
    ]);
}

#[test]
fn arithmetic() {
    expect(&[
        ("T | where id == 3 | project a = big / 2, b = big % 3, c = big % -3, d = -big, e = bin(big, 5), f = big / 2.0", "-3 2 2 7 -10 -3.5"),
        ("T | where id == 4 | project a = 1 / big, b = 1 % big, c = 1.5 / v, d = 1 / 0", "null null null null"),
        // These overflow 32 bits.
        ("T | where id == 1 | project a = big + big, b = big * big, c = 3 - big * 2", "4000000000 4000000000000000000 -3999999997"),
        ("T | where id == 2 | project a = bin(v, 1), b = bin(v, 0.25), c = v * 2, d = id + 0.5", "-3 -2.5 -5 2.5"),
        // A 32-bit float is not the same number as the 64-bit literal.
        ("T | where f == 0.1 | count", "0"),
        ("T | where v == 1.5 | count", "1"),
        ("T | where id == 1 | project a = -9223372036854775808, b = 9223372036854775807, c = 1e-7", "-9223372036854775808 9223372036854775807 0.0000001"),
    ]);
}

#[test]
fn dates() {
    let us = |s: i64| format!("{}us", s * 1_000_000);
    expect(&[
        ("T | where ts == datetime(2024-01-01) | project id", "1"),
        ("T | where ts between (datetime(2024-01-01) .. 1h) | project id | sort by id asc", "1; 2; 3"),
        (
            "T | where id == 4 | project a = ts, b = ts + 1.5h, c = ts - 1d",
            &[1_709_208_000, 1_709_213_400, 1_709_121_600].map(us).join(" "),
        ),
        (
            "T | where id == 2 | project a = bin(ts, 1h), b = bin(ts, 7d)",
            &[1_704_067_200, 1_704_067_200].map(us).join(" "),
        ),
        // Bins count from 0001-01-01, also for dates before 1970.
        (
            "T | where isnull(id) | project a = bin(ts, 1d), b = bin(ts, 7d), c = ts",
            &[-86_400, -259_200, -1].map(us).join(" "),
        ),
        (
            "T | where id == 2 | project a = ts - datetime(2024-01-01), b = datetime(0001-01-01) - ts, c = 1h - 90m",
            "3599999999 -63839667599999999 -1800000000",
        ),
        ("T | where ts < now() and now() - ts > 1h and ts < ago(365d) | count", "5"),
        ("T | where id == 1 | project a = now() - ago(1h), b = now() == now()", "3600000000 true"),
    ]);
}

#[test]
fn aggregates() {
    expect(&[
        ("T | count", "6"),
        (
            "T | summarize count(), sum(id), sum(v), avg(id), dcount(name), countif(ok), min(v), max(id)",
            "6 15 7 3 5 3 -2.5 5",
        ),
        // Without groups there is always one row, even when there is no input.
        (
            "T | where false | summarize count(), sum(id), sum(v), avg(id), dcount(name), countif(ok), min(v), max(ts)",
            "0 0 0 null 0 0 null null",
        ),
        ("T | where false | summarize count() by name", ""),
        ("T | where false | count", "0"),
        // Text groups are exact, and nulls form a group.
        (
            "T | summarize n = count() by name | sort by name asc",
            "null 1; '' 1; 'ERROR ' 1; 'Error' 1; 'error' 1; 'É_é%' 1",
        ),
        ("T | summarize n = count() by hour = bin(ts, 1h) | where n > 1 | project n", "2"),
        (
            "T | summarize avg_big = sum(big) / count(), n = count() by ok | sort by ok asc",
            "null -7 1; false 1000000000 2; true 666666669 3",
        ),
        ("T | distinct ok | sort by ok asc", "null; false; true"),
        ("T | summarize by ok, again = ok | count", "3"),
        ("T | extend name = 1 | distinct name", "1"),
    ]);
}

#[test]
fn ordering() {
    expect(&[
        ("T | sort by v | project v", "4; 4; 1.5; 0; -2.5; null"),
        ("T | sort by v asc | project v", "null; -2.5; 0; 1.5; 4; 4"),
        ("T | sort by v nulls first | project v", "null; 4; 4; 1.5; 0; -2.5"),
        ("T | sort by v asc nulls last | project v", "-2.5; 0; 1.5; 4; 4; null"),
        ("T | sort by v, id | project id", "5; null; 1; 4; 2; 3"),
        // The order survives later operators, even after the sort column is gone.
        ("T | sort by id asc | take 3 | project x = 0 - id | where x < 0 | extend id = 0 | take 5", "-1 0; -2 0"),
        ("T | top 1 by strlen(name) | project name", "'ERROR '"),
        ("T | sort by name | top 2 by id asc nulls last | project id", "1; 2"),
        ("T | take 0", ""),
    ]);
}

#[test]
fn names_and_limits() {
    expect(&[(r#"T | where id == 1 | project ["a ?`\"$1"] = id, A = 1, a = 2"#, "1 1 2")]);
    expect(&[(
        r#"T | where id == 1 | extend s = "\\ ' ? 😀" | project s, n = strlen(s), c = strcat(s, '!')"#,
        r"'\ ' ? 😀' 7 '\ ' ? 😀!'",
    )]);
    // The largest accepted number of operators must fit the databases' own nesting limits.
    let long = format!("T{}", " | where id == 1".repeat(38));
    expect(&[(&format!("{long} | project id"), "1")]);
    let grows = format!("T | where id == 1{} | project id", " | extend id = id % 7".repeat(6));
    expect(&[(&grows, "1")]);
}

#[test]
fn overflow_is_an_error_and_not_a_wrong_result() {
    let (schema, policy) = (schema(), policy());
    let translator = Translator::new(&schema, &policy).unwrap();
    let mut db = connect();
    for query in [
        "T | extend x = big * 4000000000 | summarize sum(x)",
        "T | extend x = -big * 4000000000 | summarize sum(x)",
        "T | extend x = big * 9000000000",
        "T | extend x = v * 1e308 * 1e10",
    ] {
        assert!(db.postgres(&translator.compile(query, Dialect::Postgres).unwrap()).is_err(), "postgres: {query}");
        assert!(db.mysql(&translator.compile(query, Dialect::MySql).unwrap()).is_err(), "mysql: {query}");
    }
}

/// Every query in the core's exact-output test must also run.
#[test]
fn golden_queries_run() {
    let schema = Schema::new([Table::new("Events")
        .source([TABLE])
        .column("tenant", ScalarType::Long)
        .column("id", ScalarType::Long)
        .column("name", ScalarType::String)
        .column("ts", ScalarType::DateTime)
        .column("v", ScalarType::Real)
        .column("ok", ScalarType::Bool)])
    .unwrap();
    let policy =
        AccessPolicy::new().allow_rows("Events", RowFilter::equals("tenant", 1)).hide_column("Events", "tenant");
    let translator = Translator::new(&schema, &policy).unwrap().max_rows(1000);
    let mut db = connect();
    for query in include_str!("../../kaycue-core/tests/queries.kql").lines() {
        // Rows without a defined order can differ, so compare them sorted.
        let mut pg = db
            .postgres(&translator.compile(query, Dialect::Postgres).unwrap())
            .unwrap_or_else(|e| panic!("{query}: {e}"));
        let mut my =
            db.mysql(&translator.compile(query, Dialect::MySql).unwrap()).unwrap_or_else(|e| panic!("{query}: {e}"));
        // `take` without a total order may choose different rows.
        if !query.contains("limit") {
            pg.sort();
            my.sort();
            assert_eq!(pg, my, "{query}");
        }
    }
}
