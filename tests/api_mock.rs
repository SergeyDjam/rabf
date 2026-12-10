//! Сетевые сценарии команд на локальном мок-сервере (без реального ABF).

use rabf::api::ApiClient;
use rabf::commands::{build_action, build_list, info, publish, put, search, status};
use rabf::config::AbfConfig;
use rabf::credentials::SecretSpec;
use std::collections::VecDeque;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};

type Response = (u16, String, String); // status, body, extra headers

static CWD_LOCK: Mutex<()> = Mutex::new(());

struct Mock {
    url: String,
    requests: Arc<Mutex<Vec<String>>>,
    handle: JoinHandle<()>,
}

impl Mock {
    fn new(responses: Vec<Response>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let expected = responses.len();
        let responses = Arc::new(Mutex::new(VecDeque::from(responses)));
        let requests = Arc::new(Mutex::new(Vec::new()));
        let requests_copy = requests.clone();
        let handle = thread::spawn(move || {
            for _ in 0..expected {
                let Ok((mut stream, _)) = listener.accept() else {
                    break;
                };
                let mut buffer = [0u8; 8192];
                let n = stream.read(&mut buffer).unwrap_or(0);
                let request = String::from_utf8_lossy(&buffer[..n]).to_string();
                requests_copy.lock().unwrap().push(request);
                let (code, body, extra) = responses.lock().unwrap().pop_front().unwrap_or((
                    500,
                    "no mock response".to_string(),
                    String::new(),
                ));
                let reason = match code {
                    200 => "OK",
                    304 => "Not Modified",
                    _ => "Error",
                };
                let mut response = format!(
                    "HTTP/1.1 {} {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n",
                    code,
                    reason,
                    body.len()
                );
                if !extra.is_empty() {
                    response.push_str(&extra);
                    if !extra.ends_with("\r\n") {
                        response.push_str("\r\n");
                    }
                }
                response.push_str("Connection: close\r\n\r\n");
                response.push_str(&body);
                let _ = stream.write_all(response.as_bytes());
                let _ = stream.flush();
            }
        });
        Self {
            url,
            requests,
            handle,
        }
    }

    fn config(&self) -> AbfConfig {
        let mut config = AbfConfig::default();
        config.api_url = self.url.clone();
        config.file_store_url = self.url.clone();
        config.login = SecretSpec::plain("user".to_string());
        config.password = SecretSpec::plain("pass".to_string());
        config
    }

    fn requests(&self) -> Vec<String> {
        self.requests.lock().unwrap().clone()
    }

    fn finish(self) {
        self.handle.join().unwrap();
    }
}

#[test]
fn search_uses_search_endpoint() {
    let mock = Mock::new(vec![(
        200,
        r#"{"results":{"projects":[{"name":"hello","id":1}]}}"#.to_string(),
        String::new(),
    )]);
    search::run(&mock.config(), "projects", "hello").unwrap();
    let requests = mock.requests();
    assert!(requests[0].contains("GET /api/v1/search.json"));
    assert!(requests[0].contains("type=projects"));
    assert!(requests[0].contains("query=hello"));
    mock.finish();
}

#[test]
fn info_lists_projects() {
    let mock = Mock::new(vec![(
        200,
        r#"{"projects":[{"id":1,"name":"hello"}]}"#.to_string(),
        String::new(),
    )]);
    info::run(
        &mock.config(),
        info::InfoOptions {
            kind: "projects".to_string(),
            filters: vec![],
            outputs: vec!["name".to_string()],
        },
    )
    .unwrap();
    assert!(mock.requests()[0].contains("GET /api/v1/projects.json"));
    mock.finish();
}

#[test]
fn status_reads_build_list() {
    let mock = Mock::new(vec![(
        200,
        r#"{"build_list":{"id":123,"status":0,"project":{"fullname":"djam/hello"},"arch":{"name":"x86_64"}}}"#
            .to_string(),
        String::new(),
    )]);
    status::run(
        &mock.config(),
        status::StatusOptions {
            ids: vec!["123".to_string()],
            project: None,
            short: true,
        },
    )
    .unwrap();
    assert!(mock.requests()[0].contains("GET /api/v1/build_lists/123.json"));
    mock.finish();
}

