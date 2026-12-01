//! `rabf copy SRC [DST] [-p]` — копирование ветки в другую, с упаковкой Sources.

use crate::error::Error;
use crate::git::{git_command, git_output, repo::GitRepo};
use crate::spec::parse_spec;
use std::path::Path;
use std::process::Command;

pub fn run(src: &str, dst: Option<&str>, pack: bool) -> Result<(), Error> {
    let repo = GitRepo::discover()?;
    let root = &repo.root;
    let start = git_output(&["rev-parse", "--abbrev-ref", "HEAD"], root)?;
    let target = dst.unwrap_or(&start);
    if src == target {
        return Err(Error::Config(
            "source and destination branches must differ".to_string(),
        ));
    }

    if start != target {
        git_command(&["checkout", target], root)?;
    }
    Command::new("rm")
        .args(["-rf", "./*"])
        .current_dir(root)
        .status()
        .map_err(Error::Io)?;
    if let Err(err) = git_command(&["checkout", src, "*"], root) {
        eprintln!("error: {}, restoring {}", err, start);
        let _ = git_command(&["reset", "--hard", &start], root);
        return Err(err);
    }
    if pack {
        pack_project(root)?;
        git_command(&["reset"], root)?;
    }
    println!("Done: {} -> {}", src, target);
    Ok(())
}

/// Аналог pack_project() из misc.py: архив name-version.tar.gz и удаление
/// всех файлов, кроме .git, архива и spec-файла.
fn pack_project(root: &Path) -> Result<(), Error> {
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
    let tarball = format!("{}-{}.tar.gz", data.name, data.version);
    let tarball_path = root.join(&tarball);
    if tarball_path.exists() {
        std::fs::remove_file(&tarball_path)?;
    }
    let base = root
        .file_name()
        .ok_or_else(|| Error::Config("invalid repository path".to_string()))?;
    let parent = root
        .parent()
        .ok_or_else(|| Error::Config("repository has no parent".to_string()))?;
    // архив должен лежать вне архивируемого каталога, иначе tar ругается
    // «файл изменился во время чтения».
    let temp_tarball = parent.join(format!(".rabf-pack-{}", tarball));
    let status = Command::new("tar")
        .arg("czf")
        .arg(&temp_tarball)
        .arg("--exclude-vcs")
        .arg(base)
        .current_dir(parent)
        .status()?;
    if !status.success() {
        let _ = std::fs::remove_file(&temp_tarball);
        return Err(Error::Config("tar failed".to_string()));
    }
    std::fs::rename(&temp_tarball, &tarball_path)?;

    let spec_name = spec
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string();
    for entry in std::fs::read_dir(root)? {
        let path = entry?.path();
        let name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
        if name == ".git" || name == tarball || name == spec_name {
            continue;
        }
        if path.is_dir() {
            std::fs::remove_dir_all(&path)?;
        } else {
            std::fs::remove_file(&path)?;
        }
    }
    println!("Packed sources into {}", tarball_path.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pack_project_creates_tarball_and_cleans_directory() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("hello");
        std::fs::create_dir_all(root.join(".git")).unwrap();
        std::fs::write(
            root.join("hello.spec"),
            "Name: hello\nVersion: 1.0\nSource0: hello-1.0.tar.gz\n",
        )
        .unwrap();
        std::fs::write(root.join("README"), "docs").unwrap();
        std::fs::write(root.join("hello-1.0.tar.gz"), "binary").unwrap();

        pack_project(&root).unwrap();

        assert!(root.join("hello-1.0.tar.gz").exists());
        assert!(root.join("hello.spec").exists());
        assert!(root.join(".git").exists());
        assert!(!root.join("README").exists());
    }
}
