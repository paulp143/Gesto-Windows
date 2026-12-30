#!/bin/bash
# Creates the draft release for a tag: setup file, checksum and text.
# Usage: publish-draft.sh vX.Y.Z <folder with the setup file>. Environment: GH_TOKEN, GH_REPO.
# With DRY_RUN=1 it only prints the text.
set -euo pipefail

[ $# -eq 2 ] || { echo "usage: publish-draft.sh vX.Y.Z DIR" >&2; exit 2; }
root=$(cd "$(dirname "$0")/../.." && pwd)
tag=$1
version=${tag#v}
name="Gesto-Setup-$version.exe"
cd "$2"
[ -f "$name" ] || { echo "error: $name not found" >&2; exit 1; }

if command -v sha256sum >/dev/null; then sum=(sha256sum); else sum=(shasum -a 256); fi
"${sum[@]}" "$name" > "$name.sha256"
hash=$(cut -d ' ' -f 1 "$name.sha256")

# The part of a release notes file below the heading of this version.
section() {
  awk -v heading="## $version" '$0 == heading { on = 1; next } /^## / { on = 0 } on' "$1"
}

text=$(mktemp)
trap 'rm -f "$text"' EXIT
{
  sed -e "s/@VERSION@/$version/g" -e "s/@SHA256@/$hash/g" "$root/scripts/release/release-text.md"
  printf '\n# Neuerungen\n'
  section "$root/ReleaseNotes.md"
  printf '\n# What’s new\n'
  section "$root/ReleaseNotes.en.md"
} > "$text"
if [ "${DRY_RUN:-}" = 1 ]; then
  cat "$text"
  exit 0
fi

# `gh release view` does not reliably find drafts. A failing list must not pass for "no release".
existing=$(gh release list --limit 1000 --json tagName --jq '.[].tagName')
if grep -Fxq -- "$tag" <<< "$existing"; then
  echo "error: release $tag exists, delete it first" >&2
  exit 1
fi
gh release create "$tag" "$name" "$name.sha256" --draft --verify-tag \
  --title "Gesto $version" --notes-file "$text"
