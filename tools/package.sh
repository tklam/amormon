#!/bin/sh
# Build a self-contained amormon for one target and pack it for release.
# Usage: tools/package.sh TARGET     e.g. x86_64-unknown-linux-musl
# SPDX-License-Identifier: GPL-3.0-or-later
set -eu
target=$1
cd "$(dirname "$0")/.."
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)
name=amormon-$version-${target%%-*}-linux

cargo build --release --locked --target "$target"

rm -rf "target/dist/$name"
mkdir -p "target/dist/$name"
cp "target/$target/release/amormon" LICENSE README.md assets/amormon.desktop "target/dist/$name/"
# The guides and example scripts, and the licences and artists of the built-in characters.
for file in docs/*.md examples/scripts/* assets/packs/*/README.md assets/packs/*/CREDITS.csv assets/packs/*/COPYING*; do
    mkdir -p "target/dist/$name/$(dirname "$file")"
    cp "$file" "target/dist/$name/$file"
done
cd target/dist
tar -czf "$name.tar.gz" "$name"
sha256sum "$name.tar.gz" > "$name.tar.gz.sha256"
echo "target/dist/$name.tar.gz"