#[test]
fn publish_only_publishes_completed_builds() {
    let mock = Mock::new(vec![
        (
            200,
            r#"{"build_list":{"id":1,"status":0}}"#.to_string(),
            String::new(),
        ),
        (
            200,
            r#"{"build_list":{"message":"Build is queued for publishing"}}"#.to_string(),
            String::new(),
        ),
    ]);
    publish::run(&mock.config(), vec!["1".to_string()]).unwrap();
    let requests = mock.requests();
    assert!(requests[0].contains("/api/v1/build_lists/1.json"));
    assert!(requests[1].contains("PUT /api/v1/build_lists/1/publish.json"));
    mock.finish();
}

#[test]
fn build_action_uses_put_endpoint() {
    let mock = Mock::new(vec![(
        200,
        r#"{"build_list":{"message":"Build is queued for canceling"}}"#.to_string(),
        String::new(),
    )]);
    build_action::run(&mock.config(), "cancel", vec!["42".to_string()]).unwrap();
    let requests = mock.requests();
    assert!(requests[0].contains("PUT /api/v1/build_lists/42/cancel.json"));
    mock.finish();
}

#[test]
fn build_list_passes_server_side_filters() {
    let mock = Mock::new(vec![(
        200,
        r#"{"build_lists":[{"id":1,"status":0,"project":{"fullname":"djam/hello"},"arch":{"name":"x86_64"}}]}"#
            .to_string(),
        String::new(),
    )]);
    build_list::run(
        &mock.config(),
        build_list::BuildListOptions {
            project: None,
            page: 1,
            per_page: 20,
            filters: vec!["status=6000".to_string()],
        },
    )
    .unwrap();
    let request = &mock.requests()[0];
    assert!(request.contains("GET /api/v1/build_lists.json"));
    assert!(request.contains("filter%5Bstatus%5D=6000") || request.contains("filter[status]=6000"));
    mock.finish();
}

#[test]
fn get_json_uses_etag_cache_on_304() {
    let _ = std::fs::remove_dir_all("/tmp/abf_cache");
    let mock = Mock::new(vec![
        (
            200,
            r#"{"value":1}"#.to_string(),
            "ETag: \"v1\"\r\n".to_string(),
        ),
        (304, String::new(), String::new()),
    ]);
    let client = ApiClient::new(mock.config()).unwrap();
    let first = client.get_json("/api/v1/test", &[]).unwrap();
    let second = client.get_json("/api/v1/test", &[]).unwrap();
    assert_eq!(first, second);
    assert_eq!(first["value"], 1);
    let requests = mock.requests();
    assert!(!requests[0].contains("If-None-Match"));
    assert!(requests[1].to_lowercase().contains("if-none-match: \"v1\""));
    mock.finish();
}

#[test]
fn put_skips_missing_source_without_yaml_entry() {
    let _guard = CWD_LOCK.lock().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join(".git")).unwrap();
    std::fs::write(
        root.join("hello.spec"),
        "Name: hello\nVersion: 1.0\nSource0: %{name}-%{version}.tar.gz\n",
    )
    .unwrap();

    let mock = Mock::new(vec![]);
    let mut config = mock.config();
    config.rules.put_autoload = false;
    let old_dir = std::env::current_dir().unwrap();
    std::env::set_current_dir(root).unwrap();
    let result = put::run(
        &config,
        put::PutOptions {
            message: None,
            add_folders: false,
            add_binaries: false,
            minimal_file_size: "0".to_string(),
            keep_files: true,
            upload_all: false,
        },
    );
    std::env::set_current_dir(old_dir).unwrap();

    // Отсутствующий Source без записи в .abf.yml — не фатальная ошибка.
    result.unwrap();
    assert!(!root.join("hello-1.0.tar.gz").exists());
    mock.finish();
}

