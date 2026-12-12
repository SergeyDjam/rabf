# rabf — ABF console client in Rust

**Version 0.7.1**

`rabf` was reconstructed from the OpenCode session «Миграция abf console на Rust»
and verified against the reference Python clients in
`abf-console-client-src` and `abf-console-client-3.0.3.16` (`abf.py`,
`abf/model.py`, `abf/api/jsn.py`, `abf/console/{config,misc,download}.py`).
API behaviour was additionally checked against the 2015 ABF documentation in
`abf-doc-master/content` (`abf/api/v1/*.md`, `file_store/api/v1/files.md`).

[Русская версия](README_ru.md) · [Session analysis](ANALYSIS.md) · [Changelog](CHANGELOG.md) · [GPLv3](LICENSE)

## Status

| Command | Status |
|---|---|
| `help` | ✅ done |
| `get` | ✅ done |
| `put` | ✅ done (autoload via `[rules] put.autoload`) |
| `store` | ✅ done |
| `update` | ✅ done |
| `fetch` | ✅ done (SHA1, `--only`, direct hashes, resumable) |
| `remote` | ✅ done |
| `show` | ✅ done |
| `locate` | ✅ done |
| `build` | ✅ done (basic auto-resolution) |
| `chain-build` | ✅ done |
| `mock` / `mock-urpm` | ✅ done |
| `rpmbuild` | ✅ done (`-b b/s/a/p`, optional changelog) |
| `publish` | ✅ done (PUT, statuses 0/6000/8000/11000/12000/14000) |
| `build-action` | ✅ done (cancel, publish_testing, rerun_tests, reject_publish, create_container) |
| `build-list` | ✅ done (server-side filters) |
| `copy` | ✅ done (`--pack`) |
| `pullrequest` | ✅ done |
| `fork` | ✅ done |
| `proj-alias` | ✅ done |
| `create-empty` | ✅ done |
| `create` (SRPM) | ✅ done |
| `destroy` | ✅ done |
| `add` | ✅ done |
| `remove` | ✅ done |
| `status` | ✅ done |
| `clean` | ✅ done |
| `search` | ✅ done |
| `info` | ✅ done |
| `alias` | ✅ done |
| `test` | ✅ done |

| Feature | Status |
|---|---|
| Config: INI `~/.abfcfg` → TOML `~/.config/abf/config.toml` | ✅ done |
| `[rules] put.autoload` (on/off/true/false) | ✅ done |
| Secrets: `plain`, `env`, `keyring`, `keepassxc`, `vault` | ✅ done |
| `kpx` secret source | ⚠️ partial (`keepassxc-cli` fallback, no Browser API) |
| ETag cache `/tmp/abf_cache` | ✅ done |
| Resumable FileStore downloads (HTTP Range) | ✅ done |
| Interactive first-start | ✅ done |
| CI: GNU/musl/Alpine 3.24/native exotic | ✅ done |
| Tests / clippy | ✅ 58 tests, `-D warnings` clean |
| Version | **0.7.1** |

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
With `[rules] put.autoload = true` it also downloads missing URL sources and
restores files from FileStore by hashes in `.abf.yml` (see Configuration).

## Build note

The default build is pure **rustls** (`default = ["rustls"]`): `reqwest` with
`default-features = false` + `rustls-tls`. The `git2` dependency (which pulls
`libgit2-sys` → `openssl-sys`/`libz-sys`) has been removed — git operations use
the system `git` CLI, exactly like the reference client. `keyring` uses its
pure-Rust `crypto-rust` backend. For exotic architectures there are optional
`native-tls` and `native-tls-vendored` features (static musl + vendored OpenSSL).

## Deliberate differences

- FileStore downloads are unauthenticated (same as the reference); multipart
  upload uses `file_store[file]`.
- Vault is read with blocking `reqwest` instead of async `vaultrs`.
- Multipart `filename` is the basename, not the full path.
- `human2bytes` fixes a bug in the Python implementation.

## License

GNU General Public License v3.0 — [LICENSE](LICENSE).
