# rabf — ABF console client на Rust

`rabf` — репозиторий, реконструированный из сессии OpenCode
«Миграция abf console на Rust» и **сверенный с эталонным исходным кодом**
Python-клиента из `/config/home/projects/ABF/abf-console-client-src`
(`abf.py`, `abf/model.py`, `abf/api/jsn.py`, `abf/console/{config,misc}.py`).

[English README](README.md) · [Анализ сессии](ANALYSIS.md) · [Changelog](CHANGELOG.md) · [GPLv3](LICENSE)

## Статус реализации

| Команда | Статус |
|---|---|
| `fetch` (`.abf.yml` → FileStore, SHA1, `--only`, хеши напрямую) | ✅ |
| `put` (upload + `.abf.yml` + commit/push, `-f/-b/-s/-n/-a`) | ✅ |
| `get` (git clone, `-b`, `git_uri`) | ✅ |
| `store` (загрузка файла, печать SHA1) | ✅ |
| `status` (ID/последние сборки, `-s`) | ✅ |
| `build` (создание задач, `-p/-b/-t/-c/-s/-a/-r/-l`) | ✅ базовая реализация |
| `publish`, `search`, `info`, `show`, `alias`, `locate`, `remote` | ✅ |
| `update`, `destroy`, `add`, `remove`, `create-empty`, `fork`/`proj-alias` | ✅ |
| `clean`, `chain-build`, `pullrequest`, `copy`, `rpmbuild`, `mock` (alias `mock-urpm`), `create` (SRPM) | ✅ |
| `proj_alias`, `test` (проверки модели данных) | ✅ |
| `copy --pack` | ✅ архив `name-version.tar.gz` и очистка каталога |
| Конфиг: INI `~/.abfcfg` → TOML `~/.config/abf/config.toml` | ✅ |
| Секреты: `plain`, `env`, `keyring`, `keepassxc`, `vault` | ✅ |
| Все 29 команд эталонного клиента (включая `help`) | ✅ |
| Дополнительно по API-документации: `build-action`, `build-list` | ✅ |
| ETag-кэш `/tmp/abf_cache` (If-None-Match / 304) | ✅ |
| Интерактивный first-start при отсутствии конфига | ✅ |
| `kpx` (источник секретов) | ⚠️ работает через `keepassxc-cli`, полный Browser API не реализован |
| Сборка/тесты | ✅ `cargo build --release`, `cargo test --release` (58 тестов), `cargo clippy --all-targets --locked -- -D warnings` |

## Сборка

```sh
cargo build --release
cargo test
# бинарник: target/release/rabf
```

Docker: `chmod +x build.sh && ./build.sh`. RPM: `rpmbuild -ba rabf.spec`.
CI: `.github/workflows/ci.yml` — fmt/build/test/clippy, GCC-сборки для
`x86_64`/`i686`/`aarch64`, статические musl-сборки для `x86_64`/`i686`/
`aarch64`/`armv7` (экспериментально `riscv64`/`loongarch64` — только на push/PR, не в релизе), нативная
musl-сборка в **Alpine 3.24** и публикация всех артефактов в GitHub Release
по тегам `v*`.

## Сборка без OpenSSL

Сборка полностью на **rustls**: `reqwest` без default-features + `rustls-tls`.
Зависимость `git2`/`libgit2-sys` (тянет `openssl-sys` и `libz-sys`) удалена —
git-операции идут через системный `git`, как в эталоне. Keyring использует
чистый Rust-бэкенд `crypto-rust`. Проверено сборкой: `openssl-sys` больше не
компилируется.

### Нативные static musl сборки для riscv64 / loongarch64

В Rust 1.100 есть нативные host-toolchain'ы для `riscv64gc-unknown-linux-musl`
и `loongarch64-unknown-linux-musl`. `ring`/rustls эти архитектуры не
поддерживают, поэтому используется feature `native-tls-vendored`: OpenSSL
собирается из vendored-исходников и линкуется статически.

