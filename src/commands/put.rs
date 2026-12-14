//! `rabf put` — загрузка бинарных файлов в FileStore и обновление `.abf.yml`,
//! затем (если указано сообщение) git commit/push.

use crate::api::ApiClient;
use crate::config::AbfConfig;
use crate::error::Error;
use crate::git::git_command;
use crate::git::repo::GitOperations;
use crate::spec::parse_spec;
use crate::utils::{human2bytes, is_text_file};
use regex::Regex;
use serde_yaml::{Mapping, Value};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct PutOptions {
    pub message: Option<String>,
    pub add_folders: bool,
    pub add_binaries: bool,
    pub minimal_file_size: String,
    pub keep_files: bool,
    pub upload_all: bool,
}

pub fn run(config: &AbfConfig, options: PutOptions) -> Result<(), Error> {
    let repo = GitOperations::open_repo()?;
    let root = GitOperations::workdir(&repo)?;
    let yaml_path = root.join(".abf.yml");

    let min_size = human2bytes(&options.minimal_file_size)?;
    let errors = upload_files(
        config,
        &root,
        &yaml_path,
        min_size,
        !options.keep_files,
        options.upload_all,
    )?;
    if errors > 0 {
        return Err(Error::Config(format!("{} error(s) during upload", errors)));
    }

    let Some(message) = options.message.as_deref() else {
        return Ok(()); // без -m эталонный клиент только загружает файлы
    };

    if options.add_folders {
        git_command(&["add", "--all"], &root)?;
    } else {
        for entry in std::fs::read_dir(std::env::current_dir()?)? {
            let path = entry?.path();
            if !path.is_file() {
                continue;
            }
            if !is_text_file(&path) && !options.add_binaries {
                continue;
            }
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            git_command(&["add", &name], &root)?;
        }
    }
    if yaml_path.exists() {
        let yaml = yaml_path.to_string_lossy().to_string();
        git_command(&["add", "-f", &yaml], &root)?;
    }
    git_command(&["commit", "-m", message], &root)?;
    println!("Commited.");
    git_command(&["push"], &root)?;
    println!("Pushed");
    Ok(())
}

fn upload_files(
    config: &AbfConfig,
    root: &Path,
    yaml_path: &Path,
    min_size: u64,
    remove_files: bool,
    upload_all: bool,
) -> Result<usize, Error> {
    let spec_path = find_spec(root)?;
    let client = ApiClient::new(config.clone())?;

    let mut yaml: Value = if yaml_path.exists() {
        match serde_yaml::from_str(&std::fs::read_to_string(yaml_path)?) {
            Ok(value) => value,
            Err(_) => {
                println!(
                    "Warning: {} is corrupted and will be rewritten",
                    yaml_path.display()
                );
                Value::Mapping(Mapping::new())
            }
        }
    } else {
        Value::Mapping(Mapping::new())
    };

    let names: Vec<String> = if upload_all {
        std::fs::read_dir(root)?
            .filter_map(Result::ok)
            .filter(|entry| entry.path().is_file())
            .map(|entry| entry.file_name().to_string_lossy().to_string())
            .collect()
    } else {
        parse_spec(&spec_path)?.sources
    };

    let autoload = config.rules.put_autoload;
    let mut errors = 0usize;
    let mut changed = false;
    for src in names {
        let (filename, is_url) = if src.contains("://") {
            (
                Path::new(&src)
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or(src.clone()),
                true,
            )
        } else {
            (src.clone(), false)
        };
        let mut path = root.join(&filename);
        if !path.is_file() {
            // Эталонный клиент ищет исходник ещё и в %{_sourcedir}.
            if let Some(dir) = rpm_sourcedir() {
                let candidate = std::path::PathBuf::from(dir).join(&filename);
                if candidate.is_file() {
                    path = candidate;
                }
            }
        }
        let recorded_hash = sources_mapping(&mut yaml)?
            .get(Value::String(filename.clone()))
            .and_then(|v| v.as_str())
            .map(str::to_string);
        let mut missing = !path.is_file() || std::fs::metadata(&path)?.len() == 0;

        // Файл может отсутствовать локально, но быть уже известным FileStore
        // по хешу из .abf.yml — восстановим его перед обработкой.
        if missing {
            if let Some(hash) = &recorded_hash {
                println!(
                    "{}: not found locally, fetching from FileStore ({})",
                    filename, hash
                );
                match client.fetch_file(hash, &path) {
                    Ok(()) => missing = false,
                    Err(err) => eprintln!("error: cannot fetch {}: {}", filename, err),
                }
            }
        }
        if missing && autoload && is_url {
            println!("{}: downloading source from URL", src);
            match download_url(&src, &path) {
                Ok(()) => missing = false,
                Err(err) => eprintln!("error: cannot download {}: {}", src, err),
            }
        }
        if missing {
            if is_url {
                if autoload {
                    errors += 1;
                } else {
                    println!("{}: URL will be used instead. Skipping.", src);
                }
            } else if recorded_hash.is_some() {
                println!(
                    "{}: not found or empty, but listed in .abf.yml. Skipping.",
                    src
                );
            } else {
                // Для простого имени без URL и без записи в .abf.yml скачать
                // нечего: autoload тут не поможет. Это предупреждение, а не
                // фатальная ошибка — put продолжит commit/push.
                println!("{}: Source file does not exist, skipping.", path.display());
            }
            continue;
        }

        let size = std::fs::metadata(&path)?.len();
        if size < min_size || is_text_file(&path) {
            if sources_mapping(&mut yaml)?
                .remove(Value::String(filename.clone()))
                .is_some()
            {
                changed = true;
            }
            continue;
        }

        let hash = client.upload_file(&path)?;
        let key = Value::String(filename.clone());
        let different = match sources_mapping(&mut yaml)?.get(&key) {
            Some(Value::String(old)) => old != &hash,
            _ => true,
        };
        if different {
            remove_old_versions(&mut yaml, &filename)?;
            sources_mapping(&mut yaml)?.insert(key, Value::String(hash));
            changed = true;
        }
        println!("File {} has been processed", filename);
        if remove_files {
            std::fs::remove_file(&path)?;
            println!("Removed local file {}", path.display());
        }
    }

    if let Some(Value::Mapping(removed)) = yaml.get_mut("removed_sources") {
        removed.clear();
        changed = true;
    }
    if changed {
        std::fs::write(yaml_path, serde_yaml::to_string(&yaml)?)?;
        println!("Updated {}", yaml_path.display());
    }
    Ok(errors)
}

