//! `rabf get` — клонирование проекта ABF (эталон: abf.py::get).

use crate::config::AbfConfig;
use crate::error::Error;
use crate::git::git_command;
use std::path::Path;

pub struct GetOptions {
    pub project: String,
    pub branch: Option<String>,
}

pub fn run(config: &AbfConfig, options: GetOptions) -> Result<(), Error> {
    let (owner, name) = split_project(config, &options.project)?;
    let url = clone_url(config, &owner, &name);

    let cwd = std::env::current_dir()?;
    let mut args: Vec<&str> = vec!["clone"];
    if let Some(branch) = options.branch.as_deref() {
        args.push("-b");
        args.push(branch);
    }
    args.push(&url);
    git_command(&args, &cwd)?;

    if options.branch.is_none()
        && !config.default_branch.is_empty()
        && config.default_branch != "master"
    {
        let dir = Path::new(&name);
        // Ошибка checkout не считается фатальной (эталонный клиент молча откатывается).
        let _ = git_command(&["checkout", &config.default_branch], dir);
    }
    println!("Successfully cloned {}", url);
    Ok(())
}

fn split_project(config: &AbfConfig, project: &str) -> Result<(String, String), Error> {
    let mut parts = project.trim_end_matches('/').split('/');
    let first = parts.next().unwrap_or_default();
    if let Some(second) = parts.next() {
        return Ok((first.to_string(), second.to_string()));
    }
    if config.git_uri.contains("github.com") || config.default_group.contains("openmandriva") {
        return Ok((String::new(), first.to_string()));
    }
    if config.default_group.is_empty() {
        return Err(Error::Config("default_group is not configured".to_string()));
    }
    Ok((config.default_group.clone(), first.to_string()))
}

fn clone_url(config: &AbfConfig, owner: &str, name: &str) -> String {
    let project = if owner.is_empty() {
        name.to_string()
    } else {
        format!("{}/{}", owner, name)
    };
    if config.git_uri.starts_with("git@") {
        format!("{}:{}.git", config.git_uri.trim_end_matches(':'), project)
    } else {
        format!("{}/{}.git", config.git_uri.trim_end_matches('/'), project)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_clone_url_with_default_group() {
        let mut config = AbfConfig::default();
        config.git_uri = "https://djam@abf.rosa.ru".to_string();
        config.default_group = "djam".to_string();
        assert_eq!(
            split_project(&config, "hello").unwrap(),
            ("djam".into(), "hello".into())
        );
        assert_eq!(
            clone_url(&config, "djam", "hello"),
            "https://djam@abf.rosa.ru/djam/hello.git"
        );
    }

    #[test]
    fn supports_scp_like_git_uri() {
        let mut config = AbfConfig::default();
        config.git_uri = "git@github.com".to_string();
        config.default_group = "openmandriva".to_string();
        assert_eq!(clone_url(&config, "", "hello"), "git@github.com:hello.git");
    }

    #[test]
    fn github_projects_have_no_group() {
        let mut config = AbfConfig::default();
        config.git_uri = "https://github.com".to_string();
        config.default_group = "djam".to_string();
        assert_eq!(
            split_project(&config, "hello").unwrap(),
            ("".into(), "hello".into())
        );
    }
}
