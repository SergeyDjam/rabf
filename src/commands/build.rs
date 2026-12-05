//! `rabf build` — создание заданий сборки (эталон: abf.py::build + model.py).

use crate::api::ApiClient;
use crate::config::{read_ini, AbfConfig};
use crate::error::Error;
use crate::git::git_output;
use regex::Regex;
use serde_json::{json, Value};

#[derive(Debug, Default, Clone)]
pub struct BuildOptions {
    pub project: Option<String>,
    pub branch: Option<String>,
    pub tag: Option<String>,
    pub commit: Option<String>,
    pub save_to_repository: Option<String>,
    pub arches: Vec<String>,
    pub repositories: Vec<String>,
    pub build_lists: Vec<i64>,
    pub auto_publish_status: Option<String>,
    pub skip_personal: bool,
    pub testing: bool,
    pub no_extra_tests: bool,
    pub auto_create_container: Option<bool>,
    pub no_cached_chroot: bool,
    pub save_chroot: bool,
    pub update_type: Option<String>,
    pub external_nodes: Option<String>,
}

pub fn run(config: &AbfConfig, options: BuildOptions) -> Result<(), Error> {
    let chosen = [
        options.branch.is_some(),
        options.tag.is_some(),
        options.commit.is_some(),
    ]
    .iter()
    .filter(|v| **v)
    .count();
    if chosen > 1 {
        return Err(Error::Config(
            "specify only one of --branch, --tag or --commit".to_string(),
        ));
    }
    if options.project.is_some() && chosen == 0 {
        return Err(Error::Config(
            "a project name requires -b, -t or -c".to_string(),
        ));
    }

    let client = ApiClient::new(config.clone())?;
    let (owner, name) = resolve_project_name(config, options.project.as_deref())?;

    let params = [("name", name.clone()), ("owner", owner.clone())];
    let id_json = client.get_json("/api/v1/projects/get_id.json", &params)?;
    let project_id = id_json
        .get("project")
        .and_then(|p| p.get("id"))
        .and_then(Value::as_i64)
        .ok_or_else(|| Error::Api("cannot resolve project id".to_string()))?;
    let project_json = client.get_json(&format!("/api/v1/projects/{}.json", project_id), &[])?;
    let project = project_json
        .get("project")
        .ok_or_else(|| Error::Api("response has no 'project'".to_string()))?;
    let repositories = project
        .get("repositories")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();

    let branch = options
        .branch
        .clone()
        .or_else(|| options.tag.clone())
        .or_else(current_branch)
        .unwrap_or_default();

    let save_to = resolve_save_to(
        &repositories,
        options.save_to_repository.as_deref(),
        &branch,
        config,
    )?;
    let build_repos = resolve_build_repos(
        &client,
        &repositories,
        &save_to,
        &options.repositories,
        config,
    )?;
    let arches = resolve_arches(&client, &options.arches, &save_to)?;

    let publish = options
        .auto_publish_status
        .clone()
        .unwrap_or_else(|| config.default_publish_status.clone());
    let update_type = options
        .update_type
        .clone()
        .unwrap_or_else(|| "security".to_string());
    let external_nodes = options
        .external_nodes
        .clone()
        .unwrap_or_else(|| "none".to_string());

    let mut body = json!({
        "project_id": project_id,
        "commit_hash": options.commit,
        "update_type": update_type,
        "save_to_repository_id": save_to.get("id"),
        "build_for_platform_id": Value::Null,
        "auto_publish_status": publish,
        "project_version": if branch.is_empty() { Value::Null } else { json!(branch) },
        "auto_create_container": options.auto_create_container.unwrap_or(true),
        "use_cached_chroot": !options.no_cached_chroot,
        "save_buildroot": options.save_chroot,
        "arch_id": Value::Null,
        "include_repos": [],
        "extra_repositories": [],
        "extra_build_lists": options.build_lists,
        "include_testing_subrepository": options.testing,
        "use_extra_tests": !options.no_extra_tests,
    });
    if external_nodes != "none" {
        body["external_nodes"] = json!(external_nodes);
    }
    if !options.skip_personal {
        let platform_name = save_to
            .get("platform")
            .and_then(|p| p.get("name"))
            .and_then(Value::as_str)
            .unwrap_or("");
        if platform_name.contains("_personal") {
            let id = save_to.get("id").cloned().unwrap_or(Value::Null);
            body["extra_repositories"] = json!([id]);
        }
    }

    let mut ids = Vec::new();
    let platforms = group_by_platform(&build_repos);
    for (platform_id, repo_ids) in platforms {
        body["build_for_platform_id"] = json!(platform_id);
        body["include_repos"] = json!(repo_ids);
        for arch in &arches {
            body["arch_id"] = json!(arch);
            let result =
                client.post_json("/api/v1/build_lists.json", &json!({ "build_list": body }))?;
            let id = result
                .get("build_list")
                .and_then(|b| b.get("id"))
                .and_then(Value::as_i64)
                .unwrap_or(-1);
            println!("Build task id: {}", id);
            ids.push(id);
        }
    }

    save_last_build_ids(&format!("{}/{}", owner, name), &ids)?;
    Ok(())
}

