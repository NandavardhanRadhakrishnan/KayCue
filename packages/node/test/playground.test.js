import assert from "node:assert/strict";
import { get } from "node:http";
import test from "node:test";
import { startPlayground } from "../examples/playground/server.js";

test("the playground answers the editor's requests", async () => {
  const playground = await startPlayground("sqlite::memory:", 0);
  try {
    const post = async (action, body, headers = { "content-type": "application/json" }) => {
      const response = await fetch(`${playground.address}/api/${action}`, { method: "POST", headers, body: JSON.stringify(body) });
      return { status: response.status, ...(await response.json()) };
    };
    const ask = (action, query, more) => post(action, { tenant: 42, query, ...more });

    assert.match(await (await fetch(playground.address)).text(), /KayCue playground/);
    assert.deepEqual((await ask("complete", "", { offset: 0 })).items.map((i) => i.label), ["Events", "Users"]);
    assert.equal((await ask("hover", "Events | where level == 'a'", { offset: 16 })).hover.title, "level: string");
    assert.equal((await ask("check", "Events | where levl == 'a'")).diagnostics.length, 1);
    assert.equal((await ask("run", "Events | where levl == 'a'")).diagnostics[0].code, "unknown_column");

    const count = async (tenant) => (await post("run", { tenant, query: "Events | count" })).rows[0].Count;
    assert.deepEqual([await count(42), await count(7)], [90, 30]);
    assert.equal((await ask("complete", "Events | where ", { offset: 15 })).items.some((i) => i.label === "tenant_id"), false);
    assert.equal((await post("run", { tenant: 1, query: "Events" })).status, 400);
    assert.equal((await ask("run", undefined)).status, 400);
    assert.equal((await ask("complete", "Events", { offset: "x" })).status, 400);
    assert.equal((await ask("toString", "Events")).status, 404);

    // Another website cannot send JSON here without permission, or reach the server under its own name.
    assert.equal((await post("run", { tenant: 42, query: "Events" }, { "content-type": "text/plain" })).status, 415);
    const status = await new Promise((resolve) =>
      get(playground.address, { headers: { host: "example.com" } }, (r) => resolve(r.resume().statusCode)),
    );
    assert.equal(status, 403);
  } finally {
    await playground.close();
  }
});
