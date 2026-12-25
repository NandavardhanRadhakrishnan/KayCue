// Opens a connection pool that is set up the way KayCue needs.
import mysql from "mysql2/promise";
import pg from "pg";

export async function openDatabase(url, kaycue) {
  if (url.startsWith("sqlite:")) {
    // This module is built into Node.js 22.13 and later, so SQLite needs no server or driver.
    const { DatabaseSync } = await import("node:sqlite");
    const database = new DatabaseSync(url.slice("sqlite:".length));
    return {
      dialect: "sqlite",
      // This blocks Node.js while a query runs. For large tables, use a worker thread.
      run: async ({ sql, params }) => database.prepare(sql).all(...params),
      close: async () => database.close(),
    };
  }
  if (url.startsWith("postgres")) {
    const pool = new pg.Pool({
      connectionString: url,
      // Stop slow queries, because a valid query can still be expensive.
      statement_timeout: 5_000,
      // Without this, some datetimes would use the server's time zone.
      onConnect: (client) => client.query(kaycue.sessionSetup("postgres")),
    });
    return {
      dialect: "postgres",
      run: async ({ sql, params }) => (await pool.query(sql, params)).rows,
      close: () => pool.end(),
    };
  }
  const pool = mysql.createPool({
    uri: url,
    // Read datetimes as UTC, and return large integers without losing digits.
    timezone: "Z",
    supportBigNumbers: true,
  });
  pool.on("connection", (connection) => {
    connection.query(kaycue.sessionSetup("mysql"));
    connection.query("SET max_execution_time = 5000");
  });
  return {
    dialect: "mysql",
    // `execute` binds the values. `query` would insert them into the SQL text.
    run: async ({ sql, params }) => (await pool.execute(sql, params))[0],
    close: () => pool.end(),
  };
}
