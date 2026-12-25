# KayCue

KayCue lets an application give its users a way to query its database in Kusto Query Language (KQL). It translates KQL into parameterized Postgres, MySQL, or SQLite queries, enforces the application's access rules, and provides the data for autocomplete, hover, and error highlighting.

KayCue never connects to a database. The application runs the queries that it generates.

The first version is the Rust core in `crates/kaycue-core`. `packages/node` contains a sample wrapper for Node.js, and its [README](packages/node/README.md) explains how to use it. Wrappers for other languages do not exist yet.

For a Rust example, the supported column types, and what the application must do, see the documentation at the top of `crates/kaycue-core/src/lib.rs`.

## Supported KQL

- Operators: `where`, `project`, `extend`, `summarize`, `sort`, `top`, `take`, `count`, and `distinct`.
- Aggregates: `count`, `countif`, `dcount`, `sum`, `avg`, `min`, and `max`.
- Functions: `ago`, `bin`, `coalesce`, `iff`, `isempty`, `isnotempty`, `isnotnull`, `isnull`, `not`, `now`, `strcat`, and `strlen`.

Any other KQL feature produces an error that names the feature.
