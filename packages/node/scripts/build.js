// Compiles the Rust core to WebAssembly and copies it into the package, with the license files.
import { execFileSync } from "node:child_process";
import { copyFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { thirdPartyLicenses } from "./licenses.js";

const root = fileURLToPath(new URL("../../../", import.meta.url));
const target = "wasm32-unknown-unknown";

try {
  execFileSync("cargo", ["build", "--locked", "--release", "-p", "kaycue-wasm", "--target", target, "--target-dir", "target"], {
    cwd: root,
    stdio: "inherit",
  });
} catch (error) {
  console.error(
    error.code === "ENOENT"
      ? "\nThe build needs Rust. Install it from https://rustup.rs."
      : `\nIf the error says that the target is missing, run: rustup target add ${target}`,
  );
  process.exit(1);
}
copyFileSync(`${root}target/${target}/release/kaycue_wasm.wasm`, fileURLToPath(new URL("../src/kaycue.wasm", import.meta.url)));

const inPackage = (name) => fileURLToPath(new URL(`../${name}`, import.meta.url));
for (const name of ["LICENSE", "NOTICE"]) {
  copyFileSync(`${root}${name}`, inPackage(name));
}
writeFileSync(inPackage("THIRD_PARTY_LICENSES.txt"), thirdPartyLicenses(root, target));
