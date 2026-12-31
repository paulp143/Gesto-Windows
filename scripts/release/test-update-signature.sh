#!/bin/bash
# Tests the signing of the setup file with keys that are made for this run and thrown away.
# Usage: test-update-signature.sh
set -euo pipefail

folder=$(cd "$(dirname "$0")" && pwd)
# shellcheck source=scripts/release/update-signature.sh
. "$folder/update-signature.sh"
sign=$folder/sign-setup.sh
verify=$folder/verify-setup-signature.sh

umask 077
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT

fail() {
  echo "error: $1" >&2
  exit 1
}

# refuses "what" command...: the command has to fail.
refuses() {
  local what=$1
  shift
  if "$@" > /dev/null 2>&1; then
    fail "accepted: $what"
  fi
}

# as_raw / as_der convert hexadecimal digits, so that the cases below can be read.
as_raw() { printf '%s' "$1" | bytes_from_hex | raw_from_der | hex_from_bytes; }
as_der() { printf '%s' "$1" | bytes_from_hex | der_from_raw | hex_from_bytes; }

zeros=$(printf '%062d' 0)
high=$(printf 'f%.0s' {1..64})
# Short numbers get leading zeros. A set high bit needs a zero byte in DER, and only there.
converts() {
  [ "$(as_raw "$1")" = "$2" ] || fail "DER $1 is converted wrongly"
  [ "$(as_der "$2")" = "$1" ] || fail "raw $2 is converted wrongly"
}
converts 3006020101020105 "${zeros}01${zeros}05"
converts 300702010102020080 "${zeros}01${zeros}80"
converts "3046022100${high}022100${high}" "$high$high"
refuses 'a number that is too long' as_raw "3026022101${high}020101"
refuses 'something that is no signature' as_raw 3003020101

export UPDATE_SIGNING_KEY_PASSPHRASE='test only: not a secret'
create_key "$work/key.pem"
create_key "$work/other.pem"
public_key_of "$work/key.pem" > "$work/key.hex"
public_key_of "$work/other.pem" > "$work/other.hex"
UPDATE_SIGNING_KEY=$(cat "$work/key.pem")
export UPDATE_SIGNING_KEY

setup=$work/Gesto-Setup-0.2.0.exe
echo 'not a real setup file' > "$setup"
"$sign" 0.2.0 "$setup" "$work/key.hex"
[ "$(wc -c < "$setup.sig" | tr -d ' ')" = 64 ] || fail 'the signature does not have 64 bytes'
"$verify" 0.2.0 "$setup" "$work/key.hex"

refuses 'another version' "$verify" 0.3.0 "$setup" "$work/key.hex"
refuses 'another key' "$verify" 0.2.0 "$setup" "$work/other.hex"
refuses 'a version that is not X.Y.Z' "$verify" 0.2 "$setup" "$work/key.hex"

cp "$setup" "$work/changed.exe"
echo x >> "$work/changed.exe"
cp "$setup.sig" "$work/changed.exe.sig"
refuses 'a changed file' "$verify" 0.2.0 "$work/changed.exe" "$work/key.hex"

cp "$setup" "$work/short.exe"
head -c 63 "$setup.sig" > "$work/short.exe.sig"
refuses 'a short signature' "$verify" 0.2.0 "$work/short.exe" "$work/key.hex"

cp "$setup" "$work/unsigned.exe"
refuses 'a missing signature' "$verify" 0.2.0 "$work/unsigned.exe" "$work/key.hex"

# Nothing is signed with a key that the installed programs do not know.
refuses 'signing with an unknown key' "$sign" 0.2.0 "$work/unsigned.exe" "$work/other.hex"
refuses 'a wrong passphrase' env UPDATE_SIGNING_KEY_PASSPHRASE=wrong \
  "$sign" 0.2.0 "$work/unsigned.exe" "$work/key.hex"
refuses 'a missing key' env -u UPDATE_SIGNING_KEY \
  "$sign" 0.2.0 "$work/unsigned.exe" "$work/key.hex"
[ ! -e "$work/unsigned.exe.sig" ] || fail 'a refused signature was left behind'

echo 'signing works'
