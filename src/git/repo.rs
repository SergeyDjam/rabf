//! Поиск git-репозитория и базовые операции через `git` CLI.
//!
//! Раньше здесь использовался `git2`, который тянет `libgit2-sys` →
//! `openssl-sys`/`libz-sys`. Для чистого rustls-сборки зависимость удалена:
//! эталонный abf-console-client тоже работает через системный `git`.

use crate::error::Error;
use crate::git::git_command;
use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct GitRepo {
    pub root: PathBuf,
}

impl GitRepo {
    /// Найти `.git` в текущей или родительских директориях.
    pub fn discover() -> Result<Self, Error> {
        let mut dir = std::env::current_dir()?;
        loop {
            if dir.join(".git").exists() {
                return Ok(Self { root: dir });
            }
            if !dir.pop() {
                break;
            }
        }
        Err(Error::Git(
            "you have to be in a git repository directory".to_string(),
        ))
    }
}

#[derive(Debug, Clone, Copy)]
pub struct GitOperations;

impl GitOperations {
    pub fn open_repo() -> Result<GitRepo, Error> {
        GitRepo::discover()
    }

    /// Добавить всё и сделать коммит.
    pub fn commit_all(repo: &GitRepo, message: &str) -> Result<(), Error> {
        git_command(&["add", "--all"], &repo.root)?;
        git_command(&["commit", "-m", message], &repo.root)
    }

    /// Отправить текущую ветку в origin.
    pub fn push(repo: &GitRepo) -> Result<(), Error> {
        git_command(&["push"], &repo.root)
    }

    pub fn workdir(repo: &GitRepo) -> Result<PathBuf, Error> {
        Ok(repo.root.clone())
    }
}
