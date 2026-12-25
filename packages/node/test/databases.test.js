// Checks that the real drivers accept KayCue's parameters. The SQL itself is tested in
// crates/kaycue-db-tests, which uses the same environment variables.
import assert from "node:assert/strict";
import test from "node:test";
import { openDatabase } from "../examples/database.js";
import { KayCue } from "../src/index.js";

const kaycue = new KayCue({
  tables: { T: { source: "kaycue_node_test", columns: { id: "long", name: "string", ts: "datetime", v: "real", ok: "bool" } } },
});
const user = kaycue.forUser({ tables: { T: { where: { id: [1, 2, 9007199254740993n] } } }, maxRows: 100 });

for (const [name, variable] of [["Postgres", "KAYCUE_POSTGRES_URL"], ["MySQL", "KAYCUE_MYSQL_URL"]]) {
  test(name, async () => {
    assert(process.env[variable], `Set ${variable} to run this test.`);
    const url = new URL(process.env[variable]);
    if (name === "MySQL" && url.hostname === "127.0.0.1") {
      // mysql2 needs this for a password login without TLS, which is safe only on one machine.
      url.searchParams.set("allowPublicKeyRetrieval", "true");
    }
    const db = await openDatabase(url.href, kaycue);
    const statement = (sql) => db.run({ sql, params: [] });
    const run = (query) => db.run(user.compile(query, db.dialect));
    const timestamp = db.dialect === "postgres" ? "timestamptz" : "datetime(6)";
    await statement("DROP TABLE IF EXISTS kaycue_node_test");
    await statement(`CREATE TABLE kaycue_node_test (id bigint, name varchar(20), ts ${timestamp}, v double precision, ok boolean)`);
    try {
      await statement(`INSERT INTO kaycue_node_test VALUES (1, 'a', '2024-01-01 10:00:00', 0.1, true),
        (2, 'é😀', '2024-01-01 11:00:00', 1e300, false), (9007199254740993, 'A', NULL, NULL, NULL), (3, 'b', NULL, 1, true)`);

      const ids = async (query) => (await run(`${query} | project id`)).map((r) => String(r.id));
      assert.deepEqual(await ids("T | sort by id asc"), ["1", "2", "9007199254740993"]);
      assert.deepEqual(await ids("T | where id == 9007199254740993"), ["9007199254740993"]);
      assert.deepEqual(await ids("T | where v == 0.1 and ok == true"), ["1"]);
      assert.deepEqual(await ids("T | where v == 1e300 and ok == false"), ["2"]);
      assert.deepEqual(await ids("T | where name == 'é😀'"), ["2"]);
      assert.deepEqual(await ids("T | where name =~ 'a' | sort by id asc | take 1"), ["1"]);
      assert.deepEqual(await ids("T | where ts between (datetime(2024-01-01T10:30:00Z) .. 1h)"), ["2"]);

      const [row] = await run("T | where id == 1 | extend day = bin(ts, 1d)");
      assert.equal(row.ts.toISOString(), "2024-01-01T10:00:00.000Z");
      assert.equal(row.day.toISOString(), "2024-01-01T00:00:00.000Z");
    } finally {
      await statement("DROP TABLE kaycue_node_test");
      await db.close();
    }
  });
}
