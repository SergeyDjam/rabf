# rabf — ABF console client in Rust

`rabf` was reconstructed from the OpenCode session «Миграция abf console на Rust»
and then **verified against the reference Python client** in
`/config/home/projects/ABF/abf-console-client-src` (`abf.py`, `abf/model.py`,
`abf/api/jsn.py`, `abf/console/{config,misc}.py`).

[Русская версия](README_ru.md) · [Session analysis](ANALYSIS.md) · [Changelog](CHANGELOG.md) · [GPLv3](LICENSE)

## Status

| Command | Status |
|---|---|
| `fetch` (`.abf.yml` → FileStore, SHA1, `--only`, direct hashes) | ✅ |
| `put` (upload + `.abf.yml` + commit/push, `-f/-b/-s/-n/-a`) | ✅ |
| `get` (git clone, `-b`, `git_uri`) | ✅ |
| `store` (upload file, print SHA1) | ✅ |
| `status` (IDs / last builds, `-s`) | ✅ |
| `build` (create build tasks, `-p/-b/-t/-c/-s/-a/-r/-l`) | ✅ basic |
| `publish`, `search`, `info`, `show`, `alias`, `locate`, `remote` | ✅ |
| `update`, `destroy`, `add`, `remove`, `create-empty`, `fork`/`proj-alias` | ✅ |
| `clean`, `chain-build`, `pullrequest`, `copy`, `rpmbuild`, `mock` (alias `mock-urpm`), `create` (SRPM) | ✅ |
| `proj-alias`, `test` (data model self-test) | ✅ |
| `copy --pack` | ✅ tarball + directory cleanup |
| Config: INI `~/.abfcfg` → TOML `~/.config/abf/config.toml` | ✅ |
| Secrets: `plain`, `env`, `keyring`, `keepassxc`, `vault` | ✅ |
| All 29 reference commands (including `help`) | ✅ |
| Extra API-doc commands: `build-action`, `build-list` | ✅ |
| ETag cache `/tmp/abf_cache` (If-None-Match / 304) | ✅ |
| Interactive first-start | ✅ |
| `kpx` secret source | ⚠️ uses `keepassxc-cli`; full Browser API not implemented |
| Build/tests | ✅ `cargo build --release`, `cargo test --release` (58 tests), `cargo clippy --all-targets --locked -- -D warnings` |

## Build

```sh
cargo build --release
cargo test
```

Docker: `chmod +x build.sh && ./build.sh`. RPM: `rpmbuild -ba rabf.spec`.
CI: `.github/workflows/ci.yml` — fmt/build/test/clippy, GCC builds for
`x86_64`/`i686`/`aarch64`, static musl builds for `x86_64`/`i686`/`aarch64`/
`armv7` (experimental `riscv64`/`loongarch64` only on push/PR, not in releases), a native musl build in
**Alpine 3.24**, and GitHub Release publishing of all artifacts on `v*` tags.

### Native static musl builds for riscv64 / loongarch64

Rust 1.100 provides native host toolchains for `riscv64gc-unknown-linux-musl`
and `loongarch64-unknown-linux-musl`. `ring`/rustls do not support these
architectures, so they are built with `native-tls-vendored`: OpenSSL is compiled
from vendored sources and linked statically.

```sh
rustup toolchain install 1.100.0 --profile minimal
rustup default 1.100.0
rustup target add riscv64gc-unknown-linux-musl   # or loongarch64-...
CC_riscv64gc_unknown_linux_musl=musl-gcc \
  cargo build --release --locked \
  --no-default-features --features native-tls-vendored \
  --target riscv64gc-unknown-linux-musl
```

In CI these jobs are enabled by repository variable `ENABLE_NATIVE_EXOTIC=true`
and run on self-hosted `riscv64` / `loongarch64` runners with musl toolchain.

## Configuration

The reference stores settings in INI `~/.abfcfg` (schema version 4, see
[abfcfg.example](abfcfg.example)). On first start `rabf` migrates it to
`~/.config/abf/config.toml` and keeps the old file. TOML always wins.
Keys: `abf_url`, `file_store_url`, `git_uri`, `default_group`,
`default_branch`, `default_build_platform`, `default_publish_status`, `changelog`.
`put` autoload is controlled by `[rules] "put.autoload" = true` (INI:
`put.autoload = on`).

## Usage

```sh
cd /path/to/package
rabf fetch
rabf fetch --only hello-1.0.tar.gz
rabf fetch a9993e364706816aba3e25717850c26c9cd0d89d
rabf put -m "update sources"
rabf put -a -n -s 100k -m "upload all"
rabf store ./hello-1.0.tar.gz
rabf get djam/hello [-b master]
rabf status -s 123 124
rabf build -p djam/hello -c <sha1> -s cooker/main -a x86_64
rabf search projects hello
rabf info platforms
rabf show buildlists -p djam/hello
rabf publish 123 124
rabf build-list -f status=6000 -f ownership=owned
rabf build-action cancel 123
rabf mock -c cooker-x86_64
rabf alias add st status
rabf clean --auto-remove
rabf chain-build djam/hello djam/world
rabf pullrequest master cooker "title" "body" -p djam/hello
rabf fork djam/hello djam/hello-copy
rabf proj-alias djam/hello djam/hello-alias
rabf test
rabf create ./hello-1.0-1.src.rpm djam
```

`put` processes only `Source*` entries from the spec by default (patches are
not uploaded, as in the reference), skips text/small files, removes stale
entries of the same package from `.abf.yml` and drops `removed_sources`.

## Build note

The build is pure **rustls**: `reqwest` with `default-features = false` +
`rustls-tls`. The `git2` dependency (which pulls `libgit2-sys` →
`openssl-sys`/`libz-sys`) has been removed — git operations now use the system
`git` CLI, exactly like the reference client. `keyring` uses its pure-Rust
`crypto-rust` backend. Verified: `openssl-sys` is no longer compiled.

## Deliberate differences

- FileStore downloads are unauthenticated (same as the reference); multipart
  upload uses `file_store[file]`.
- Vault is read with blocking `reqwest` instead of async `vaultrs`.
- Multipart `filename` is the basename, not the full path.
- `human2bytes` fixes a bug in the Python implementation.

## License

GNU General Public License v3.0 — [LICENSE](LICENSE).
