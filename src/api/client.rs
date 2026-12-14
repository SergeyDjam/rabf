//! Базовый HTTP-клиент ABF с Basic Auth (как в abf/api/jsn.py эталонного клиента).

use crate::config::AbfConfig;
use crate::error::Error;
use base64::engine::general_purpose::STANDARD;
use base64::Engine as _;
use reqwest::blocking::Client;
use reqwest::header::{HeaderMap, HeaderValue, AUTHORIZATION, ETAG, IF_NONE_MATCH, USER_AGENT};
use reqwest::StatusCode;
use serde_json::Value;
use std::path::PathBuf;
use std::time::Duration;

pub struct ApiClient {
    pub client: Client,
    pub config: AbfConfig,
}

impl ApiClient {
    fn auth_headers(config: &AbfConfig) -> Result<HeaderMap, Error> {
        let login = config.get_login()?;
        let password = config.get_password()?;
        let auth = STANDARD.encode(format!("{}:{}", login, password));

        let mut headers = HeaderMap::new();
        let user_agent = format!("rabf/{}", env!("CARGO_PKG_VERSION"));
        let user_agent = HeaderValue::from_str(&user_agent)
            .map_err(|e| Error::Config(format!("invalid user agent: {}", e)))?;
        headers.insert(USER_AGENT, user_agent);
        let auth_value = HeaderValue::from_str(&format!("Basic {}", auth))
            .map_err(|e| Error::Config(format!("invalid authorization header: {}", e)))?;
        headers.insert(AUTHORIZATION, auth_value);
        Ok(headers)
    }

    pub fn new(config: AbfConfig) -> Result<Self, Error> {
        let headers = Self::auth_headers(&config)?;
        // Таймаут по умолчанию 30s действует на весь запрос; для обычных
        // API-вызовов этого достаточно.
        let client = Client::builder()
            .default_headers(headers)
            .connect_timeout(Duration::from_secs(30))
            .build()?;
        Ok(Self { client, config })
    }

    /// Отдельный клиент для загрузки в FileStore: без общего таймаута.
    /// У reqwest blocking по умолчанию timeout = 30s на весь запрос, а
    /// 64-мегабайтный архив при 590 КБ/с грузится ~2 минуты — эталонный
    /// abf (Python http.client) таймаута не имеет.
    pub fn upload_client(&self) -> Result<Client, Error> {
        let headers = Self::auth_headers(&self.config)?;
        Ok(Client::builder()
            .default_headers(headers)
            .connect_timeout(Duration::from_secs(30))
            .timeout(None)
            .build()?)
    }

    pub fn file_store_url(&self) -> &str {
        self.config.file_store_url.trim_end_matches('/')
    }

    pub fn api_url(&self) -> &str {
        self.config.api_url.trim_end_matches('/')
    }

    fn url(&self, path: &str) -> String {
        format!("{}{}", self.api_url(), path)
    }

    /// GET JSON с базового URL ABF, с ETag-кэшем в /tmp/abf_cache.
    /// При HTTP 304 тело берётся из кэша (как в abf/api/jsn.py).
    pub fn get_json(&self, path: &str, params: &[(&str, String)]) -> Result<Value, Error> {
        let (etag_path, data_path) = Self::cache_paths(path, params);
        let mut request = self.client.get(self.url(path)).query(params);
        if let Ok(etag) = std::fs::read_to_string(&etag_path) {
            request = request.header(IF_NONE_MATCH, etag.trim());
        }
        let response = request.send()?;

        if response.status() == StatusCode::NOT_MODIFIED {
            let cached = std::fs::read_to_string(&data_path)
                .map_err(|e| Error::Api(format!("cannot read cached response: {}", e)))?;
            return serde_json::from_str(&cached)
                .map_err(|e| Error::Api(format!("invalid cached JSON: {}", e)));
        }

        let etag = response
            .headers()
            .get(ETAG)
            .and_then(|v| v.to_str().ok())
            .map(str::to_string);
        let text = Self::response_text(response)?;
        if let Some(etag) = etag {
            if let Some(parent) = etag_path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            if let Some(parent) = data_path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let _ = std::fs::write(&etag_path, etag);
            let _ = std::fs::write(&data_path, &text);
        }
        serde_json::from_str(&text).map_err(|e| Error::Api(format!("invalid JSON response: {}", e)))
    }

    fn cache_paths(path: &str, params: &[(&str, String)]) -> (PathBuf, PathBuf) {
        let key = crate::utils::hash_str(&format!("{}|{:?}", path, params));
        let root = PathBuf::from("/tmp/abf_cache");
        (
            root.join("etags").join(format!("{}.etag", key)),
            root.join("etag_data").join(format!("{}.json", key)),
        )
    }

    /// GET JSON с базового URL FileStore (используется для проверки SHA1).
    pub fn get_json_filestore(
        &self,
        path: &str,
        params: &[(&str, String)],
    ) -> Result<Value, Error> {
        let url = format!("{}{}", self.file_store_url(), path);
        let response = self.client.get(url).query(params).send()?;
        Self::parse_response(response)
    }

    pub fn post_json(&self, path: &str, body: &Value) -> Result<Value, Error> {
        let response = self.client.post(self.url(path)).json(body).send()?;
        Self::parse_response(response)
    }

    pub fn put_json(&self, path: &str, body: &Value) -> Result<Value, Error> {
        let response = self.client.put(self.url(path)).json(body).send()?;
        Self::parse_response(response)
    }

    pub fn delete_json(&self, path: &str, body: &Value) -> Result<Value, Error> {
        let response = self.client.delete(self.url(path)).json(body).send()?;
        Self::parse_response(response)
    }

    fn response_text(response: reqwest::blocking::Response) -> Result<String, Error> {
        let status = response.status();
        let text = response.text()?;
        if !status.is_success() {
            return Err(Error::Api(format!("HTTP {}: {}", status, text.trim())));
        }
        Ok(text)
    }

    fn parse_response(response: reqwest::blocking::Response) -> Result<Value, Error> {
        let text = Self::response_text(response)?;
        serde_json::from_str(&text).map_err(|e| Error::Api(format!("invalid JSON response: {}", e)))
    }
}
