# Building Gesto

You need [rustup](https://rustup.rs). The toolchain is pinned in `rust-toolchain.toml` and installed automatically on the first build.

The tests of `gesto-core` compare it with the original files of Gesto v1.6.0. Before running them, clone that release once and point `GESTO_REFERENCE_DIR` to it with an absolute path. Without the variable the tests fail.

```sh
git clone --depth 1 --branch v1.6.0 https://github.com/paulp143/Gesto target/gesto-reference
```

PowerShell:

```powershell
$env:GESTO_REFERENCE_DIR = (Resolve-Path target/gesto-reference).Path
```

POSIX shell:

```sh
export GESTO_REFERENCE_DIR="$PWD/target/gesto-reference"
```

Then:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo build --workspace --locked
cargo test --workspace --locked
```