#[test]
fn put_skips_unresolvable_source_when_autoload_enabled() {
    let _guard = CWD_LOCK.lock().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join(".git")).unwrap();
    std::fs::write(
        root.join("hello.spec"),
        "Name: hello\nVersion: 1.0\nSource0: %{name}-%{version}.tar.gz\n",
    )
    .unwrap();

    let mock = Mock::new(vec![]);
    let config = mock.config(); // rules.put_autoload = true по умолчанию
    let old_dir = std::env::current_dir().unwrap();
    std::env::set_current_dir(root).unwrap();
    let result = put::run(
        &config,
        put::PutOptions {
            message: None,
            add_folders: false,
            add_binaries: false,
            minimal_file_size: "0".to_string(),
            keep_files: true,
            upload_all: false,
        },
    );
    std::env::set_current_dir(old_dir).unwrap();

    // Нет ни локального файла, ни URL, ни записи в .abf.yml — скачать нечего,
    // но put не должен падать.
    result.unwrap();
    mock.finish();
}

#[test]
fn put_autoload_downloads_url_source_and_uploads() {
    let _guard = CWD_LOCK.lock().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join(".git")).unwrap();
    let mock = Mock::new(vec![
        // загрузка по URL
        (200, "binary\u{0}data".to_string(), String::new()),
        // проверка дедупликации в FileStore
        (200, r#"{"file_stores":[]}"#.to_string(), String::new()),
        // multipart-загрузка
        (
            200,
            r#"{"sha1_hash":"uploadedhash"}"#.to_string(),
            String::new(),
        ),
    ]);
    std::fs::write(
        root.join("hello.spec"),
        format!(
            "Name: hello\nVersion: 1.0\nSource0: {}/hello-1.0.tar.gz\n",
            mock.url
        ),
    )
    .unwrap();
    let config = mock.config(); // put.autoload=true по умолчанию
    let old_dir = std::env::current_dir().unwrap();
    std::env::set_current_dir(root).unwrap();
    let result = put::run(
        &config,
        put::PutOptions {
            message: None,
            add_folders: false,
            add_binaries: false,
            minimal_file_size: "0".to_string(),
            keep_files: true,
            upload_all: false,
        },
    );
    std::env::set_current_dir(old_dir).unwrap();
    result.unwrap();

    assert!(root.join("hello-1.0.tar.gz").exists());
    let yaml = std::fs::read_to_string(root.join(".abf.yml")).unwrap();
    assert!(yaml.contains("uploadedhash"), "yaml: {}", yaml);
    mock.finish();
}

#[test]
fn put_restores_missing_source_from_filestore() {
    let _guard = CWD_LOCK.lock().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join(".git")).unwrap();
    std::fs::write(
        root.join("hello.spec"),
        "Name: hello\nVersion: 1.0\nSource0: %{name}-%{version}.tar.gz\n",
    )
    .unwrap();
    std::fs::write(
        root.join(".abf.yml"),
        "sources:\n  hello-1.0.tar.gz: oldhash\n",
    )
    .unwrap();

    let mock = Mock::new(vec![
        // fetch_file по хешу из .abf.yml
        (200, "binary\u{0}data".to_string(), String::new()),
        // проверка дедупликации перед загрузкой
        (200, r#"{"file_stores":[]}"#.to_string(), String::new()),
        // ответ multipart-загрузки
        (200, r#"{"sha1_hash":"newhash"}"#.to_string(), String::new()),
    ]);

    let mut config = mock.config();
    config.default_group = "djam".to_string();
    let old_dir = std::env::current_dir().unwrap();
    std::env::set_current_dir(root).unwrap();
    let result = put::run(
        &config,
        put::PutOptions {
            message: None,
            add_folders: false,
            add_binaries: false,
            minimal_file_size: "0".to_string(),
            keep_files: true,
            upload_all: false,
        },
    );
    std::env::set_current_dir(old_dir).unwrap();
    result.unwrap();

    assert!(root.join("hello-1.0.tar.gz").exists());
    let yaml = std::fs::read_to_string(root.join(".abf.yml")).unwrap();
    assert!(yaml.contains("newhash"), "yaml: {}", yaml);
    mock.finish();
}
