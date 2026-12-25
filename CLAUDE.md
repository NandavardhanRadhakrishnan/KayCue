# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Goal

KayCue lets any application, in any language, give its users a way to query its database in Kusto Query Language (KQL).

## Status

The repository contains no code yet, so there are no build, lint, or test commands. Add them here, including how to run a single test, when the first code lands.

## Confirmed requirements

1. KayCue is a library that applications written in any language can use.
2. KQL is the only query language it accepts.
3. It works with multiple databases, and the same query should work on each of them.
4. The application decides what data its users can query.
5. End users, who are mostly developers, write the queries.
6. It gives the frontend the data it needs for features such as autocomplete hints.
7. It does not need to include a query editor.
8. It must be possible to add MongoDB support later.
9. An unsupported KQL feature returns a clear error, never a wrong result. If any supported database cannot run a feature correctly, either natively or through emulation, KayCue rejects that feature on every database. For example, a feature that works on Postgres but not on MySQL is rejected on both.
10. KayCue generates the database query, and the application runs it. KayCue never connects to the database. The application supplies the schema and enforces query timeouts.
11. It reports errors with their position in the query, and provides hover information.
12. Values are always passed as bound parameters. Table and column names must match the schema and are always quoted.
13. The application can add mandatory filters that users cannot remove, such as `tenant_id = 42`. They apply every time a table is read, including inside joins and unions. A table without an access rule is rejected, and the application can hide columns.
14. The first version supports `where`, `project`, `extend`, `summarize`, `sort`, `top`, `take`, `count`, and `distinct`. `join` and `union` come later.
15. A new database must support everything KayCue already accepts before it is added, so that existing queries never break.
16. The core is built first, without any language wrappers.

## Open decision

The core's implementation language is not decided. Rust is proposed, and the project owner is comparing it with C and C++. Do not write core code until they choose.

## What the requirements imply for the design

- MongoDB does not use SQL. Therefore, the representation between the KQL parser and the database backends must not assume SQL, and SQL generation belongs in the backends.
- Autocomplete has to work while the user is still typing. Therefore, the parser must handle incomplete queries and keep source positions, instead of stopping at the first error.
- Databases differ in behavior as well as syntax, so a direct translation can return different results. For example, KQL `==` is case-sensitive, but MySQL's default collations compare strings case-insensitively. KQL also sorts in descending order by default with nulls last, but Postgres puts nulls first in descending order.
- Autocomplete and error messages must respect the application's access rules, because suggesting a hidden table or column reveals that it exists.
