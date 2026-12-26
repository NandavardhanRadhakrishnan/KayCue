# KayCue for Rust

This crate lets your application's users query your Postgres, MySQL, or SQLite database in Kusto Query Language (KQL). It translates KQL into parameterized SQL, and your application runs that SQL with its own database driver. It has no dependencies and no unsafe code.

The packages for [other languages](https://github.com/ndavrs/KayCue#languages) use the same code, compiled to WebAssembly.

## Install

```bash
cargo add kaycue
```

## Use

```rust
use kaycue::{AccessPolicy, Dialect, RowFilter, ScalarType, Schema, Table, Translator};

fn main() {
    // Create this once, when the application starts.
    let schema = Schema::new([Table::new("Events")
        .source(["public", "events"])
        .column("tenant_id", ScalarType::Long)
        .column("id", ScalarType::Long)
        .column("level", ScalarType::String)])
    .expect("the schema is valid");

    // Create this for each request, from the login session.
    let policy = AccessPolicy::new()
        .allow_rows("Events", RowFilter::equals("tenant_id", 42))
        .hide_column("Events", "tenant_id");
    let translator = Translator::new(&schema, &policy).expect("the policy is valid").max_rows(1000);

    match translator.compile("Events | where level == 'error' | take 10", Dialect::Postgres) {
        Ok(query) => println!("{}\n{:?}", query.sql, query.params),
        Err(errors) => errors.iter().for_each(|e| println!("{:?}: {}", e.span, e.message)),
    }
}
```

Bind `query.params` in order. The [database tests](https://github.com/ndavrs/KayCue/blob/main/crates/kaycue-db-tests/tests/databases.rs) show how to do this with the `postgres`, `mysql`, and `rusqlite` crates.

- A user can query only the tables that the policy names. Every other table, and every hidden column, looks as if it does not exist.
- For Postgres and MySQL, run `Dialect::session_setup` on every new connection. Otherwise, some date results are wrong.
- Set a query timeout, because a valid query can still be slow.
- Do not show a `ConfigError` to users. It means that the application made a mistake in the schema or the policy.

The [documentation](https://docs.rs/kaycue) lists the column types and the differences from Kusto.

## Support an editor

`Translator` also provides `check`, `complete`, and `hover`. Their positions are byte offsets. `utf16_offset` and `byte_offset` convert them for an editor in a browser.

## Supported KQL

See the [main README](https://github.com/ndavrs/KayCue/blob/main/README.md#supported-kql). KayCue reports an error for anything else.

## License

KayCue is available under the [Apache License 2.0](https://www.apache.org/licenses/LICENSE-2.0).

KayCue is an independent project. It is not affiliated with, endorsed by, or sponsored by Microsoft. It uses the names "Kusto Query Language" and "KQL" only to describe the query language that it accepts. Microsoft and Azure are trademarks of the Microsoft group of companies.
