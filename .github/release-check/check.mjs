import { KayCue } from "kaycue";

const kaycue = new KayCue({ tables: { T: { columns: { id: "long" } } } });
const query = kaycue.forUser({ tables: { T: { where: { id: 42 } } } }).compile("T", "postgres");
if (query.params[0] !== 42n) throw new Error(query.sql);
console.log("Node.js works.");
