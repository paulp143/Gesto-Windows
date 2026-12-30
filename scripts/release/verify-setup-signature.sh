#!/bin/bash
# Checks the signature <setup file>.sig of a setup file. Fails unless it is genuine.
# Usage: verify-setup-signature.sh X.Y.Z <setup file> <public key file>
set -euo pipefail

folder=$(cd "$(dirname "$0")" && pwd)
# shellcheck source=scripts/release/update-signature.sh
. "$folder/update-signature.sh"

[ $# -eq 3 ] || { echo "usage: verify-setup-signature.sh X.Y.Z SETUP PUBLIC_KEY" >&2; exit 2; }
version=$1
setup=$2
is_version "$version" || { echo "error: $version is not X.Y.Z" >&2; exit 2; }
for file in "$setup" "$setup.sig"; do
  [ -f "$file" ] || { echo "error: $file not found" >&2; exit 2; }
done
key=$(read_public_key "$3")

work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
public_key_pem "$key" > "$work/key.pem"
der_from_raw < "$setup.sig" > "$work/signature.der"
if ! signed_text "$version" "$setup" |
  openssl dgst -sha256 -verify "$work/key.pem" -signature "$work/signature.der" > /dev/null; then
  echo "error: the signature of $setup is not genuine for version $version" >&2
  exit 1
fi
echo "The signature of $(basename "$setup") is genuine for version $version."
