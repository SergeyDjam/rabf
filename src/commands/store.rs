//! `rabf store PATH` — загрузить файл в FileStore и вывести его SHA1.

use crate::api::ApiClient;
use crate::config::AbfConfig;
use crate::error::Error;
use std::path::{Path, PathBuf};

pub fn run(config: &AbfConfig, path: &str) -> Result<String, Error> {
    let expanded = expand_path(path);
    if !Path::new(&expanded).is_file() {
        return Err(Error::NotFound(format!(
            "file not found: {}",
            expanded.display()
        )));
    }
    let client = ApiClient::new(config.clone())?;
    let hash = client.upload_file(&expanded)?;
    println!("{}: {}", path, hash);
    Ok(hash)
}

fn expand_path(path: &str) -> PathBuf {
    if let Some(rest) = path.strip_prefix("~/") {
        dirs::home_dir()
            .map(|home| home.join(rest))
            .unwrap_or_else(|| PathBuf::from(path))
    } else {
        PathBuf::from(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expands_relative_and_tilde_paths() {
        assert_eq!(expand_path("/tmp/a"), PathBuf::from("/tmp/a"));
        let home = dirs::home_dir().unwrap();
        assert_eq!(expand_path("~/a"), home.join("a"));
    }
}
