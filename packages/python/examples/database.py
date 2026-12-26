"""Opens a database connection that is set up the way KayCue needs."""

import sqlite3
import time
from collections.abc import Callable, Sequence
from dataclasses import dataclass
from typing import Any
from urllib.parse import unquote, urlsplit

from kaycue import Dialect, KayCue

# Stop slow queries, because a valid query can still be expensive.
TIMEOUT_SECONDS = 5

Param = bool | int | float | str
Row = dict[str, Any]


@dataclass
class Database:
    dialect: Dialect
    run: Callable[[str, Sequence[Param]], list[Row]]
    """Runs one statement with its parameters, and returns the rows."""
    close: Callable[[], None]


def open_database(url: str, kaycue: KayCue) -> Database:
    if url.startswith("sqlite:"):
        return open_sqlite(url.removeprefix("sqlite:"))
    if url.startswith("postgres"):
        return open_postgres(url, kaycue)
    return open_mysql(url, kaycue)


def open_sqlite(path: str) -> Database:
    connection = sqlite3.connect(path, isolation_level=None)

    def run(sql: str, params: Sequence[Param] = ()) -> list[Row]:
        # SQLite calls the handler regularly, and stops the query when the handler returns True.
        deadline = time.monotonic() + TIMEOUT_SECONDS
        connection.set_progress_handler(lambda: time.monotonic() > deadline, 10_000)
        cursor = connection.execute(sql, params)
        names = [column[0] for column in cursor.description or []]
        return [dict(zip(names, row, strict=True)) for row in cursor]

    return Database("sqlite", run, connection.close)


def open_postgres(url: str, kaycue: KayCue) -> Database:
    import psycopg
    from psycopg.rows import dict_row

    connection = psycopg.connect(url, autocommit=True, options=f"-c statement_timeout={TIMEOUT_SECONDS}s")
    # Without this, some datetimes would use the server's time zone.
    connection.execute(kaycue.session_setup("postgres"))

    def run(sql: str, params: Sequence[Param] = ()) -> list[Row]:
        # A raw cursor uses the $1 placeholders that KayCue writes. The normal cursor expects %s.
        with psycopg.RawCursor(connection, row_factory=dict_row) as cursor:
            cursor.execute(sql, params)
            return cursor.fetchall() if cursor.description else []

    return Database("postgres", run, connection.close)


def open_mysql(url: str, kaycue: KayCue) -> Database:
    import mysql.connector

    # `use_pure` is important. The driver's C extension binds a float with only 32 bits, so a
    # comparison with a value such as 0.1 would silently return the wrong rows.
    connection = mysql.connector.connect(**mysql_options(url), autocommit=True, use_pure=True)
    with connection.cursor() as cursor:
        cursor.execute(kaycue.session_setup("mysql"))
        cursor.execute(f"SET max_execution_time = {TIMEOUT_SECONDS * 1000}")

    def run(sql: str, params: Sequence[Param] = ()) -> list[Row]:
        # A prepared cursor binds the values. The normal cursor would insert them into the SQL text.
        with connection.cursor(prepared=True, dictionary=True) as cursor:
            cursor.execute(sql, tuple(params))
            rows: list[Any] = cursor.fetchall() if cursor.description else []
            # The driver returns text as bytes when its collation is binary, as in KayCue's results.
            return [{k: v.decode() if isinstance(v, bytes) else v for k, v in row.items()} for row in rows]

    return Database("mysql", run, connection.close)


def open_pymysql(url: str, kaycue: KayCue) -> Database:
    """An alternative to `open_mysql` for applications that already use PyMySQL."""
    import pymysql
    from pymysql.cursors import DictCursor

    connection = pymysql.connect(**mysql_options(url), autocommit=True, cursorclass=DictCursor)
    with connection.cursor() as cursor:
        cursor.execute(kaycue.session_setup("mysql"))
        cursor.execute(f"SET max_execution_time = {TIMEOUT_SECONDS * 1000}")

    def run(sql: str, params: Sequence[Param] = ()) -> list[Row]:
        # PyMySQL cannot bind values. Therefore, it stores them in variables, with its own escaping,
        # and the server binds the variables to the unchanged SQL.
        names = [f"@kaycue_{index}" for index in range(len(params))]
        assignments = ", ".join(f"{name} = %s" for name in ["@kaycue_sql", *names])
        with connection.cursor() as cursor:
            cursor.execute(f"SET {assignments}", (sql, *params))
            cursor.execute("PREPARE kaycue FROM @kaycue_sql")
            cursor.execute("EXECUTE kaycue" + (f" USING {', '.join(names)}" if names else ""))
            return list(cursor.fetchall())

    return Database("mysql", run, connection.close)


def mysql_options(url: str) -> dict[str, Any]:
    parts = urlsplit(url)
    return {
        "host": parts.hostname or "127.0.0.1",
        "port": parts.port or 3306,
        "user": unquote(parts.username or ""),
        "password": unquote(parts.password or ""),
        "database": unquote(parts.path.removeprefix("/")),
        "charset": "utf8mb4",
    }
