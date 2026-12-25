// A small web page for trying KQL, with autocomplete, error underlines, and hover text.
//
// This file is the backend that an application would write: it decides what the user can read,
// and passes the editor's questions to KayCue. The browser never talks to the database.
import { readFileSync } from "node:fs";
import { createServer } from "node:http";
import { pathToFileURL } from "node:url";
import { KayCue, KayCueConfigError, KqlError } from "../../src/index.js";
import { openDatabase } from "../database.js";

const kaycue = new KayCue({
  tables: {
    Events: {
      source: "kaycue_playground_events",
      columns: {
        tenant_id: "long",
        id: "long",
        level: "string",
        service: "string",
        message: "string",
        created_at: "datetime",
        duration_ms: "real",
        handled: "bool",
      },
    },
    Users: {
      source: "kaycue_playground_users",
      columns: { tenant_id: "long", id: "long", name: "string", country: "string", signed_up_at: "datetime" },
    },
  },
});

// A real application takes the tenant from the login session, and never from the request.
const TENANTS = new Set([42, 7]);

function queriesFor(tenant) {
  if (!TENANTS.has(tenant)) {
    throw new BadRequest("Unknown tenant.");
  }
  const rule = { where: { tenant_id: tenant }, hide: ["tenant_id"] };
  return kaycue.forUser({ tables: { Events: rule, Users: rule }, maxRows: 200 });
}

class BadRequest extends Error {}

async function createSampleData(db) {
  const timestamp = { postgres: "timestamptz", mysql: "datetime(6)", sqlite: "text" }[db.dialect];
  const statement = (sql) => db.run({ sql, params: [] });
  await dropSampleData(db);
  await statement(`CREATE TABLE kaycue_playground_events (tenant_id bigint, id bigint, level varchar(20),
    service varchar(20), message varchar(100), created_at ${timestamp}, duration_ms double precision, handled boolean)`);
  await statement(`CREATE TABLE kaycue_playground_users (tenant_id bigint, id bigint, name varchar(50),
    country varchar(50), signed_up_at ${timestamp})`);
  const time = (minutes) => new Date(Date.UTC(2024, 0, 1, 8) + minutes * 60_000).toISOString().slice(0, 19).replace("T", " ");
  const kinds = [
    ["info", "web", "Page loaded"],
    ["info", "billing", "Invoice sent"],
    ["warning", "web", "Slow response"],
    ["error", "api", "Request timed out"],
    ["info", "api", "Request finished"],
    ["Error", "billing", "Card was declined"],
  ];
  const events = Array.from({ length: 120 }, (_, i) => {
    const [level, service, message] = kinds[(i * 7 + Math.floor(i / 5)) % kinds.length];
    // Some values are missing, as in real data.
    const duration = i % 11 === 0 ? "NULL" : ((i * 37) % 900) + 0.5;
    return `(${i % 4 === 0 ? 7 : 42}, ${i + 1}, '${level}', '${service}', '${message}', '${time(i * 9)}', ${duration}, ${i % 3 === 0})`;
  });
  await statement(`INSERT INTO kaycue_playground_events VALUES ${events.join(", ")}`);
  await statement(`INSERT INTO kaycue_playground_users VALUES
    (42, 1, 'Asha', 'India', '${time(0)}'), (42, 2, 'Ben', 'Ireland', '${time(3000)}'),
    (42, 3, 'Chen', 'Singapore', '${time(9000)}'), (7, 4, 'Dina', 'Egypt', '${time(100)}')`);
}

async function dropSampleData(db) {
  await db.run({ sql: "DROP TABLE IF EXISTS kaycue_playground_events", params: [] });
  await db.run({ sql: "DROP TABLE IF EXISTS kaycue_playground_users", params: [] });
}

/** Each action receives the request and returns JSON for the editor. */
const actions = {
  complete: (_db, user, { query, offset }) => user.complete(query, offset),
  hover: (_db, user, { query, offset }) => ({ hover: user.hover(query, offset) }),
  check: (_db, user, { query }) => ({ diagnostics: user.check(query) }),
  run: async (db, user, { query }) => {
    try {
      const compiled = user.compile(query, db.dialect);
      return { ...compiled, rows: await db.run(compiled) };
    } catch (error) {
      if (error instanceof KqlError) {
        return { diagnostics: error.diagnostics };
      }
      throw error;
    }
  },
};

async function readJson(request) {
  let body = "";
  request.setEncoding("utf8");
  for await (const chunk of request) {
    body += chunk;
    if (body.length > 200_000) {
      throw new BadRequest("The request is too large.");
    }
  }
  try {
    return Object(JSON.parse(body));
  } catch {
    throw new BadRequest("The request is not valid JSON.");
  }
}

async function handle(db, request, response) {
  const send = (status, type, body) => response.writeHead(status, { "content-type": type }).end(body);
  // JSON has no type for the bigint values in `params`.
  const json = (status, value) =>
    send(status, "application/json", JSON.stringify(value, (_, v) => (typeof v === "bigint" ? v.toString() : v)));

  // Other websites that are open in the same browser must not be able to use this server.
  const host = (request.headers.host ?? "").replace(/:\d+$/, "");
  if (host !== "localhost" && host !== "127.0.0.1") {
    return json(403, { error: "Open this page on localhost." });
  }
  if (request.method === "GET" && request.url === "/") {
    return send(200, "text/html; charset=utf-8", readFileSync(new URL("./index.html", import.meta.url)));
  }
  const name = request.url.replace("/api/", "");
  if (request.method !== "POST" || !Object.hasOwn(actions, name)) {
    return json(404, { error: "Not found." });
  }
  if (request.headers["content-type"] !== "application/json") {
    return json(415, { error: "Send JSON." });
  }
  try {
    const body = await readJson(request);
    json(200, await actions[name](db, queriesFor(body.tenant), body));
  } catch (error) {
    if (error instanceof BadRequest || error instanceof TypeError) {
      return json(400, { error: error.message });
    }
    // Database and configuration errors can reveal private details, so the user gets a general message.
    console.error(error instanceof KayCueConfigError ? `Configuration error: ${error.message}` : error);
    json(500, { error: "The query failed. The server's log has the details." });
  }
}

export async function startPlayground(url, port) {
  const db = await openDatabase(url, kaycue);
  await createSampleData(db);
  const server = createServer((request, response) => handle(db, request, response));
  await new Promise((resolve, reject) => server.once("error", reject).listen(port, "127.0.0.1", resolve));
  return {
    address: `http://localhost:${server.address().port}`,
    dialect: db.dialect,
    close: async () => {
      server.closeAllConnections();
      server.close();
      await dropSampleData(db);
      await db.close();
    },
  };
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const port = Number(process.env.PORT ?? 3000);
  try {
    const playground = await startPlayground(process.env.DATABASE_URL ?? "sqlite::memory:", port);
    console.log(`\nOpen ${playground.address} in your browser. It uses ${playground.dialect}.\nPress Ctrl+C to stop.`);
    process.once("SIGINT", async () => {
      await playground.close();
      process.exit(0);
    });
  } catch (error) {
    if (error.code === "EADDRINUSE") {
      console.error(`Port ${port} is in use. Set the PORT environment variable to another number.`);
    } else if (error.code === "ERR_UNKNOWN_BUILTIN_MODULE") {
      console.error("SQLite needs Node.js 22.13 or later. Update Node.js, or set DATABASE_URL to another database.");
    } else {
      console.error(error);
    }
    process.exit(1);
  }
}