fn resolve_project_name(config: &AbfConfig, name: Option<&str>) -> Result<(String, String), Error> {
    match name {
        Some(name) => {
            let parts: Vec<&str> = name.trim_end_matches('/').split('/').collect();
            match parts.len() {
                1 => Ok((config.default_group.clone(), parts[0].to_string())),
                2 => Ok((parts[0].to_string(), parts[1].to_string())),
                _ => Err(Error::Config("project format: [owner/]project".to_string())),
            }
        }
        None => {
            let cwd = std::env::current_dir()?;
            let url = git_output(&["remote", "get-url", "origin"], &cwd)
                .map_err(|_| Error::Config("not in a git project; specify -p".to_string()))?;
            let re = Regex::new(r"[:/]([^/]+)/([^/]+?)(?:\.git)?$")?;
            let caps = re
                .captures(&url)
                .ok_or_else(|| Error::Git(format!("cannot parse project from {}", url)))?;
            Ok((caps[1].to_string(), caps[2].to_string()))
        }
    }
}

fn current_branch() -> Option<String> {
    let cwd = std::env::current_dir().ok()?;
    git_output(&["rev-parse", "--abbrev-ref", "HEAD"], &cwd).ok()
}

fn split_repo(value: &str, default_platform: &str) -> (String, String) {
    match value
        .trim_end_matches('/')
        .split('/')
        .collect::<Vec<_>>()
        .len()
    {
        2 => {
            let parts: Vec<&str> = value.trim_end_matches('/').split('/').collect();
            (parts[0].to_string(), parts[1].to_string())
        }
        _ => (
            default_platform.to_string(),
            value.trim_end_matches('/').to_string(),
        ),
    }
}

fn repo_id<'a>(repos: &'a [Value], platform: &str, name: &str) -> Option<&'a Value> {
    repos.iter().find(|repo| {
        let pl = repo
            .get("platform")
            .and_then(|p| p.get("name"))
            .and_then(Value::as_str)
            .unwrap_or("");
        let rn = repo.get("name").and_then(Value::as_str).unwrap_or("");
        pl == platform && rn == name
    })
}

fn resolve_save_to(
    repos: &[Value],
    specified: Option<&str>,
    branch: &str,
    config: &AbfConfig,
) -> Result<Value, Error> {
    if let Some(value) = specified {
        let (platform, name) = split_repo(value, &config.default_build_platform);
        return repo_id(repos, &platform, &name).cloned().ok_or_else(|| {
            Error::Config(format!(
                "save-to repository {}/{} not found",
                platform, name
            ))
        });
    }
    let alias = match branch {
        "master" => "cooker",
        "rosa2023.1" => "rosa13",
        "rosa2014.1" => "current",
        other => other,
    };
    repos
        .iter()
        .find(|repo| {
            repo.get("platform")
                .and_then(|p| p.get("name"))
                .and_then(Value::as_str)
                == Some(alias)
        })
        .cloned()
        .ok_or_else(|| Error::Config("cannot resolve save-to repository; use -s".to_string()))
}

fn resolve_build_repos(
    client: &ApiClient,
    project_repos: &[Value],
    save_to: &Value,
    specified: &[String],
    config: &AbfConfig,
) -> Result<Vec<Value>, Error> {
    if !specified.is_empty() {
        let json = client.get_json("/api/v1/platforms/platforms_for_build.json", &[])?;
        let platforms = json
            .get("platforms")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let mut out = Vec::new();
        for item in specified {
            let (platform, name) = split_repo(item, &config.default_build_platform);
            let plat = platforms
                .iter()
                .find(|p| p.get("name").and_then(Value::as_str) == Some(platform.as_str()))
                .ok_or_else(|| Error::Config(format!("platform {} not found", platform)))?;
            let repo = plat
                .get("repositories")
                .and_then(Value::as_array)
                .and_then(|repos| {
                    repos
                        .iter()
                        .find(|r| r.get("name").and_then(Value::as_str) == Some(name.as_str()))
                })
                .cloned()
                .ok_or_else(|| {
                    Error::Config(format!("repository {}/{} not found", platform, name))
                })?;
            out.push(repo);
        }
        return Ok(out);
    }

    let platform_name = save_to
        .get("platform")
        .and_then(|p| p.get("name"))
        .and_then(Value::as_str)
        .unwrap_or("");
    let save_name = save_to.get("name").and_then(Value::as_str).unwrap_or("");
    let out: Vec<Value> = project_repos
        .iter()
        .filter(|repo| {
            let pl = repo
                .get("platform")
                .and_then(|p| p.get("name"))
                .and_then(Value::as_str)
                .unwrap_or("");
            let rn = repo.get("name").and_then(Value::as_str).unwrap_or("");
            pl == platform_name && (rn == "main" || rn == save_name)
        })
        .cloned()
        .collect();
    if out.is_empty() {
        Err(Error::Config(
            "no build repositories resolved; use -r".to_string(),
        ))
    } else {
        Ok(out)
    }
}

