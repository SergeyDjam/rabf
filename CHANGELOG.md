# Changelog

Все значимые изменения в этом проекте фиксируются здесь. Формат основан на
[Keep a Changelog](https://keepachangelog.com/ru/1.0.0/), версии следуют
[Semantic Versioning](https://semver.org/lang/ru/).

## [0.7.3] — 2026-12-14

### Fixed

- Устранена причина ошибок `network error: error sending request for url
  (https://file-store.rosa.ru/api/v1/upload)` на больших файлах: у
  `reqwest::blocking::Client` по умолчанию таймаут **30 секунд на весь запрос**.
  Архив 64.8 МБ при ~590 КБ/с грузится почти 2 минуты, поэтому запрос
  обрывался. Теперь загрузка в FileStore идёт отдельным клиентом без общего
  таймаута (connect timeout 30s остаётся), как в эталонном Python-клиенте.
- Скачивание по URL/из FileStore также без общего 30-секундного таймаута —
  большие архивы больше не уходят в fallback `wget`.
- `put`: `download_url` больше не таймаутится через 30s и не переключается на
  wget только из-за размера файла.

[0.7.3]: https://github.com/SergeyDjam/rabf/releases/tag/v0.7.3

## [0.7.2] — 2026-12-14

### Fixed

- FileStore-загрузка и скачивание повторяются до 3 раз с задержкой 1s/2s
  при transient-ошибках (обрыв соединения, HTTP 5xx). Устраняет случайные
  `network error: error sending request for url (.../api/v1/upload)`.
- При повторной загрузке файл перечитывается, лишняя копия большого архива
  в памяти не держится.
- Тест на retry-логику; всего 59 тестов.

[0.7.2]: https://github.com/SergeyDjam/rabf/releases/tag/v0.7.2

## [0.7.1] — 2026-12-11

### Fixed / Changed

- README (EN/RU): таблица статусов развёрнута в полный список команд с явными
  статусами (`✅ готово` / `✅ done`), без группировки и пустых ячеек.
- README актуализирован под 0.7.x: источники `abf-console-client-src`,
  `abf-console-client-3.0.3.16`, документация `abf-doc-master/content`,
  `[rules] put.autoload`, `build-action`/`build-list`, CI и нативные сборки.
- CHANGELOG: удалены ссылки на `OpenMandrivaSoftware`; релизные ссылки ведут
  на `https://github.com/SergeyDjam/rabf/releases/tag/...`.
- Корневой README: пути исправлены на `/config/legacy/home/projects/ABF`,
  описание `rabf` обновлено, `abf-mcp` — 47 инструментов, версия 0.5.0.

[0.7.1]: https://github.com/SergeyDjam/rabf/releases/tag/v0.7.1

## [0.7.0] — 2026-12-08

### Added

- Изучена документация ABF 2015 (`abf-doc-master/content`), уточнены
  эндпоинты build_lists/projects/repositories/file_store.
- `build-action`: `cancel`, `publish_testing`, `rerun_tests`,
  `reject_publish`, `create_container` (PUT `/api/v1/build_lists/<id>/<action>.json`).
- `build-list`: список заданий сборки с серверными фильтрами
  (`-f status=6000`, `-f arch_id=2`, `-f ownership=owned`), `--page`,
  `--per-page` (1..100), опционально `-p project`.
- `publish` допускает статус `14000` (publishing error into testing) по
  документации.
- Тесты на новые команды; всего 58 тестов.

[0.7.0]: https://github.com/SergeyDjam/rabf/releases/tag/v0.7.0

## [0.6.3] — 2026-12-06

### Added / Changed

- `put`: возвращено полное поведение autoload — отсутствующие `SourceN`
  скачиваются (URL) или восстанавливаются из FileStore по хешу из `.abf.yml`,
  затем загружаются в FileStore.
- Поведение управляется секцией конфига `[rules]`:
  ```ini
  [rules]
  put.autoload = on   # on/off/true/false/yes/no/1/0
  ```
  В TOML: `[rules]` + `"put.autoload" = true` (или `put_autoload = true`).
  `on`: URL/FileStore-ресурсы скачиваются автоматически; `off`: URL-источники
  не скачиваются. Если у Source нет URL и нет записи в `.abf.yml`, скачивать
  нечего — выводится предупреждение и файл пропускается (не фатальная ошибка).
- `spec`: тег `URL:` теперь доступен как макрос `%{url}`, поэтому
  `Source0: %{url}/archive/...` раскрывается в полноценный URL и скачивается
  при `put.autoload=on`.
- Добавлены тесты: autoload on/off, URL-загрузка с последующим upload,
  парсинг `[rules]` из INI и TOML, раскрытие `%{url}` из тега `URL:`.

### Verified

- `cargo fmt`, `cargo build --release`, `cargo test --release` (58 тестов),
  `cargo clippy --all-targets --locked -- -D warnings` — успешно.

[0.6.3]: https://github.com/SergeyDjam/rabf/releases/tag/v0.6.3

## [0.6.2] — 2026-12-05

### Added / Changed

- FileStore-загрузки поддерживают **докачку по HTTP Range**: при наличии
  частичного файла отправляется `Range: bytes=N-`, ответ `206` дописывается,
  а `200` (сервер игнорирует Range) корректно перезаписывает файл.
  Добавлены тесты на оба сценария.
- `fetch` по хешу берёт имя файла из `Content-Disposition` и использует
  докачку, как `wget -c --content-disposition` в эталоне.
- `fetch` при несовпадении SHA1 удаляет локальный файл перед загрузкой, чтобы
  Range-докачка не могла оставить битое содержимое (например, при ответе 416).
- `AbfConfig` можно собрать из внешних значений через `from_parts()` (для
  встраивания/MCP-сервера).
- Кеш секретов в `AbfConfig` теперь `Arc<Mutex<_>>` вместо `RefCell` —
  конфиг можно безопасно использовать из нескольких потоков.

### Verified

- `cargo fmt`, `cargo build --release`, `cargo test --release` (49 тестов),
  `cargo clippy --all-targets --locked -- -D warnings` — успешно.

[0.6.2]: https://github.com/SergeyDjam/rabf/releases/tag/v0.6.2

## [0.6.1] — 2026-12-05

### Changed

- CI: статические musl-сборки для `x86_64`, `i686`, `aarch64`, `armv7`
  (экспериментально `riscv64`, `loongarch64` — ring/rustls их пока не
  поддерживает).
- CI: нативная musl-сборка в **Alpine 3.24**.
- CI: публикация всех артефактов и `SHA256SUMS` в GitHub Release по тегам `v*`
  (`softprops/action-gh-release`).
- CI: экспериментальные `riscv64`/`loongarch64` собираются только на
  push/PR и полностью исключаются при релизе по тегу.
- Добавлены Cargo-features `rustls` (по умолчанию) и `native-tls` для
  экзотических архитектур, где `ring` не работает.
- Добавлены опциональные CI-job'ы нативных **static musl** сборок
  `riscv64`/`loongarch64` (self-hosted runners, `ENABLE_NATIVE_EXOTIC=true`,
  rustup 1.100.0, `--no-default-features --features native-tls-vendored`,
  vendored OpenSSL, `-C target-feature=+crt-static`).

## [0.6.0] — 2026-12-05

### Changed (сверка с обновлённым эталоном abf-console-client 3.0.3.16)

- `publish`: теперь `PUT /api/v1/build_lists/<id>/publish.json` с телом
  `{"nothing": 1}`; разрешены статусы `0, 6000, 8000, 11000, 12000`; ответ
  читается из `build_list.message`.
- `mock-urpm` переименован в `mock` (конфиги `/etc/abf/mock/configs`,
  бинарник `mock`); старый `mock-urpm` оставлен alias'ом.
- `build`/`chain-build`: `--cached-chroot` заменён на `--no-cached-chroot`
  (кэш включён по умолчанию).
- `rpmbuild`: поддержка `-b p`, дописывание `%changelog` из `git log` при
  `[user] changelog = enabled`.
- `create`: добавлен `--visibility`.
- `store`: вывод `path: hash`.
- `get`/`remote`: поддержка `git@`-URI; для служебных групп в
  `default_group` группа не подставляется.
- Обновлены эвристики архитектур для rosa2019/2021/2023, cooker/rolling,
  платформы 4.2.
- `put`: новые расширения архивов (`run`, `crate`, `tar.zst`, `tar.lzma`);
  JSON-файлы считаются текстовыми.
- Конфиг: новый ключ `changelog` (`disabled` по умолчанию).

### Verified

- `cargo build --release`, `cargo test --release`, `cargo clippy --all-targets --locked -- -D warnings` — успешно.

[0.6.1]: https://github.com/SergeyDjam/rabf/releases/tag/v0.6.1
[0.6.0]: https://github.com/SergeyDjam/rabf/releases/tag/v0.6.0

## Unreleased

### Added

- `AbfConfig::from_parts` — сборка конфига без скрытых дефолтов (используется
  MCP-сервером, где все адреса задаются во внешнем TOML).

### Changed

- Кэш секретов `ResolvedCredentials` переведён с `RefCell` на `Arc<Mutex>`:
  `AbfConfig` теперь `Sync`, что позволяет делить `ApiClient` между потоками
  (`tokio::spawn_blocking` в `abf-mcp`).
- `fetch`: FileStore-файлы скачиваются с докачкой (`Range: bytes=N-` и запись в
  append-режиме); при игнорировании диапазона сервером файл корректно
  перезаписывается. В эталоне 3.0.3.16 докачка де-факто перезаписывала файл.
- Алиас ветки `rosa2014.1 → current` заменён на `rosa2023.1 → rosa13`, как в
  эталоне 3.0.3.16.

### Tests

- Добавлены тесты докачки FileStore: `206 Partial Content` с `Range` и
  `200 OK` при игнорировании диапазона (всего 37 тестов lib).

### Changed

- GitHub Actions: `actions/checkout` теперь использует `github.ref_name` вместо
  SHA по умолчанию (устраняет `couldn't find remote ref <sha>` после force-push).
- Добавлен `.github/workflows/ci.yml` (fmt + build + test + clippy на push/PR).
- `release.yml` удалён; всё перенесено в `ci.yml`: GCC-сборки для
  `x86_64`/`i686`/`aarch64`, статическая `x86_64-unknown-linux-musl`
  и нативная musl-сборка в Alpine (`rust:alpine`, т.к. cargo 1.83 не умеет
  edition2024). `i586` заменён на `i686`: ring требует SSE2.

## [0.5.6] — 2026-12-05

### Fixed

- Раскрываются условные определения макросов вида
  `%{!?url:%global url https://...}` — теперь `%{url}` в `Source0` работает.
- `put`: скачивание `SourceN: https://...` сначала через reqwest с нормальным
  User-Agent, затем fallback на `wget -c` / `curl -L` (некоторые сайты отдают
  тело, которое reqwest не декодирует).
- Добавлен тест на условный `%{url}`; всего 45 тестов.

[0.5.6]: https://github.com/SergeyDjam/rabf/releases/tag/v0.5.6

## [0.5.5] — 2026-12-01

### Fixed

- Раскрываются встроенные макросы rpm (`%{_arch}`, `%{_target_cpu}`,
  `%{_build_arch}`, `%{_host_cpu}`, `%{_sourcedir}`, `%{_topdir}`) через
  `rpm --eval`. `kernel-%{_arch}.config` → `kernel-x86_64.config`.
- Добавлен тест раскрытия `%{_arch}`; всего 44 теста.

[0.5.5]: https://github.com/SergeyDjam/rabf/releases/tag/v0.5.5

## [0.5.4] — 2026-12-01

### Fixed

- Парсер spec раскрывает **все макросы** `%define`/`%global`, а не только
  `%{name}`/`%{version}`: `%{kernelversion}`, `%{tar_ver}`, `%{arch_suffix}`
  и т.п. Раскрытие рекурсивное, с защитой от циклов.
- `Version: %{kernelversion}` теперь тоже раскрывается в число.
- URL вида `https://cdn.kernel.org/.../v%{kernelversion}.x/linux-%{tar_ver}.tar.xz`
  раскрывается до реального адреса и скачивается.
- Добавлен тест на kernel-спецификацию; всего 43 теста.

[0.5.4]: https://github.com/SergeyDjam/rabf/releases/tag/v0.5.4

## [0.5.3] — 2026-11-30

### Changed / Fixed

- `show` без TYPE печатает **все 15 полей модели Project** в том же порядке,
  что эталон (`id`, `name`, `fullname`, `git_url`, `created_at`, `updated_at`,
  `visibility`, `ancestry`, `default_branch`, `is_package`, `owner`,
  `repositories`, `owner_type`, `maintainer`, `project_statistics`).
- Форматирование значений как в Python: строки без кавычек, `True`/`False`,
  `None`, репозитории `platform/name`, словари с `u''`, даты — локальное время
  (`datetime.fromtimestamp()` в эталоне).
- `show buildlists` использует формат `id (project:arch - status)`.
- `show build-platforms`/`build-repos` берут данные из
  `/api/v1/platforms/platforms_for_build.json`, `save-to-*` — из проекта.
- `serde_json` с `preserve_order` — порядок полей ответа сохраняется.
- 3 новых теста форматирования `show`; всего 42 теста.

[0.5.3]: https://github.com/SergeyDjam/rabf/releases/tag/v0.5.3

## [0.5.2] — 2026-11-30

### Added / Fixed

- `put`: если исходника нет на диске, но он есть в `.abf.yml` с хешем,
  файл скачивается из FileStore и обрабатывается дальше (вместо «Skipping»).
- `put`: источники `SourceN: https://...` скачиваются по URL, затем загружаются
  в FileStore; `.abf.yml` заполняется новым хешем.
- Тест на мок-сервере: восстановление отсутствующего исходника и обновление
  `.abf.yml`. Всего 40 тестов.

[0.5.2]: https://github.com/SergeyDjam/rabf/releases/tag/v0.5.2

## [0.5.1] — 2026-11-30

### Fixed

- `put`: парсер spec раскрывает rpm-макросы `%{name}` / `%{version}` в именах
  `Source*`/`Patch*` (как rpm-биндинги в эталоне). Ошибка
  `%{name}-%{version}.tar.gz does not exist` устранена.
- `put`: если исходника нет в корне git, файл ищется в `%{_sourcedir}` через
  `rpm --eval`.
- Добавлен тест на раскрытие макросов. Всего 39 тестов.

[0.5.1]: https://github.com/SergeyDjam/rabf/releases/tag/v0.5.1

## [0.5.0] — 2026-11-30

### Added

- ETag-кэш `/tmp/abf_cache` для GET-запросов: `If-None-Match` и обработка
  HTTP 304 с телом из кэша (как в `abf/api/jsn.py`). `--clear-cache` очищает
  каталог.
- Интерактивная начальная настройка: если конфига нет и stdin — терминал,
  `rabf` запрашивает URL, логин, пароль, FileStore и значения по умолчанию
  и сохраняет `~/.config/abf/config.toml`.
- Источник секретов `kpx` (использует тот же `keepassxc-cli` бэкенд;
  полноценный KeePassXC Browser API по UNIX-сокету не реализован).
- Мок-серверные тесты сетевых команд: `search`, `info`, `status`, `publish`,
  проверка ETag-кэша (5 тестов).

### Verified

- `cargo fmt --all`, `cargo build --release`, `cargo test --release`
  (38 тестов), `cargo clippy --all-targets --locked -- -D warnings` — успешно.

[0.5.0]: https://github.com/SergeyDjam/rabf/releases/tag/v0.5.0

## [0.4.0] — 2026-11-30

### Added

- Все 29 команд эталонного abf-console-client доступны: добавлены отдельные
  `proj-alias` и `test` (проверка модели данных через ABF API).
- `copy --pack` полностью реализован: архив `name-version.tar.gz` и удаление
  лишних файлов, как в `pack_project()` эталона.
- Тесты для команд: 26 unit-тестов в модулях, 3 CLI-теста (проверка регистрации
  всех команд и глобальных опций), 4 интеграционных теста — всего 33.
- Тесты проверяют URL клонирования и remote, payload pull request'а,
  эндпоинты add/remove repository, разбор sizes, alias add/remove/locate,
  упаковку `copy --pack`, error-пути `create`/`mock-urpm`.

### Fixed

- Конфликт clap-ID globals `--config` и `mock-urpm --config`: у команды
  `mock-urpm` аргумент переименован в `--mock-config` (`-c` сохранён).
- `tar` больше не ругается на изменяющийся архив: архив создаётся во временном
  файле вне каталога и затем перемещается на место.

### Verified

- `cargo fmt --all`, `cargo build --release`, `cargo test --release`
  (33 теста), `cargo clippy --all-targets --locked -- -D warnings` — успешно.

[0.4.0]: https://github.com/SergeyDjam/rabf/releases/tag/v0.4.0

## [0.3.0] — 2026-11-28

### Added

- Портированы оставшиеся команды эталонного клиента: `publish`, `search`,
  `info`, `show`, `alias`, `locate`, `remote`, `update`, `destroy`, `add`,
  `remove`, `create-empty`, `fork` (включая `proj_alias` через `--alias`),
  `clean`, `chain-build`, `pullrequest`, `copy`, `rpmbuild`, `mock-urpm`,
  `create` (импорт SRPM). Всего реализовано 22 команды из 29 эталонных.
- `src/api/project.rs` — общее разрешение имён проектов и владельцев
  (`get_id.json`, `search.json`), используется build и новыми командами.
- `config::write_ini` — запись `~/.abfcfg` и `~/.abf_projects`.

### Known limitations

- Не перенесены внутренняя команда `test`, ETag-кэш `/tmp/abf_cache`,
  KeePassXC Browser API (`kpx`) и интерактивный first-start.
- `copy --pack` предупреждает и работает без упаковки; `mock-urpm` и `create`
  — упрощённые обёртки над системными утилитами.

### Verified

- `cargo fmt --all && cargo build --release && cargo test --release` — успешно, 7 тестов.
- `cargo clippy --all-targets --locked -- -D warnings` — успешно, 0 предупреждений.

[0.3.0]: https://github.com/SergeyDjam/rabf/releases/tag/v0.3.0

## [0.2.1] — 2026-11-28

### Fixed

- Сборка не требовала OpenSSL: удалена зависимость `git2` (`libgit2-sys` →
  `openssl-sys`/`libz-sys`). Git-операции выполняются через системный `git`,
  как в эталонном клиенте.
- `keyring` переведён на чистый Rust-бэкенд `crypto-rust` (без OpenSSL).
- TLS в `reqwest` — только `rustls-tls` (`default-features = false`).

### Verified

- `cargo fmt --all && cargo build --release && cargo test --release` — успешно
  (в т.ч. в сборочном окружении rpmbuild `/home/builder/rpmbuild/BUILD/projects/rabf`);
  3 unit-теста и 4 интеграционных теста прошли. `openssl-sys` в сборке отсутствует.

[0.2.1]: https://github.com/SergeyDjam/rabf/releases/tag/v0.2.1

## [0.2.0] — 2026-11-27

### Added

- Сверка с эталонным исходным кодом `/config/home/projects/ABF/abf-console-client-src`:
  `abf.py`, `abf/model.py`, `abf/api/jsn.py`, `abf/console/{config,misc}.py`.
- Команды `get`, `store`, `status`, `build` (базовая реализация заданий ABF).
- Поддержка аргументов-хешей `fetch HASH...` (аналог `wget -c --content-disposition`).
- Пример эталонного INI-конфига `abfcfg.example`.
- Документация по командам и осознанным отличиям от эталона.

### Changed

- Конфиг: эталонный `~/.abfcfg` — **INI** (схема 4), а не JSON. Миграция
  переписана на INI-парсер; добавлены `git_uri`, `default_group`, валидация
  `default_publish_status` и `config_version`.
- `fetch`: ищет корень git-репозитория, как эталон; скачивание FileStore без
  Authorization; ошибки скачивания файлов не прерывают остальные.
- `put`: загрузка выполняется даже без `-m`; по умолчанию берёт только
  `Source*` из spec (не патчи); `-s` принимает `10k`/`1MiB`; удаление
  устаревших версий пакета и секции `removed_sources`; флаги эталона
  `-f/-b/-s/-n/-a`.
- Загрузка в FileStore: проверка SHA1 через `GET /api/v1/file_stores.json?hash=`
  перед multipart POST (дедупликация как в эталоне).
- `Cargo.toml`/`api`: добавлены общие JSON-методы (`get_json`, `post_json`,
  `put_json`, `delete_json`) для API ABF.

### Fixed

- `human2bytes`: исправлен баг эталона с suffixes.
- `fetch --only`: отсутствующий ключ теперь корректная ошибка.
- Первый коммит в репозитории (пустой список родителей) в `git2`-пути.

### Known limitations

- Не перенесены `clean`, `publish`, `chain_build`, `alias`, `remote`, `update`,
  `search`, `info`, `fork`, `pullrequest`, `create*`, `mock-urpm`, `rpmbuild`.
- Нет ETag-кэша, KeePassXC Browser API (`kpx`) и интерактивного first-start.
- Полная автоматическая резолюция `build` (ветка → платформа) упрощена.
- Сборка и тесты не запускались: в окружении нет `cargo`/`rustc`.

## [0.1.0] — 2026-11-27

### Added

- Репозиторий `rabf` реконструирован из сессии OpenCode «Миграция abf console на Rust»
  (`ses_8mNTs2cmgv1SkLFsReaOKhEP`, оригинал `ses_nCJzKcqC2UfTQkSXsXcMUApe3a`).
- `fetch` и `put`, TOML-конфиг, источники секретов, Dockerfile, RPM spec, CI.
- Документация: `README.md`, `README_ru.md`, `ANALYSIS.md`, `LICENSE` (GPLv3).

[0.2.0]: https://github.com/SergeyDjam/rabf/releases/tag/v0.2.0
[0.1.0]: https://github.com/SergeyDjam/rabf/releases/tag/v0.1.0
