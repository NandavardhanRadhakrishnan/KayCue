<?php

// Copies the files that `cargo xtask dist` builds into this package.

declare(strict_types=1);

foreach (['kaycue.wasm', 'LICENSE', 'NOTICE', 'THIRD_PARTY_LICENSES.txt'] as $name) {
    if (!copy(__DIR__ . "/../../../dist/{$name}", __DIR__ . "/../{$name}")) {
        fwrite(STDERR, "Run `cargo xtask dist` first.\n");
        exit(1);
    }
}
