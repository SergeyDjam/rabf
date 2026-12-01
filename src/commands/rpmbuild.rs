//! `rabf rpmbuild [-b b|s|a] [-s DIR]` — локальная сборка RPM из git-проекта.

use crate::error::Error;
use crate::git::repo::GitRepo;
use std::path::{Path, PathBuf};
use std::process::Command;

pub struct RpmbuildOptions {
    pub build: String,
    pub save_folder: Option<String>,
}

pub fn run(options: RpmbuildOptions) -> Result<(), Error> {
    let repo = GitRepo::discover()?;
    let work = PathBuf::from("/tmp/abf/rpmbuild");
    if work.exists() {
        std::fs::remove_dir_all(&work)?;
    }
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
        let status = Command::new(rabf)
            .arg("fetch")
            .current_dir(&work)
            .status()?;
        if !status.success() {
            return Err(Error::Config("abf fetch failed".to_string()));
        }
    }

    let spec = find_spec(&work)?;

    let topdir = work.to_string_lossy();
    let status = Command::new("rpmbuild")
        .arg(format!("-b{}", options.build))
        .arg("--define")
        .arg(format!("_topdir {}", topdir))
        .arg(spec)
        .current_dir(&work)
        .status()?;
    if !status.success() {
        return Err(Error::Config("rpmbuild failed".to_string()));
    }

    let cwd = std::env::current_dir()?;
    for sub in ["RPMS", "SRPMS"] {
        let dir = work.join(sub);
        if !dir.exists() {
            continue;
        }
        for entry in std::fs::read_dir(dir)? {
            let path = entry?.path();
            if path.is_file() {
                std::fs::copy(&path, cwd.join(path.file_name().unwrap()))?;
            }
        }
    }

    if let Some(save) = options.save_folder {
        let dest = Path::new(&save);
        if dest.exists() {
            std::fs::remove_dir_all(dest)?;
        }
        std::fs::rename(&work, dest)?;
        println!("rpmbuild folder saved to {}", dest.display());
    }
    println!("Done");
    Ok(())
}

fn find_spec(root: &Path) -> Result<PathBuf, Error> {
    let pattern = root.join("*.spec").to_string_lossy().to_string();
    let mut specs: Vec<PathBuf> = glob::glob(&pattern)
        .map_err(|e| Error::Spec(e.to_string()))?
        .filter_map(Result::ok)
        .collect();
    specs.sort();
    specs
        .into_iter()
        .next()
        .ok_or_else(|| Error::Spec("no *.spec file found".to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_first_spec_file() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("b.spec"), "").unwrap();
        std::fs::write(dir.path().join("a.spec"), "").unwrap();
        let spec = find_spec(dir.path()).unwrap();
        assert_eq!(spec.file_name().unwrap(), "a.spec");
    }
}
