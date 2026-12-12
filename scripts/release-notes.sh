#!/usr/bin/env bash
# The release notes for one version: its section of CHANGELOG.md, without
# the heading, then how to check what was downloaded. Fails if the
# changelog has no section for it, so a release never goes out unexplained.
#
#   scripts/release-notes.sh 0.1.0
set -euo pipefail

version="${1:?usage: scripts/release-notes.sh <version>}"
changelog="$(dirname "$0")/../CHANGELOG.md"

notes="$(awk -v v="$version" '
  /^## / { if (found) exit; if (index($0, "## " v " ") == 1 || $0 == "## " v) { found = 1; next } }
  found { print }
' "$changelog")"

if [[ -z "${notes//[[:space:]]/}" ]]; then
  echo "CHANGELOG.md has no section for $version." >&2
  exit 1
fi

printf '%s\n\n' "$notes"
cat <<'EOF'
### Verifying the download

Each installer is listed with its SHA-256 in `SHA256SUMS`, and each has a
build provenance attestation. The Docker image is signed with cosign and has
its own attestation. See "Verifying a release" in the README for the commands.
EOF
