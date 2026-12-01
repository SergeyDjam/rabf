//! Работа с ABF FileStore: скачивание по SHA1 и загрузка с дедупликацией.
//!
//! Вспомогательные функции скачивания живут в `commands/fetch.rs`, чтобы
//! modules не зависели друг от друга при сборке из частично обновлённых копий.

use crate::api::client::ApiClient;
use crate::error::Error;
use indicatif::{ProgressBar, ProgressStyle};
use reqwest::blocking::multipart::{Form, Part};
use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;

impl ApiClient {
    /// Скачать файл по SHA1: `{file_store_url}/api/v1/file_stores/{sha1}`.
    /// Как в эталоне, запрос идёт без Authorization.
    pub fn fetch_file(&self, sha_hash: &str, dest_path: &Path) -> Result<(), Error> {
        let url = format!("{}/api/v1/file_stores/{}", self.file_store_url(), sha_hash);
        let mut response = reqwest::blocking::get(&url)?;
        if !response.status().is_success() {
            return Err(Error::Api(format!(
                "download failed: HTTP {} ({})",
                response.status(),
                url
            )));
        }

        let total = response.content_length().unwrap_or(0);
        let pb = ProgressBar::new(total);
        pb.set_style(
            ProgressStyle::default_bar()
                .template("{msg} [{bar:40.cyan/blue}] {bytes}/{total_bytes} ({eta})")
                .unwrap_or_else(|_| ProgressStyle::default_bar())
                .progress_chars("=> "),
        );
        pb.set_message(
            dest_path
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| sha_hash.to_string()),
        );

        if let Some(parent) = dest_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut file = File::create(dest_path)?;
        let mut buffer = [0u8; 8192];
        loop {
            let n = response.read(&mut buffer)?;
            if n == 0 {
                break;
            }
            file.write_all(&buffer[..n])?;
            pb.inc(n as u64);
        }
        pb.finish_and_clear();
        Ok(())
    }

    /// Проверить, есть ли уже файл с таким SHA1 (GET file_stores.json?hash=).
    pub fn file_exists(&self, sha_hash: &str) -> Result<Option<String>, Error> {
        let params = [("hash", sha_hash.to_string())];
        let json = self.get_json_filestore("/api/v1/file_stores.json", &params)?;
        let items = json
            .get("file_stores")
            .and_then(|v| v.as_array())
            .or_else(|| json.as_array());
        if let Some(items) = items {
            for item in items {
                if let Some(hash) = item.get("sha1_hash").and_then(|v| v.as_str()) {
                    return Ok(Some(hash.to_string()));
                }
                if let Some(hash) = item.get("hash").and_then(|v| v.as_str()) {
                    return Ok(Some(hash.to_string()));
                }
            }
        }
        Ok(None)
    }

    /// Загрузить файл в FileStore, вернуть SHA1 из ответа.
    pub fn upload_file(&self, file_path: &Path) -> Result<String, Error> {
        let local_hash = crate::utils::hash::compute_sha1(file_path)?;
        if let Some(existing) = self.file_exists(&local_hash)? {
            return Ok(existing);
        }

        let file_name = file_path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .ok_or_else(|| Error::Config("invalid file name".to_string()))?;
        let content = std::fs::read(file_path)?;
        let part = Part::bytes(content)
            .file_name(file_name)
            .mime_str("application/octet-stream")?;
        let form = Form::new().part("file_store[file]", part);
        let url = format!("{}/api/v1/upload", self.file_store_url());

        let response = self.client.post(&url).multipart(form).send()?;
        if !response.status().is_success() {
            return Err(Error::Api(format!(
                "upload failed: HTTP {}",
                response.status()
            )));
        }
        let json: serde_json::Value = response.json()?;
        json.get("sha1_hash")
            .or_else(|| json.get("hash"))
            .and_then(|v| v.as_str())
            .map(str::to_string)
            .ok_or_else(|| Error::Api("upload response has no sha1_hash".to_string()))
    }
}
