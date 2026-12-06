//! `rabf fetch` — получение файлов из ABF FileStore.
//!
//! Без аргументов: читает `.abf.yml` в корне git-репозитория и скачивает
//! файлы из раздела `sources` (имя → SHA1), как `fetch_files()` в misc.py.
//! С аргументами-хешами: `wget -c --content-disposition` из эталонного клиента.

use crate::api::ApiClient;
use crate::config::AbfConfig;
use crate::error::Error;
use crate::git::repo::GitOperations;
use crate::utils::hash::compute_sha1;
use std::collections::HashMap;
use std::path::Path;

/// Извлечь `sources` из `.abf.yml` как пары «имя файла → SHA1».
pub fn read_sources(path: &Path) -> Result<HashMap<String, String>, Error> {
    let content = std::fs::read_to_string(path)?;
    let yaml: serde_yaml::Value = serde_yaml::from_str(&content)?;
    let mut result = HashMap::new();
    match yaml.get("sources").and_then(|v| v.as_mapping()) {
        Some(sources) => {
            for (key, value) in sources {
                if let (Some(name), Some(hash)) = (key.as_str(), value.as_str()) {
                    result.insert(name.to_string(), hash.to_string());
                }
            }
        }
        None => {
            return Err(Error::Config(format!(
                "Incorrect .abf.yml file: no 'sources' key in {}",
                path.display()
            )))
        }
    }
    Ok(result)
}

pub fn run(config: &AbfConfig, hashes: Vec<String>, only: Vec<String>) -> Result<(), Error> {
    if !hashes.is_empty() {
        for hash in hashes {
            println!("Fetching file with hash {}", hash);
            let url = format!(
                "{}/api/v1/file_stores/{}",
                config.file_store_url.trim_end_matches('/'),
                hash
            );
            // NAME берём из Content-Disposition, как `wget --content-disposition`
            // в эталонном клиенте; сама загрузка — с поддержкой докачки.
            let name = reqwest::blocking::get(&url)?
                .headers()
                .get(reqwest::header::CONTENT_DISPOSITION)
                .and_then(|v| v.to_str().ok())
                .and_then(parse_content_disposition)
                .unwrap_or_else(|| hash.clone());
            let dest = std::env::current_dir()?.join(name);
            if let Err(err) = crate::api::filestore::download_resumable(&url, &dest, false) {
                println!("error: {}", err);
            }
        }
        return Ok(());
    }

    let repo = GitOperations::open_repo()
        .map_err(|_| Error::Config("You have to be in a git repository directory".to_string()))?;
    let root = GitOperations::workdir(&repo)?;
    let yaml_path = root.join(".abf.yml");
    if !yaml_path.exists() {
        return Err(Error::Config(format!(
            "File \"{}\" can not be found",
            yaml_path.display()
        )));
    }

    let sources = read_sources(&yaml_path)?;
    let to_fetch: Vec<(String, String)> = if only.is_empty() {
        sources.into_iter().collect()
    } else {
        only.iter()
            .map(|name| {
                sources
                    .get(name)
                    .cloned()
                    .map(|hash| (name.clone(), hash))
                    .ok_or_else(|| Error::Config(format!("key '{}' not found in .abf.yml", name)))
            })
            .collect::<Result<Vec<_>, _>>()?
    };

    let client = ApiClient::new(config.clone())?;
    for (filename, hash) in to_fetch {
        println!("Fetching file {}", filename);
        let path = root.join(&filename);
        if path.is_file() {
            if compute_sha1(&path)? == hash {
                println!("  already present and has a correct hash — skipping");
                continue;
            }
            println!("  hash is not the same as in .abf.yml, it will be rewritten");
            // Нельзя докачивать файл с неверным содержимым: Range от его
            // длины может дать 416 и оставить битый файл.
            std::fs::remove_file(&path)?;
        }
        let url = format!("{}/api/v1/file_stores/{}", client.file_store_url(), hash);
        if let Err(err) = crate::api::filestore::download_resumable(&url, &path, true) {
            // Эталонный клиент продолжает обработку остальных файлов.
            println!("error: {}", err);
        }
    }
    Ok(())
}

fn parse_content_disposition(header: &str) -> Option<String> {
    for part in header.split(';') {
        let part = part.trim();
        if let Some(value) = part.strip_prefix("filename=") {
            return Some(value.trim_matches('"').to_string());
        }
        if let Some(value) = part.strip_prefix("filename*=UTF-8''") {
            return Some(value.to_string());
        }
    }
    None
}
