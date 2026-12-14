//! Работа с ABF FileStore: скачивание по SHA1 и загрузка с дедупликацией.
//!
//! Вспомогательные функции скачивания живут в `commands/fetch.rs`, чтобы
//! modules не зависели друг от друга при сборке из частично обновлённых копий.

use crate::api::client::ApiClient;
use crate::error::Error;
use indicatif::{ProgressBar, ProgressStyle};
use reqwest::blocking::multipart::{Form, Part};
use reqwest::header::{CONTENT_RANGE, RANGE};
use reqwest::StatusCode;
use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::path::Path;
use std::time::Duration;

/// Скачать URL с докачкой (как в `abf/console/download.py` эталона 3.0.3.16,
/// но без бага: при `Range` файл открывается на дозапись, а не перезаписывается).
/// Запрос идёт без Authorization — FileStore отдаёт файлы анонимно.
pub fn download_resumable(url: &str, dest: &Path, show_progress: bool) -> Result<(), Error> {
    let existing = std::fs::metadata(dest)
        .ok()
        .map(|m| m.len())
        .filter(|len| *len > 0);

    let client = reqwest::blocking::Client::builder()
        .connect_timeout(Duration::from_secs(30))
        .timeout(None)
        .build()?;
    let mut response = retry_network("download", || {
        let mut request = client.get(url);
        if let Some(offset) = existing {
            request = request.header(RANGE, format!("bytes={}-", offset));
        }
        let response = request.send()?;
        if response.status().is_server_error() {
            return Err(Error::Api(format!(
                "download failed: HTTP {}",
                response.status()
            )));
        }
        Ok(response)
    })?;

    // Сервер сообщил, что запрошенный диапазон уже полностью есть локально.
    if response.status() == StatusCode::RANGE_NOT_SATISFIABLE {
        return Ok(());
    }
    if !response.status().is_success() {
        return Err(Error::Api(format!(
            "download failed: HTTP {} ({})",
            response.status(),
            url
        )));
    }

    let partial = response.status() == StatusCode::PARTIAL_CONTENT && existing.is_some();
    let total = if partial {
        response
            .headers()
            .get(CONTENT_RANGE)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.rsplit('/').next())
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or_else(|| existing.unwrap_or(0) + response.content_length().unwrap_or(0))
    } else {
        response.content_length().unwrap_or(0)
    };

    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut file: Box<dyn Write> = if partial {
        Box::new(OpenOptions::new().append(true).open(dest)?)
    } else {
        Box::new(File::create(dest)?)
    };

    let pb = if show_progress {
        let pb = ProgressBar::new(total);
        pb.set_style(
            ProgressStyle::default_bar()
                .template("{msg} [{bar:40.cyan/blue}] {bytes}/{total_bytes} ({eta})")
                .unwrap_or_else(|_| ProgressStyle::default_bar())
                .progress_chars("=> "),
        );
        pb.set_message(
            dest.file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default(),
        );
        if partial {
            pb.inc(existing.unwrap_or(0));
        }
        Some(pb)
    } else {
        None
    };

    let mut buffer = [0u8; 8192];
    loop {
        let n = response.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        file.write_all(&buffer[..n])?;
        if let Some(pb) = &pb {
            pb.inc(n as u64);
        }
    }
    if let Some(pb) = pb {
        pb.finish_and_clear();
    }
    Ok(())
}

/// Повторить сетевую операцию при transient-ошибках (обрыв соединения, 5xx).
fn retry_network<T>(label: &str, mut op: impl FnMut() -> Result<T, Error>) -> Result<T, Error> {
    let mut delay = Duration::from_secs(1);
    for attempt in 1..=3 {
        match op() {
            Ok(value) => return Ok(value),
            Err(err) => {
                let retryable = matches!(err, Error::Network(_))
                    || matches!(&err, Error::Api(message) if message.contains("HTTP 5"));
                if !retryable || attempt == 3 {
                    return Err(err);
                }
                eprintln!(
                    "warning: {} failed ({}), retry {}/3...",
                    label,
                    err,
                    attempt + 1
                );
                std::thread::sleep(delay);
                delay *= 2;
            }
        }
    }
    unreachable!()
}

impl ApiClient {
    /// Скачать файл по SHA1: `{file_store_url}/api/v1/file_stores/{sha1}`.
    /// Как в эталоне, запрос идёт без Authorization.
    pub fn fetch_file(&self, sha_hash: &str, dest_path: &Path) -> Result<(), Error> {
        let url = format!("{}/api/v1/file_stores/{}", self.file_store_url(), sha_hash);
        download_resumable(&url, dest_path, true)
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
        let url = format!("{}/api/v1/upload", self.file_store_url());
        let upload_client = self.upload_client()?;
        let response = retry_network("upload", || {
            // Файл перечитывается на каждой попытке, чтобы не держать
            // лишнюю копию в памяти для больших архивов.
            let content = std::fs::read(file_path)?;
            let part = Part::bytes(content)
                .file_name(file_name.clone())
                .mime_str("application/octet-stream")?;
            let form = Form::new().part("file_store[file]", part);
            let response = upload_client.post(&url).multipart(form).send()?;
            if response.status().is_server_error() {
                return Err(Error::Api(format!(
                    "upload failed: HTTP {}",
                    response.status()
                )));
            }
            Ok(response)
        })?;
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    #[test]
    fn retries_transient_errors() {
        let attempts = std::cell::Cell::new(0);
        let result = retry_network("test", || {
            let n = attempts.get() + 1;
            attempts.set(n);
            if n < 3 {
                Err(Error::Api("HTTP 503".to_string()))
            } else {
                Ok("ok")
            }
        });
        assert_eq!(result.unwrap(), "ok");
        assert_eq!(attempts.get(), 3);
    }

    #[test]
    fn download_resumes_from_local_offset() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let dir = tempfile::tempdir().unwrap();
        let dest = dir.path().join("artifact.bin");
        std::fs::write(&dest, b"abc").unwrap();

        let handle = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut buffer = [0u8; 4096];
            let n = stream.read(&mut buffer).unwrap();
            let request = String::from_utf8_lossy(&buffer[..n]).to_string();
            assert!(
                request.to_ascii_lowercase().contains("range: bytes=3-"),
                "request must ask for the remaining range: {request}"
            );
            let body = b"def";
            let response = format!(
                "HTTP/1.1 206 Partial Content\r\nContent-Length: {}\r\nContent-Range: bytes 3-5/6\r\nConnection: close\r\n\r\n",
                body.len()
            );
            stream.write_all(response.as_bytes()).unwrap();
            stream.write_all(body).unwrap();
            stream.flush().unwrap();
        });

        download_resumable(&url, &dest, false).unwrap();
        handle.join().unwrap();
        assert_eq!(std::fs::read(&dest).unwrap(), b"abcdef");
    }

    #[test]
    fn download_truncates_when_server_ignores_range() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let dir = tempfile::tempdir().unwrap();
        let dest = dir.path().join("artifact.bin");
        std::fs::write(&dest, b"old").unwrap();

        let handle = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut buffer = [0u8; 4096];
            let _ = stream.read(&mut buffer).unwrap();
            let body = b"fresh";
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            stream.write_all(response.as_bytes()).unwrap();
            stream.write_all(body).unwrap();
            stream.flush().unwrap();
        });

        download_resumable(&url, &dest, false).unwrap();
        handle.join().unwrap();
        assert_eq!(std::fs::read(&dest).unwrap(), b"fresh");
    }
}
