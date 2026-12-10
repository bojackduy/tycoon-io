#!/usr/bin/env bash
# Builds the npm package from the release archives: one package that holds the
# binary of every platform under bin/<platform>-<cpu>/, and a launcher that
# runs the right one.
#
# usage: scripts/npm-packages.sh <version> <archives dir> <output dir>
set -euo pipefail

version=${1:?version}
dist=${2:?directory with the release archives}
out=${3:?output directory}
root=$(cd "$(dirname "$0")/.." && pwd)
repo=https://github.com/bojackduy/tycoon-io

# folder (Node's process.platform-process.arch), release archive
platforms=(
  "linux-x64    tycoon-io-linux-x86_64.tar.gz"
  "linux-arm64  tycoon-io-linux-aarch64.tar.gz"
  "darwin-x64   tycoon-io-osx-x86_64.tar.gz"
  "darwin-arm64 tycoon-io-osx-aarch64.tar.gz"
  "win32-x64    tycoon-io-windows-x86_64.zip"
)

rm -rf "$out/tycoon-io"
for row in "${platforms[@]}"; do
  read -r folder archive <<< "$row"
  dir="$out/tycoon-io/bin/$folder"
  mkdir -p "$dir"
  if [[ $archive == *.zip ]]; then
    unzip -qo "$dist/$archive" -d "$dir"
    test -f "$dir/tycoon-io.exe"
  else
    tar -xzf "$dist/$archive" -C "$dir"
    chmod 755 "$dir/tycoon-io"
  fi
  # Each archive carries a LICENSE beside the binary; the package has one at the top.
  rm -f "$dir/LICENSE"
done

mkdir -p "$out/tycoon-io/bin"
cp "$root/npm/launcher.js" "$out/tycoon-io/bin/tycoon-io.js"
chmod +x "$out/tycoon-io/bin/tycoon-io.js"
# The repository README, with its relative links made absolute so they work on
# npmjs.com: screenshots from raw files, everything else from the repository.
sed -E \
  -e "s#\]\((assets/[^)]*\.png)\)#](https://raw.githubusercontent.com/bojackduy/tycoon-io/main/\1)#g" \
  -e "s#\]\(((src|specs|assets)/[^)]*|LICENSE)\)#]($repo/blob/main/\1)#g" \
  "$root/README.md" > "$out/tycoon-io/README.md"
cp "$root/LICENSE" "$out/tycoon-io/LICENSE"
cat > "$out/tycoon-io/package.json" << JSON
{
  "name": "@bojackduy/tycoon-io",
  "version": "$version",
  "description": "A property-trading board game in your terminal: pixel art, mouse play, bots and online rooms.",
  "homepage": "https://bojackduy.github.io/tycoon-io/",
  "bugs": "$repo/issues",
  "bin": {
    "tycoon-io": "bin/tycoon-io.js"
  },
  "repository": {
    "type": "git",
    "url": "git+$repo.git"
  },
  "keywords": ["board-game", "terminal", "tui", "cli", "game", "multiplayer", "terminal-game", "rust", "ratatui", "pixel-art"],
  "license": "AGPL-3.0-or-later"
}
JSON
