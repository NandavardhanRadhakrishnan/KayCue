// Copies the files that `cargo xtask dist` builds into this package.
import { copyFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const copy = (from, to) =>
  copyFileSync(fileURLToPath(new URL(`../../../dist/${from}`, import.meta.url)), fileURLToPath(new URL(`../${to}`, import.meta.url)));

copy("kaycue.wasm", "src/kaycue.wasm");
for (const name of ["LICENSE", "NOTICE", "THIRD_PARTY_LICENSES.txt"]) {
  copy(name, name);
}
