"""Runs KQL queries against a real database.

By default, this is SQLite in memory. To use another database, set DATABASE_URL to a sqlite:,
postgres://, or mysql:// address. It creates the table kaycue_python_example, and removes it at the end.
"""

import os

from database import open_database

from kaycue import KayCue, KqlError

# 1. Describe the tables once, when the application starts.
kaycue = KayCue(
    tables={
        "Events": {
            "source": "kaycue_python_example",
            "columns": {
                "tenant_id": "long",
                "id": "long",
                "level": "string",
                "created_at": "datetime",
                "duration": "real",
            },
        },
    },
)
db = open_database(os.environ.get("DATABASE_URL", "sqlite::memory:"), kaycue)

# 2. Decide what the current user may read. A real application takes this from the login session.
user = kaycue.for_user(
    tables={"Events": {"where": {"tenant_id": 42}, "hide": ["tenant_id"]}},
    max_rows=1000,
)


# 3. Translate and run what the user typed.
def run_kql(query: str) -> None:
    print(f"\n> {query}")
    try:
        compiled = user.compile(query, db.dialect)
    except KqlError as error:
        for diagnostic in error.diagnostics:
            start, end = diagnostic.span.start, diagnostic.span.end
            print(f"  {' ' * start}{'^' * max(1, end - start)} {diagnostic.message}")
        return
    for row in db.run(compiled.sql, compiled.params):
        print(f"  {row}")


timestamp = {"postgres": "timestamptz", "mysql": "datetime(6)", "sqlite": "text"}[db.dialect]
print(f"Using {db.dialect}.")
db.run(
    "CREATE TABLE kaycue_python_example (tenant_id bigint, id bigint, level varchar(20),"
    f" created_at {timestamp}, duration double precision)",
    (),
)
try:
    db.run(
        """INSERT INTO kaycue_python_example VALUES
        (42, 1, 'error', '2024-01-01 10:05:00', 1.5), (42, 2, 'info', '2024-01-01 10:40:00', 0.2),
        (42, 3, 'Error', '2024-01-01 11:10:00', 2.5), (7, 4, 'error', '2024-01-01 11:20:00', 9)""",
        (),
    )

    run_kql("Events | where level =~ 'error' | sort by duration")
    run_kql("Events | summarize count(), avg(duration) by hour = bin(created_at, 1h) | sort by hour asc")
    run_kql("Events | where levl == 'error'")
    run_kql("Events | where tenant_id == 7")

    # 4. Help the user type. An editor sends the text and the cursor position.
    text = "Events | where le"
    suggestions = [f"{item.label} ({item.detail})" for item in user.complete(text, len(text)).items]
    print(f'\nSuggestions after "{text}": {suggestions}')
finally:
    db.run("DROP TABLE kaycue_python_example", ())
    db.close()
