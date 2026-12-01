//! `rabf locate [update|update-recursive]` — кэш расположения проектов.

use crate::config::{read_ini, write_ini, AbfConfig};
use crate::error::Error;
use std::collections::HashMap;
use std::path::Path;

pub struct LocateOptions {
    pub action: Option<String>,
    pub project: Option<String>,
    pub directory: Option<String>,
}

pub fn run(options: LocateOptions) -> Result<(), Error> {
    run_with_path(options, &AbfConfig::projects_path()?)
}

pub fn run_with_path(options: LocateOptions, path: &Path) -> Result<(), Error> {
    let mut sections = if path.exists() {
        read_ini(path)?
    } else {
        HashMap::new()
    };

    match options.action.as_deref() {
        None => {
            let project = options
                .project
                .ok_or_else(|| Error::Config("specify -p PROJECT".to_string()))?;
            if let Some(location) = sections.get(&project).and_then(|s| s.get("location")) {
                println!("{}", location);
            } else {
                println!("Location for {} is not cached", project);
            }
        }
        Some("update") => {
            let dir = options
                .directory
                .map(std::path::PathBuf::from)
                .unwrap_or(std::env::current_dir()?);
            update_location(&mut sections, &dir)?;
            write_ini(path, &sections)?;
        }
        Some("update-recursive") => {
            let root = options
                .directory
                .map(std::path::PathBuf::from)
                .unwrap_or(std::env::current_dir()?);
            for entry in walk(&root) {
                update_location(&mut sections, &entry)?;
            }
            write_ini(path, &sections)?;
        }
        Some(other) => return Err(Error::Config(format!("unknown locate action: {}", other))),
    }
    Ok(())
}

fn update_location(
    sections: &mut HashMap<String, HashMap<String, String>>,
    dir: &Path,
) -> Result<(), Error> {
    if !dir.join(".git").exists() {
        return Ok(());
    }
    let owner_name = crate::git::git_output(&["remote", "get-url", "origin"], dir).ok();
    let url = match owner_name {
        Some(url) => url,
        None => return Ok(()),
    };
    let re = regex::Regex::new(r"[:/]([^/]+)/([^/]+?)(?:\.git)?$")?;
    if let Some(caps) = re.captures(&url) {
        let project = format!("{}/{}", &caps[1], &caps[2]);
        sections
            .entry(project)
            .or_default()
            .insert("location".to_string(), dir.to_string_lossy().to_string());
    }
    Ok(())
}

fn walk(root: &Path) -> Vec<std::path::PathBuf> {
    let mut out = Vec::new();
    if let Ok(entries) = std::fs::read_dir(root) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() && !path.is_symlink() {
                if path.join(".git").exists() {
                    out.push(path.clone());
                }
                out.extend(walk(&path));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prints_cached_location() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(".abf_projects");
        std::fs::write(&path, "[djam/hello]\nlocation = /src/hello\n").unwrap();
        // Функция ничего не меняет, просто проверяем, что чтение проходит.
        run_with_path(
            LocateOptions {
                action: None,
                project: Some("djam/hello".to_string()),
                directory: None,
            },
            &path,
        )
        .unwrap();
    }
}
