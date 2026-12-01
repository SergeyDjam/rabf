//! `rabf mock-urpm -c CONFIG` — сборка через mock-urpm (упрощённый вариант).

use crate::error::Error;
use crate::git::repo::GitRepo;
use std::path::PathBuf;
use std::process::Command;

pub fn run(config: &str) -> Result<(), Error> {
    let cfg = config_path(config);
    if !cfg.exists() {
        return Err(Error::Config(format!(
            "mock-urpm config not found: {}",
            cfg.display()
        )));
    }
    let repo = GitRepo::discover()?;

    let work = PathBuf::from("/var/lib/mock/abf/src");
    std::fs::create_dir_all(&work)?;
    let status = Command::new("cp")
        .args(["-a", ".", &work.to_string_lossy()])
        .current_dir(&repo.root)
        .status()?;
    if !status.success() {
        return Err(Error::Config("failed to copy repository".to_string()));
    }
    if work.join(".abf.yml").exists() {
        let rabf = std::env::current_exe()?;
        Command::new(rabf)
            .arg("fetch")
            .current_dir(&work)
            .status()?;
    }

    let pattern = work.join("*.spec").to_string_lossy().to_string();
    let mut specs: Vec<_> = glob::glob(&pattern)
        .map_err(|e| Error::Spec(e.to_string()))?
        .filter_map(Result::ok)
        .collect();
    specs.sort();
    let spec = specs
        .first()
        .ok_or_else(|| Error::Spec("no *.spec file found".to_string()))?;
    let resultdir = PathBuf::from("/tmp/abf/mock-urpm/result");
    std::fs::create_dir_all(&resultdir)?;

    let status = Command::new("mock-urpm")
        .arg("--config")
        .arg(config)
        .arg("--buildsrpm")
        .arg("--spec")
        .arg(spec)
        .arg("--sources")
        .arg(&work)
        .arg("--resultdir")
        .arg(&resultdir)
        .status()?;
    if !status.success() {
        return Err(Error::Config("mock-urpm --buildsrpm failed".to_string()));
    }

    let srpm = std::fs::read_dir(&resultdir)?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .find(|p| p.extension().map(|e| e == "rpm").unwrap_or(false))
        .ok_or_else(|| Error::Config("no src.rpm produced".to_string()))?;
    let status = Command::new("mock-urpm")
        .arg("--config")
        .arg(config)
        .arg("--rebuild")
        .arg(&srpm)
        .arg("--resultdir")
        .arg(&resultdir)
        .status()?;
    if !status.success() {
        return Err(Error::Config("mock-urpm --rebuild failed".to_string()));
    }

    let cwd = std::env::current_dir()?;
    for entry in std::fs::read_dir(&resultdir)? {
        let path = entry?.path();
        if path.is_file() && path.extension().map(|e| e == "rpm").unwrap_or(false) {
            std::fs::copy(&path, cwd.join(path.file_name().unwrap()))?;
        }
    }
    println!("Done");
    Ok(())
}

fn config_path(config: &str) -> PathBuf {
    PathBuf::from("/etc/abf/mock-urpm/configs").join(format!("{}.cfg", config))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_missing_config() {
        let err = run("__definitely_missing_config__").unwrap_err();
        assert!(err.to_string().contains("config not found"));
    }
}