```sh
rustup toolchain install 1.100.0 --profile minimal
rustup default 1.100.0
rustup target add riscv64gc-unknown-linux-musl   # или loongarch64-...
CC_riscv64gc_unknown_linux_musl=musl-gcc \
  cargo build --release --locked \
  --no-default-features --features native-tls-vendored \
  --target riscv64gc-unknown-linux-musl
```

В CI эти job'ы включаются переменной репозитория `ENABLE_NATIVE_EXOTIC=true`
и запускаются на self-hosted runner'ах `riscv64` / `loongarch64` с musl-toolchain.

## Конфигурация

Эталонный клиент использует `~/.abfcfg` формата INI (см. [abfcfg.example](abfcfg.example),
`config_version = 4`). При первом запуске `rabf` конвертирует его в
`~/.config/abf/config.toml` (старый файл остаётся). Приоритет всегда у TOML.
См. [config.example.toml](config.example.toml).

Ключи, унаследованные от эталона: `abf_url`, `file_store_url`, `git_uri`,
`default_group`, `default_branch`, `default_build_platform`,
`default_publish_status`, `changelog`.
Автозагрузка `put` управляется секцией `[rules]`: `"put.autoload" = true`
(в INI — `put.autoload = on`; допустимы `on/off/true/false/yes/no/1/0`).

## Использование

```sh
cd /path/to/package

# Скачать исходники из .abf.yml (SHA1 сверяется с локальным файлом)
rabf fetch
rabf fetch --only hello-1.0.tar.gz
rabf fetch a9993e364706816aba3e25717850c26c9cd0d89d   # напрямую по хешу

# Загрузить бинарники в FileStore и обновить .abf.yml
rabf put
# ... и закоммитить/запушить
rabf put -m "update sources"
# все файлы, без удаления локальных копий, минимальный размер 100 КиБ
rabf put -a -n -s 100k -m "upload all"

rabf store ./hello-1.0.tar.gz          # выведет SHA1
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
rabf locate update
rabf remote import
rabf clean --auto-remove
rabf chain-build djam/hello djam/world -u 60
rabf pullrequest master cooker "title" "body" -p djam/hello
rabf fork djam/hello djam/hello-copy
rabf proj-alias djam/hello djam/hello-alias
rabf test
rabf create ./hello-1.0-1.src.rpm djam
```

`put` по умолчанию обрабатывает только `Source*` из spec (патчи не загружаются,
как в эталоне), пропускает текстовые и мелкие файлы, удаляет устаревшие записи
того же пакета из `.abf.yml` и секцию `removed_sources`.

## Структура

```text
src/
  cli.rs, config.rs, error.rs, lib.rs, main.rs
  api/{client,filestore}.rs   — Basic Auth, JSON API, multipart, SHA1-дедуп
  commands/                — 22 команды эталона (fetch, put, build, publish,
                             search, info, show, alias, locate, remote, update,
                             projects, clean, chain_build, pullrequest, copy,
                             rpmbuild, mock, create и др.)
  credentials/                — plain/env/keyring/keepassxc/vault
  git/{mod,repo}.rs           — поиск репозитория и git CLI (без libgit2/OpenSSL)
  spec/mod.rs, utils/{hash,files}.rs
tests/                        — интеграционные тесты
```

## Отличия от эталона (осознанные)

- Скачивание файлов из FileStore идёт **без Authorization** — как в эталоне;
  загрузка multipart использует поле `file_store[file]`.
- Vault читается синхронным `reqwest` вместо async `vaultrs`.
- `filename` в multipart — базовое имя файла, а не полный путь (эталон передаёт полный путь).
- `human2bytes` исправлен: суффикс берётся из найденного набора (в Python-коде есть баг).
- KeePassXC поддерживается через `keepassxc-cli`, Browser API (`kpx`) не реализован.

## Лицензия

GNU General Public License v3.0 — [LICENSE](LICENSE).
