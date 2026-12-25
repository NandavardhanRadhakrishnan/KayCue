use kaycue_core::{AccessPolicy, RowFilter, ScalarType, Schema, Table};

pub fn schema() -> Schema {
    Schema::new([
        Table::new("Events")
            .source(["app", "events"])
            .column("tenant", ScalarType::Long)
            .column("id", ScalarType::Long)
            .column("name", ScalarType::String)
            .column("ts", ScalarType::DateTime)
            .column("v", ScalarType::Real)
            .column("ok", ScalarType::Bool),
        Table::new("Secrets").column("key", ScalarType::String),
    ])
    .unwrap()
}

pub fn policy() -> AccessPolicy {
    AccessPolicy::new().allow_rows("Events", RowFilter::equals("tenant", 42)).hide_column("Events", "tenant")
}
