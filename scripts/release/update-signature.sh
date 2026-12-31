#!/bin/bash
# The signature of the setup file, for the scripts next to this one. To be sourced.
#
# ECDSA P-256 with SHA-256 over signed_text. The signature file holds r and s with 32 bytes each,
# the public key file the hexadecimal digits of 04, X and Y. gesto-update.exe checks the same.

# is_version TEXT: whether it is X.Y.Z without leading zeros.
is_version() {
  [[ "$1" =~ ^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$ ]]
}

# signed_text VERSION FILE: what is signed. The version is part of it, so that an old setup file
# cannot pass for a newer one.
signed_text() {
  local hash
  if command -v sha256sum > /dev/null; then
    hash=$(sha256sum < "$2")
  else
    hash=$(shasum -a 256 < "$2")
  fi
  printf 'Gesto-Setup\n%s\n%s\n' "$1" "${hash%% *}"
}

hex_from_bytes() { od -An -v -tx1 | tr -d ' \n'; }
bytes_from_hex() { perl -0777 -ne 'print pack "H*", $_'; }

# OpenSSL writes a signature as DER: 30 length, 02 length r, 02 length s, both numbers without
# leading zeros. With P-256 every length fits into one byte.
raw_from_der() {
  perl -0777 -ne '
    my @numbers = unpack "x3 C/a x C/a", $_;
    die "not a signature\n" if @numbers != 2;
    for my $number (@numbers) {
      $number =~ s/^\0+//;
      die "number too long\n" if length($number) > 32;
      print "\0" x (32 - length($number)), $number;
    }'
}

der_from_raw() {
  perl -0777 -ne '
    die "not 64 bytes\n" if length($_) != 64;
    my $body = "";
    for my $number (unpack "a32 a32", $_) {
      $number =~ s/^\0+(?=.)//s;
      $number = "\0$number" if ord($number) > 127;
      $body .= "\x02" . pack("C/a*", $number);
    }
    print "\x30" . pack("C/a*", $body);'
}

# read_public_key FILE: its digits, checked.
read_public_key() {
  local key
  key=$(tr -d '[:space:]' < "$1") || return 1
  if [[ ! "$key" =~ ^04[0-9a-f]{128}$ ]]; then
    echo "error: $1 does not hold a public key" >&2
    return 1
  fi
  printf '%s' "$key"
}

# public_key_pem DIGITS: the key in the form that OpenSSL reads. The digits in front say "P-256".
public_key_pem() {
  printf '3059301306072a8648ce3d020106082a8648ce3d030107034200%s' "$1" |
    bytes_from_hex | openssl pkey -pubin -inform DER -pubout
}

# The two functions below read the passphrase from UPDATE_SIGNING_KEY_PASSPHRASE, so that it never
# is an argument that other programs can see.

# create_key FILE: a new private key, encrypted.
create_key() {
  openssl genpkey -algorithm EC -pkeyopt ec_paramgen_curve:P-256 \
    -pkeyopt ec_param_enc:named_curve -aes-256-cbc \
    -pass env:UPDATE_SIGNING_KEY_PASSPHRASE -out "$1" 2> /dev/null
}

# public_key_of FILE: the digits of the public key that belongs to a private one.
public_key_of() {
  openssl pkey -in "$1" -passin env:UPDATE_SIGNING_KEY_PASSPHRASE -pubout -outform DER |
    tail -c 65 | hex_from_bytes
}
