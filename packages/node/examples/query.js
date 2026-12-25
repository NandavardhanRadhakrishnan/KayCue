// Runs KQL queries against a real database. By default, this is SQLite in memory. To use another
// database, set DATABASE_URL to a sqlite:, postgres://, or mysql:// address.
// It creates the table kaycue_example, and removes it at the end.
import { KayCue, KqlError } from "../src/index.js";
import { openDatabase } from "./database.js";

const url = process.env.DATABASE_URL ?? "sqlite::memory:";

// 1. Describe the tables once, when the application starts.
const kaycue = new KayCue({
  tables: {
    Events: {
      source: "kaycue_example",
      columns: { tenant_id: "long", id: "long", level: "string", created_at: "datetime", duration: "real" },
    },
  },
});
const db = await openDatabase(url, kaycue);

// 2. Decide what the current user may read. A real application takes this from the login session.
const user = kaycue.forUser({
  tables: { Events: { where: { tenant_id: 42 }, hide: ["tenant_id"] } },
  maxRows: 1000,
});

// 3. Translate and run what the user typed.
async function runKql(query) {
  console.log(`\n> ${query}`);
  try {
    console.table(await db.run(user.compile(query, db.dialect)));
  } catch (error) {
    if (!(error instanceof KqlError)) {
      throw error;
    }
    for (const { message, span } of error.diagnostics) {
      console.log(`  ${" ".repeat(span.start)}${"^".repeat(Math.max(1, span.end - span.start))} ${message}`);
    }
  }
}

const statement = (sql) => db.run({ sql, params: [] });
const timestamp = { postgres: "timestamptz", mysql: "datetime(6)", sqlite: "text" }[db.dialect];
console.log(`Using ${db.dialect}.`);
await statement(
  `CREATE TABLE kaycue_example (tenant_id bigint, id bigint, level varchar(20), created_at ${timestamp}, duration double precision)`,
);
try {
  await statement(`INSERT INTO kaycue_example VALUES
    (42, 1, 'error', '2024-01-01 10:05:00', 1.5), (42, 2, 'info', '2024-01-01 10:40:00', 0.2),
    (42, 3, 'Error', '2024-01-01 11:10:00', 2.5), (7, 4, 'error', '2024-01-01 11:20:00', 9)`);

  await runKql("Events | where level =~ 'error' | sort by duration");
  await runKql("Events | summarize count(), avg(duration) by hour = bin(created_at, 1h) | sort by hour asc");
  await runKql("Events | where levl == 'error'");
  await runKql("Events | where tenant_id == 7");

  // 4. Help the user type. An editor sends the text and the cursor position.
  const text = "Events | where le";
  const { items } = user.complete(text, text.length);
  console.log(`\nSuggestions after "${text}":`, items.map((i) => `${i.label} (${i.detail})`));
} finally {
  await statement("DROP TABLE kaycue_example");
  await db.close();
}
