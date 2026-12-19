#!/usr/bin/env bash
# Builds one release archive and its checksum into dist/, then tries the program as a user would get it. CI's build
# job runs it for each target; it runs the same in a terminal:
#
#   rustup target add <target>
#   bash .github/package.sh <target> <version>
#
# The version is baked into the program (docs/adr/0001-releases.md); Cargo.toml stays at 0.0.0.
set -euo pipefail

target=${1:?usage: package.sh <target> <version>}
version=${2:?usage: package.sh <target> <version>}

cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."
name="yb-$version-$target"

fail() {
  echo "$name: $1"
  exit 1
}

YB_VERSION=$version cargo build --package yb --release --locked --target "$target"

dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
mkdir -p dist "$dir/in/$name" "$dir/out"
cp "target/$target/release/yb" README.md LICENSE "$dir/in/$name/"
tar -czf "dist/$name.tar.gz" -C "$dir/in" "$name"
(cd dist && shasum -a 256 "$name.tar.gz" >"$name.tar.gz.sha256")

# From here on, only what a user downloads.
(cd dist && shasum -a 256 -c "$name.tar.gz.sha256")
tar -xzf "dist/$name.tar.gz" -C "$dir/out"
program="$dir/out/$name/yb"

kind=$(file -b "$program")
echo "$name: $kind"

reported=$("$program" --version) || fail 'yb --version failed'
[[ $reported == "yb $version" ]] || fail "yb --version printed '$reported', expected 'yb $version'"

echo "$name: ok"
