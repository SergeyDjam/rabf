//! `rabf clean [--auto-remove]` — проверка согласованности spec, файлов и .abf.yml.

use crate::error::Error;
use crate::git::repo::GitRepo;
use crate::spec::parse_spec;
use serde_yaml::{Mapping, Value};
use std::collections::HashSet;
use std::path::Path;

pub fn run(auto_remove: bool) -> Result<(), Error> {
    let repo = GitRepo::discover()?;
    let root = &repo.root;
    let pattern = root.join("*.spec").to_string_lossy().to_string();
    let mut specs: Vec<_> = glob::glob(&pattern)
        .map_err(|e| Error::Spec(e.to_string()))?
        .filter_map(Result::ok)
        .collect();
    specs.sort();
    let spec = specs
        .first()
        .ok_or_else(|| Error::Spec("no *.spec file found".to_string()))?;
    let data = parse_spec(spec)?;
    let mut spec_files: HashSet<String> = data
        .sources
        .iter()
        .chain(data.patches.iter())
        .cloned()
        .collect();

    let yaml_path = root.join(".abf.yml");
    let mut yaml: Value = if yaml_path.exists() {
        serde_yaml::from_str(&std::fs::read_to_string(&yaml_path)?)?
    } else {
        Value::Mapping(Mapping::new())
    };

    let mut yaml_files = HashSet::new();
    if let Some(sources) = yaml.get("sources").and_then(|v| v.as_mapping()) {
        for key in sources.keys() {
            if let Some(name) = key.as_str() {
                yaml_files.insert(name.to_string());
            }
        }
    }

    for name in &spec_files {
        if !root.join(name).exists() && !yaml_files.contains(name) {
            println!("WARNING: {} listed in spec but file is missing", name);
        }
    }
    for name in &yaml_files {
        if !spec_files.contains(name) {
            println!("WARNING: {} in .abf.yml but not in spec", name);
        }
    }

    if auto_remove {
        if let Some(sources) = yaml.get_mut("sources").and_then(|v| v.as_mapping_mut()) {
            let stale: Vec<Value> = sources
                .keys()
                .filter(|key| {
                    key.as_str()
                        .map(|name| !spec_files.contains(name))
                        .unwrap_or(true)
                })
                .cloned()
                .collect();
            for key in stale {
                println!("Removing {} from .abf.yml", key.as_str().unwrap_or("?"));
                sources.remove(&key);
            }
        }
        for entry in std::fs::read_dir(root)? {
            let path = entry?.path();
            if !path.is_file() || is_special(&path, spec) {
                continue;
            }
            let name = path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string();
            if !spec_files.contains(&name) && !yaml_files.contains(&name) {
                println!("Removing unnecessary file {}", name);
                std::fs::remove_file(&path)?;
            }
        }
        spec_files.clear();
        std::fs::write(&yaml_path, serde_yaml::to_string(&yaml)?)?;
    }
    Ok(())
}

fn is_special(path: &Path, spec: &Path) -> bool {
    path == spec
        || path
            .file_name()
            .map(|n| n == ".abf.yml" || n == "Cargo.toml" || n == "Cargo.lock")
            .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn special_files_are_kept() {
        let spec = Path::new("/tmp/hello.spec");
        assert!(is_special(spec, spec));
        assert!(is_special(Path::new("/tmp/.abf.yml"), spec));
        assert!(is_special(Path::new("/tmp/Cargo.toml"), spec));
        assert!(!is_special(Path::new("/tmp/hello-1.0.tar.gz"), spec));
    }
}
