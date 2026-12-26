use kaycue::{AccessPolicy, Dialect, RowFilter, ScalarType, Schema, Table, Translator, Value};

fn main() {
    let schema = Schema::new([Table::new("T").column("id", ScalarType::Long)]).unwrap();
    let policy = AccessPolicy::new().allow_rows("T", RowFilter::equals("id", 42));
    let query = Translator::new(&schema, &policy).unwrap().compile("T", Dialect::Postgres).unwrap();
    assert_eq!(query.params, [Value::Long(42)]);
    println!("Rust works.");
}
