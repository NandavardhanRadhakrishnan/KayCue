// Command copydist copies the files that `cargo xtask dist` builds into this package.
// `go generate` runs it in the package's directory.
package main

import (
	"log"
	"os"
	"path/filepath"
)

func main() {
	log.SetFlags(0)
	for _, name := range []string{"kaycue.wasm", "LICENSE", "NOTICE", "THIRD_PARTY_LICENSES.txt"} {
		data, err := os.ReadFile(filepath.Join("..", "..", "dist", name))
		if err != nil {
			log.Fatalf("Run `cargo xtask dist` in the repository first: %v", err)
		}
		if err := os.WriteFile(name, data, 0o644); err != nil {
			log.Fatal(err)
		}
	}
}
