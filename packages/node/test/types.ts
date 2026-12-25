// Checked by the TypeScript compiler, and never run.
import { KayCue, KqlError } from "../src/index.js";

const kaycue = new KayCue({ tables: { Events: { columns: { id: "long" } } } });
const user = kaycue.forUser({ tables: { Events: { where: { id: [1, 2n] }, hide: [] } }, maxRows: 5 });
const { sql, params }: { sql: string; params: unknown[] } = user.compile("Events", "postgres");
user.hover("Events", 0)?.title.toUpperCase();
const report = (error: unknown) => (error instanceof KqlError ? error.diagnostics.map((d) => d.span.start) : []);
report([sql, params]);

// @ts-expect-error A rule must say which rows it allows.
kaycue.forUser({ tables: { Events: {} } });
// @ts-expect-error The two options contradict each other.
kaycue.forUser({ tables: { Events: { allRows: true, where: { id: 1 } } } });
// @ts-expect-error A missing value must not type-check.
kaycue.forUser({ tables: { Events: { where: { id: undefined } } } });
// @ts-expect-error This type does not exist.
new KayCue({ tables: { Events: { columns: { id: "integer" } } } });
