#!/usr/bin/env bash
# Build the release folder and archive it:
#
#   dist/sc-watch-mfd/                                 the folder people unpack and run
#   dist/sc-watch-mfd-<version>-windows-x86_64.zip     or
#   dist/sc-watch-mfd-<version>-linux-x86_64.tar.gz
#
# SC All-In-One installs the MFD as a module from these packages: it picks the
# file whose name ends in windows-x86_64.zip or linux-x86_64.tar.gz, and
# expects one top folder with the program in it.
#
# Run after `cargo build --release --locked`. Works in Git Bash on Windows (as
# on the GitHub runner) and on Linux.
set -euo pipefail
cd "$(dirname "$0")/.."

version=$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2)
case "$(uname -s)" in
  MINGW* | MSYS* | CYGWIN*) os=windows; exe=.exe ;;
  Linux) os=linux; exe= ;;
  *) echo "unsupported system: $(uname -s)" >&2; exit 1 ;;
esac

out=dist/sc-watch-mfd
rm -rf dist
mkdir -p "$out/licenses"
cp "target/release/sc-watch-mfd$exe" "$out/"
cp README.md "$out/README.md"
# Rocks, lasers and blueprints. Not in a folder called data: SC All-In-One keeps one of that name
# when it removes a module.
cp data/game-data.json "$out/game-data.json"
# The licences go with every copy: MIT for this project's own code, CIG's terms
# for the Star Citizen SDK crates built into it.
cp LICENSE "$out/LICENSE.txt"
cp NOTICE "$out/NOTICE.txt"
cp LICENSES/LicenseRef-StarCitizen-Developer-Terms.txt "$out/licenses/"
if [ -f dist-licenses.html ]; then cp dist-licenses.html "$out/licenses/third-party.html"; fi

if [ "$os" = windows ]; then
  archive="dist/sc-watch-mfd-$version-windows-x86_64.zip"
  if command -v 7z >/dev/null; then
    (cd dist && 7z a -tzip "../$archive" sc-watch-mfd >/dev/null)
  else
    powershell -NoProfile -Command "Compress-Archive -Path dist/sc-watch-mfd -DestinationPath $archive"
  fi
else
  archive="dist/sc-watch-mfd-$version-linux-x86_64.tar.gz"
  tar -czf "$archive" -C dist sc-watch-mfd
fi
echo "$archive"
