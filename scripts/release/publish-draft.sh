#!/bin/bash
# Creates the draft release for a tag: setup file, signature, checksum and text.
# Usage: publish-draft.sh vX.Y.Z <folder with the setup file and its signature>. Environment: GH_TOKEN, GH_REPO and
# GITHUB_SHA, the commit that the setup file was built from.
# With DRY_RUN=1 it only prints the text.
set -euo pipefail

[ $# -eq 2 ] || { echo "usage: publish-draft.sh vX.Y.Z DIR" >&2; exit 2; }
root=$(cd "$(dirname "$0")/../.." && pwd)
tag=$1
version=${tag#v}
name="Gesto-Setup-$version.exe"
cd "$2"
for file in "$name" "$name.sig"; do
  [ -f "$file" ] || { echo "error: $file not found" >&2; exit 1; }
done

if command -v sha256sum >/dev/null; then sum=(sha256sum); else sum=(shasum -a 256); fi
"${sum[@]}" "$name" > "$name.sha256"
hash=$(cut -d ' ' -f 1 "$name.sha256")

# The part of a release notes file below the heading of this version. Like the check of the notes, it
# ignores white space at the end of a line.
section() {
  awk -v heading="## $version" '
    { sub(/[[:space:]]+$/, "") }
    $0 == heading { on = found = 1; next }
    /^## / { on = 0 }
    on
    END { if (!found) { print "error: no section " heading " in " FILENAME > "/dev/stderr"; exit 1 } }
  ' "$1"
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

# The tag may have moved since this run started, or this may be an old run that was started again.
commit=$(gh api "repos/$GH_REPO/commits/tags/$tag" --jq .sha)
if [ "$commit" != "$GITHUB_SHA" ]; then
  echo "error: $tag points to $commit, but this run built $GITHUB_SHA" >&2
  exit 1
fi

# `gh release view` does not reliably find drafts. A failing list must not pass for "no release".
existing=$(gh release list --limit 1000 --json tagName --jq '.[].tagName')
if grep -Fxq -- "$tag" <<< "$existing"; then
  echo "error: release $tag exists, delete it first" >&2
  exit 1
fi
gh release create "$tag" "$name" "$name.sha256" "$name.sig" --draft --verify-tag \
  --title "Gesto $version" --notes-file "$text"
