// Collects the licenses of the Rust libraries that are compiled into kaycue.wasm. Their licenses
// require that the package includes these texts.
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";

const STANDARD_LIBRARY = `The Rust standard library
https://github.com/rust-lang/rust
Copyright (c) The Rust Project contributors

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.`;

export function thirdPartyLicenses(root, target) {
  const cargo = (...args) => execFileSync("cargo", args, { cwd: root, encoding: "utf8", maxBuffer: 1 << 28 });
  // Macros run only during the build, so their code is not in the result.
  const tree = cargo("tree", "--locked", "-p", "kaycue-wasm", "--target", target, "-e", "normal,no-proc-macro", "--prefix", "none", "--format", "{p}");
  const included = new Set(tree.split("\n").map((line) => line.split(" ").slice(0, 2).join(" ")));
  const { packages } = JSON.parse(cargo("metadata", "--locked", "--format-version", "1"));

  const sections = packages
    // Packages without a source are part of KayCue itself.
    .filter((p) => p.source && included.has(`${p.name} v${p.version}`))
    .sort((a, b) => (a.name < b.name ? -1 : 1))
    .map((p) => {
      if (!/\bMIT\b/.test(p.license ?? "") || /\bAND\b/.test(p.license)) {
        throw new Error(`Check the license of ${p.name} (${p.license}), and update licenses.js to include it.`);
      }
      const text = readFileSync(join(dirname(p.manifest_path), "LICENSE-MIT"), "utf8");
      return `${p.name} ${p.version}\n${p.repository}\n\n${text.replaceAll("\r\n", "\n").trim()}`;
    });
  const intro = "KayCue contains compiled code from these projects. Each one is used under the MIT License.";
  return `${[intro, ...sections, STANDARD_LIBRARY].join(`\n\n${"-".repeat(78)}\n\n`)}\n`;
}
