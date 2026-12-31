#!/bin/bash
# Signs a setup file and writes the signature next to it, as <setup file>.sig.
# Usage: sign-setup.sh X.Y.Z <setup file> <public key file>
# Environment: UPDATE_SIGNING_KEY, the encrypted private key as PEM, and
# UPDATE_SIGNING_KEY_PASSPHRASE. A key that does not belong to the public key file signs nothing.
set -euo pipefail

folder=$(cd "$(dirname "$0")" && pwd)
# shellcheck source=scripts/release/update-signature.sh
. "$folder/update-signature.sh"

[ $# -eq 3 ] || { echo "usage: sign-setup.sh X.Y.Z SETUP PUBLIC_KEY" >&2; exit 2; }
version=$1
setup=$2
is_version "$version" || { echo "error: $version is not X.Y.Z" >&2; exit 2; }
[ -f "$setup" ] || { echo "error: $setup not found" >&2; exit 2; }
if [ -z "${UPDATE_SIGNING_KEY:-}" ] || [ -z "${UPDATE_SIGNING_KEY_PASSPHRASE:-}" ]; then
  echo "error: UPDATE_SIGNING_KEY and UPDATE_SIGNING_KEY_PASSPHRASE must be set" >&2
  exit 2
fi
case $UPDATE_SIGNING_KEY in
  '-----BEGIN ENCRYPTED PRIVATE KEY-----'*) ;;
  *) echo "error: UPDATE_SIGNING_KEY is not an encrypted private key" >&2; exit 2 ;;
esac
expected=$(read_public_key "$3")

umask 077
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
printf '%s\n' "$UPDATE_SIGNING_KEY" > "$work/key.pem"

if ! actual=$(public_key_of "$work/key.pem" 2> /dev/null); then
  echo "error: the private key cannot be read (wrong passphrase?)" >&2
  exit 1
fi
if [ "$actual" != "$expected" ]; then
  echo "error: the private key does not belong to $3" >&2
  exit 1
fi

signed_text "$version" "$setup" |
  openssl dgst -sha256 -sign "$work/key.pem" \
    -passin env:UPDATE_SIGNING_KEY_PASSPHRASE > "$work/signature.der"
raw_from_der < "$work/signature.der" > "$work/signature"
cat "$work/signature" > "$setup.sig"

if ! "$folder/verify-setup-signature.sh" "$version" "$setup" "$3"; then
  rm -f -- "$setup.sig"
  exit 1
fi
