// Compiles the Rust core to WebAssembly and copies it into the package.
import { execFileSync } from "node:child_process";
import { copyFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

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