fn group_by_platform(repos: &[Value]) -> Vec<(i64, Vec<i64>)> {
    let mut groups: Vec<(i64, Vec<i64>)> = Vec::new();
    for repo in repos {
        let platform_id = repo
            .get("platform")
            .and_then(|p| p.get("id"))
            .and_then(Value::as_i64)
            .unwrap_or(0);
        let repo_id = repo.get("id").and_then(Value::as_i64).unwrap_or(0);
        if let Some(group) = groups.iter_mut().find(|(id, _)| *id == platform_id) {
            group.1.push(repo_id);
        } else {
            groups.push((platform_id, vec![repo_id]));
        }
    }
    groups
}

fn resolve_arches(
    client: &ApiClient,
    requested: &[String],
    save_to: &Value,
) -> Result<Vec<i64>, Error> {
    let json = client.get_json("/api/v1/arches.json", &[])?;
    let arches = json
        .get("architectures")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let id_by_name = |name: &str| -> Option<i64> {
        arches
            .iter()
            .find(|a| a.get("name").and_then(Value::as_str) == Some(name))
            .and_then(|a| a.get("id").and_then(Value::as_i64))
    };

    let names: Vec<String> = if requested.is_empty() {
        let repo_name = format!(
            "{}/{}",
            save_to
                .get("platform")
                .and_then(|p| p.get("name"))
                .and_then(Value::as_str)
                .unwrap_or(""),
            save_to.get("name").and_then(Value::as_str).unwrap_or("")
        );
        let mut names = vec!["x86_64", "aarch64"];
        if repo_name.contains("rosa2019.0") || repo_name.contains("rosa2016.1") {
            names = vec!["x86_64", "i586"];
        }
        if repo_name.contains("rosa2019.05") {
            names = vec!["x86_64", "i686"];
        }
        if repo_name.contains("rosa2021.1") || repo_name.contains("rosa2021.15") {
            names = vec!["x86_64", "aarch64", "i686"];
        }
        if repo_name.contains("rosa2023.1") || repo_name.contains("rosa13") {
            names = vec!["x86_64", "aarch64", "i686", "riscv64", "loongarch64"];
        }
        if repo_name.contains("openmandriva") || repo_name.contains("4.2") {
            names = vec!["x86_64", "znver1", "aarch64"];
        }
        if repo_name.contains("cooker") || repo_name.contains("rolling") {
            names = vec!["x86_64", "znver1", "aarch64"];
        }
        names.iter().map(|s| s.to_string()).collect()
    } else {
        requested.to_vec()
    };

    let mut ids = Vec::new();
    for name in names {
        match id_by_name(&name) {
            Some(id) => ids.push(id),
            None if !requested.is_empty() => {
                return Err(Error::Config(format!("invalid architecture: {}", name)))
            }
            None => {}
        }
    }
    if ids.is_empty() {
        return Err(Error::Config("no architectures resolved".to_string()));
    }
    Ok(ids)
}

fn save_last_build_ids(project: &str, ids: &[i64]) -> Result<(), Error> {
    let path = AbfConfig::projects_path()?;
    let mut sections = if path.exists() {
        read_ini(&path)?
    } else {
        Default::default()
    };
    let joined = ids.iter().map(i64::to_string).collect::<Vec<_>>().join(",");
    for name in ["main", project] {
        sections
            .entry(name.to_string())
            .or_default()
            .insert("last_build_ids".to_string(), joined.clone());
    }
    let mut text = String::new();
    let mut names: Vec<&String> = sections.keys().collect();
    names.sort();
    for name in names {
        text.push_str(&format!("[{}]\n", name));
        let section = &sections[name];
        let mut keys: Vec<&String> = section.keys().collect();
        keys.sort();
        for key in keys {
            text.push_str(&format!("{} = {}\n", key, section[key]));
        }
        text.push('\n');
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, text)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_repository_name() {
        assert_eq!(
            split_repo("cooker/main", "rosa2014.1"),
            ("cooker".into(), "main".into())
        );
        assert_eq!(
            split_repo("main", "rosa2014.1"),
            ("rosa2014.1".into(), "main".into())
        );
    }

    #[test]
    fn groups_repositories_by_platform() {
        let repos = vec![
            json!({"id": 1, "platform": {"id": 10}}),
            json!({"id": 2, "platform": {"id": 10}}),
            json!({"id": 3, "platform": {"id": 20}}),
        ];
        assert_eq!(
            group_by_platform(&repos),
            vec![(10, vec![1, 2]), (20, vec![3])]
        );
    }
}