fn find_spec(root: &Path) -> Result<PathBuf, Error> {
    let pattern = root.join("*.spec").to_string_lossy().to_string();
    let mut specs: Vec<PathBuf> = glob::glob(&pattern)
        .map_err(|e| Error::Spec(e.to_string()))?
        .filter_map(Result::ok)
        .collect();
    specs.sort();
    match specs.len() {
        1 => Ok(specs.remove(0)),
        0 => Err(Error::Spec(format!(
            "no *.spec file found in {}",
            root.display()
        ))),
        n => Err(Error::Spec(format!(
            "{} spec files found, expected exactly one",
            n
        ))),
    }
}

fn sources_mapping(root: &mut Value) -> Result<&mut Mapping, Error> {
    if !root.is_mapping() {
        *root = Value::Mapping(Mapping::new());
    }
    let map = root
        .as_mapping_mut()
        .ok_or_else(|| Error::Config(".abf.yml root is not a mapping".to_string()))?;
    let key = Value::String("sources".to_string());
    if !map.contains_key(&key) {
        map.insert(key.clone(), Value::Mapping(Mapping::new()));
    }
    match map.get_mut(&key) {
        Some(Value::Mapping(mapping)) => Ok(mapping),
        _ => Err(Error::Config(
            "'sources' in .abf.yml is not a mapping".to_string(),
        )),
    }
}

/// Скачать исходник по URL из `SourceN:` (режим `rules.put.autoload = on`).
/// Сначала reqwest, затем wget/curl как fallback для сайтов, которые
/// отдают странные Content-Encoding/редиректы.
fn download_url(url: &str, dest: &std::path::Path) -> Result<(), Error> {
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)?;
    }

    let reqwest_result = (|| -> Result<(), Error> {
        let client = reqwest::blocking::Client::builder()
            .user_agent(format!("rabf/{}", env!("CARGO_PKG_VERSION")))
            .connect_timeout(std::time::Duration::from_secs(30))
            .timeout(None)
            .build()?;
        let response = client.get(url).send()?;
        if !response.status().is_success() {
            return Err(Error::Api(format!("HTTP {}", response.status())));
        }
        std::fs::write(dest, response.bytes()?)?;
        Ok(())
    })();
    if reqwest_result.is_ok() {
        return Ok(());
    }

    for program in ["wget", "curl"] {
        let status = if program == "wget" {
            std::process::Command::new(program)
                .args(["-c", "-O", &dest.to_string_lossy(), url])
                .status()
        } else {
            std::process::Command::new(program)
                .args(["-L", "-o", &dest.to_string_lossy(), url])
                .status()
        };
        if let Ok(status) = status {
            if status.success() && dest.is_file() {
                return Ok(());
            }
        }
    }
    reqwest_result
}

/// Запросить %{_sourcedir} у rpm (если установлен).
fn rpm_sourcedir() -> Option<String> {
    let output = std::process::Command::new("rpm")
        .args(["--eval", "%{_sourcedir}"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let value = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if value.is_empty() || value.starts_with('%') {
        None
    } else {
        Some(value)
    }
}

fn remove_old_versions(yaml: &mut Value, filename: &str) -> Result<(), Error> {
    let re = Regex::new(
        r"^([\w\d\.\-]+)-([\w\d\.]+)\.(tar\.gz|tar\.xz|gem|run|tgz|zip|tar\.bz2|crate|tar\.zst|tar\.lzma)$",
    )?;
    let Some(caps) = re.captures(filename) else {
        return Ok(());
    };
    let prefix = caps[1].to_string();
    let sources = sources_mapping(yaml)?;
    let stale: Vec<Value> = sources
        .keys()
        .filter_map(|key| {
            let name = key.as_str()?;
            let other = re.captures(name)?;
            if other[1] == prefix {
                Some(key.clone())
            } else {
                None
            }
        })
        .collect();
    for key in stale {
        println!("Removing {} from .abf.yml", key.as_str().unwrap_or("?"));
        sources.remove(&key);
    }
    Ok(())
}
