#!/usr/bin/env bash
# Whether a tag can be released: its version is the one in package.json,
# Cargo.toml and tauri.conf.json, and CHANGELOG.md has a section for it.
# The release workflow runs this before it builds or publishes anything.
#
#   scripts/check-release.sh v0.1.0
set -euo pipefail

tag="${1:?usage: scripts/check-release.sh <tag>}"
root="$(dirname "$0")/.."
version="${tag#v}"

if [[ "$tag" != v* || ! "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$ ]]; then
  echo "The tag $tag isn't v and a version, such as v0.1.0." >&2
  exit 1
fi

cargo="$(awk '
  /^\[/ { in_package = ($0 == "[workspace.package]") }
  in_package && /^version *=/ { gsub(/.*= *"|".*/, ""); print; exit }
' "$root/Cargo.toml")"

wrong=0
for pair in \
  "package.json=$(jq -r .version "$root/package.json")" \
  "Cargo.toml=$cargo" \
  "src-tauri/tauri.conf.json=$(jq -r .version "$root/src-tauri/tauri.conf.json")"; do
  file="${pair%%=*}"
  found="${pair#*=}"
  if [[ "$found" != "$version" ]]; then
    echo "$file says ${found:-no version}, the tag says $version." >&2
    wrong=1
  fi
done

"$root/scripts/release-notes.sh" "$version" > /dev/null || wrong=1

if ((wrong)); then
  echo "Nothing was released. Fix the version or the tag, then tag again." >&2
  exit 1
fi
echo "$tag can be released."
