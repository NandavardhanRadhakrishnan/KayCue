#!/usr/bin/env bash
# Prints the version of KayCue, and fails if a package has a different one.
set -euo pipefail
cd "$(dirname "$0")/../.."

version=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -1)
check() {
  local found
  found=$(sed -n "$2" "$1" | head -1)
  if [ "$found" != "$version" ]; then
    echo "::error::$1 has the version '$found', but Cargo.toml has '$version'." >&2
    exit 1
  fi
}
check packages/python/pyproject.toml 's/^version = "\(.*\)"$/\1/p'
check packages/ruby/lib/kaycue/version.rb 's/.*VERSION = "\(.*\)".*/\1/p'
check packages/dotnet/src/KayCue/KayCue.csproj 's/.*<Version>\(.*\)<\/Version>.*/\1/p'
check packages/node/package.json 's/^  "version": "\(.*\)",$/\1/p'
check packages/php/composer.json 's/^    "version": "\(.*\)",$/\1/p'
check packages/java/pom.xml 's/^  <version>\(.*\)<\/version>$/\1/p'
echo "$version"
