//! `rabf remote GROUP [NAME]` — добавить remot' группы и сделать fetch.

use crate::config::AbfConfig;
use crate::error::Error;
use crate::git::{git_command, git_output, repo::GitRepo};
use regex::Regex;

pub fn run(config: &AbfConfig, group: &str, name: Option<&str>) -> Result<(), Error> {
    let repo = GitRepo::discover()?;
    let origin = git_output(&["remote", "get-url", "origin"], &repo.root)?;
    let re = Regex::new(r"[:/]([^/]+)/([^/]+?)(?:\.git)?$")?;
    let project = re
        .captures(&origin)
        .map(|caps| caps[2].to_string())
        .ok_or_else(|| Error::Git(format!("cannot detect project from {}", origin)))?;

    let url = remote_url(config, group, &project, name);
    if git_output(&["remote"], &repo.root)
        .unwrap_or_default()
        .lines()
        .any(|line| line == group)
    {
        git_command(&["remote", "set-url", group, &url], &repo.root)?;
    } else {
        git_command(&["remote", "add", group, &url], &repo.root)?;
    }
    git_command(&["fetch", group], &repo.root)?;
    println!("Remote {} -> {} fetched", group, url);
    Ok(())
}

fn remote_url(config: &AbfConfig, group: &str, project: &str, name: Option<&str>) -> String {
    match name {
        Some(name) => name.to_string(),
        None if config.git_uri.starts_with("git@") => format!(
            "{}:{}/{}.git",
            config.git_uri.trim_end_matches(':'),
            group,
            project
        ),
        None => format!(
            "{}/{}/{}.git",
            config.git_uri.trim_end_matches('/'),
            group,
            project
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_group_remote_url() {
        let mut config = AbfConfig::default();
        config.git_uri = "https://djam@abf.rosa.ru".to_string();
        assert_eq!(
            remote_url(&config, "import", "hello", None),
            "https://djam@abf.rosa.ru/import/hello.git"
        );
        assert_eq!(remote_url(&config, "x", "y", Some("custom")), "custom");
    }
}
