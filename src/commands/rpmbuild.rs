//! `rabf rpmbuild [-b b|s|a|p] [-s DIR]` — локальная сборка RPM из git-проекта.

use crate::config::AbfConfig;
use crate::error::Error;
use crate::git::git_output;
use crate::git::repo::GitRepo;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

pub struct RpmbuildOptions {
    pub build: String,
    pub save_folder: Option<String>,
}

pub fn run(config: &AbfConfig, options: RpmbuildOptions) -> Result<(), Error> {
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
    if config.changelog == "enabled" {
        append_changelog_from_git(&spec, &work)?;
    }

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

/// Дописать %changelog из git log, если его нет в spec (эталон: changelog=enabled).
fn append_changelog_from_git(spec: &Path, root: &Path) -> Result<(), Error> {
    let existing = std::fs::read_to_string(spec)?;
    if existing.contains("%changelog") {
        return Ok(());
    }
    let log = git_output(
        &[
            "log",
            "--date=short",
            "--pretty=format:%ad%x09%an <%ae>%x09%s",
        ],
        root,
    )?;
    let mut entries = String::from("\n%changelog\n");
    for line in log.lines() {
        let mut parts = line.splitn(3, '\t');
        let (Some(date), Some(author), Some(subject)) = (parts.next(), parts.next(), parts.next())
        else {
            continue;
        };
        entries.push_str(&format!("* {} {}\n- {}\n", date, author, subject));
    }
    std::fs::OpenOptions::new()
        .append(true)
        .open(spec)?
        .write_all(entries.as_bytes())?;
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
