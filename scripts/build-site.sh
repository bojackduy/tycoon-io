#!/usr/bin/env bash
# Builds the landing page into <output dir>: the files of site/, the
# screenshots it shows from assets/, and the version from Cargo.toml.
#
# usage: scripts/build-site.sh <output dir>
set -euo pipefail

out=${1:?output directory}
cd "$(dirname "$0")/.."
version="$(grep -m1 '^version = "' Cargo.toml | cut -d'"' -f2)"

rm -rf "$out"
mkdir -p "$out/media"
cp -R site/. "$out/"
cargo build --manifest-path browser/Cargo.toml --target wasm32-unknown-unknown --release --locked
wasm-bindgen browser/target/wasm32-unknown-unknown/release/tycoon_browser.wasm \
  --target web --out-dir "$out" --out-name engine --no-typescript
for shot in board throw upgrade chance lobby online; do
  cp "assets/terminal-$shot.png" "$out/media/"
done
sed "s/__VERSION__/${version}/g" site/index.html > "$out/index.html"
echo "Built the landing page for v${version} in ${out}"
