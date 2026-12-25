"""Copies the files that `cargo xtask dist` builds into this package."""

import shutil
from pathlib import Path

package = Path(__file__).resolve().parent.parent
dist = package.parent.parent / "dist"

shutil.copyfile(dist / "kaycue.wasm", package / "src" / "kaycue" / "kaycue.wasm")
for name in ["LICENSE", "NOTICE", "THIRD_PARTY_LICENSES.txt"]:
    shutil.copyfile(dist / name, package / name)
