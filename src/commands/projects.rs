//! Операции с проектами: destroy, add/remove repository, create, fork, alias, update.

use crate::api::{project, ApiClient};
use crate::config::AbfConfig;
use crate::error::Error;
use serde_json::{json, Value};

pub fn destroy(config: &AbfConfig, project_name: &str) -> Result<(), Error> {
    let client = ApiClient::new(config.clone())?;
    let id = project::resolve_id(&client, config, Some(project_name))?;
    client.delete_json(
        &format!("/api/v1/projects/{}.json", id),
        &json!({ "id": id }),
    )?;
    println!("Project {} destroyed", project_name);
    Ok(())
}

pub fn add_to_repository(
    config: &AbfConfig,
    repository: &str,
    project_name: Option<&str>,
) -> Result<(), Error> {
    change_repository(config, repository, project_name, true)
}

pub fn remove_from_repository(
    config: &AbfConfig,
    repository: &str,
    project_name: Option<&str>,
) -> Result<(), Error> {
    change_repository(config, repository, project_name, false)
}

fn change_repository(
    config: &AbfConfig,
    repository: &str,
    project_name: Option<&str>,
    add: bool,
) -> Result<(), Error> {
    let client = ApiClient::new(config.clone())?;
    let repo_id = resolve_repo_id(&client, repository, &config.default_build_platform)?;
    let project_id = project::resolve_id(&client, config, project_name)?;
    let body = json!({ "project_id": project_id });
    let path = repository_path(repo_id, add);
    if add {
        client.put_json(&path, &body)?;
    } else {
        client.delete_json(&path, &body)?;
    }
    println!(
        "Project {} {} repository {}",
        project_id,
        if add { "added to" } else { "removed from" },
        repo_id
    );
    Ok(())
}

fn resolve_repo_id(client: &ApiClient, value: &str, default_platform: &str) -> Result<i64, Error> {
    let (platform, name) = match value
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
    };

    let params = [
        ("type", "platforms".to_string()),
        ("query", platform.clone()),
        ("per_page", "100".to_string()),
    ];
    let json = client.get_json("/api/v1/search.json", &params)?;
    let platforms = json
        .get("results")
        .and_then(|r| r.get("platforms"))
        .and_then(Value::as_array)
        .ok_or_else(|| Error::Config(format!("platform {} not found", platform)))?;
    let platform_obj = platforms
        .iter()
        .find(|p| p.get("name").and_then(Value::as_str) == Some(platform.as_str()))
        .ok_or_else(|| Error::Config(format!("platform {} not found", platform)))?;
    let id = platform_obj
        .get("id")
        .and_then(Value::as_i64)
        .ok_or_else(|| Error::Api("platform has no id".to_string()))?;
    let detail = client.get_json(&format!("/api/v1/platforms/{}.json", id), &[])?;
    let repos = detail
        .get("platform")
        .and_then(|p| p.get("repositories"))
        .and_then(Value::as_array)
        .ok_or_else(|| Error::Api("platform has no repositories".to_string()))?;
    repos
        .iter()
        .find(|r| r.get("name").and_then(Value::as_str) == Some(name.as_str()))
        .and_then(|r| r.get("id"))
        .and_then(Value::as_i64)
        .ok_or_else(|| Error::Config(format!("repository {}/{} not found", platform, name)))
}

pub struct CreateOptions {
    pub name: String,
    pub owner: Option<String>,
    pub description: Option<String>,
    pub visibility: String,
}

pub fn create_empty(config: &AbfConfig, options: CreateOptions) -> Result<(), Error> {
    let client = ApiClient::new(config.clone())?;
    let owner = options
        .owner
        .unwrap_or_else(|| config.default_group.clone());
    let (owner_id, owner_type) = project::resolve_owner(&client, &owner)?;
    let visibility = if options.visibility == "public" {
        "open"
    } else {
        "hidden"
    };
    let body = json!({
        "project": {
            "name": options.name,
            "owner_id": owner_id,
            "owner_type": owner_type,
            "visibility": visibility,
            "description": options.description.unwrap_or_default(),
            "is_package": "true",
            "default_branch": "master",
            "has_issues": "true",
            "has_wiki": "false"
        }
    });
    client.post_json("/api/v1/projects.json", &body)?;
    println!("Project created");
    Ok(())
}

/// Отдельная команда `proj_alias` (эталон: abf.py::alias_project).
pub fn proj_alias(config: &AbfConfig, source: &str, target: Option<String>) -> Result<(), Error> {
    fork(
        config,
        ForkOptions {
            source: source.to_string(),
            target,
            alias: true,
        },
    )
}

pub struct ForkOptions {
    pub source: String,
    pub target: Option<String>,
    pub alias: bool,
}

pub fn fork(config: &AbfConfig, options: ForkOptions) -> Result<(), Error> {
    let client = ApiClient::new(config.clone())?;
    let source_id = project::resolve_id(&client, config, Some(&options.source))?;
    let (owner, name) = match options.target {
        Some(target) => project::split_name(config, Some(&target))?,
        None => (config.default_group.clone(), {
            let proj = project::load(&client, source_id)?;
            proj.get("name")
                .and_then(Value::as_str)
                .unwrap_or(&options.source)
                .to_string()
        }),
    };
    let group_id = match project::resolve_owner(&client, &owner) {
        Ok((id, _)) => id,
        Err(_) => {
            println!("No group named '{}', will use personal platform", owner);
            0
        }
    };
    let mut body = json!({ "fork_name": name });
    if group_id > 0 {
        body["group_id"] = json!(group_id);
    }
    let endpoint = if options.alias { "alias" } else { "fork" };
    client.post_json(
        &format!("/api/v1/projects/{}/{}.json", source_id, endpoint),
        &body,
    )?;
    println!(
        "Project {} successful",
        if options.alias { "alias" } else { "fork" }
    );
    Ok(())
}

#[derive(Default)]
pub struct UpdateOptions {
    pub project: Option<String>,
    pub name: Option<String>,
    pub desc: Option<String>,
    pub visibility: Option<String>,
    pub is_pkg: Option<String>,
    pub maintainer: Option<String>,
    pub branch: Option<String>,
    pub issues: Option<String>,
    pub wiki: Option<String>,
    pub biarch: Option<String>,
}

pub fn update(config: &AbfConfig, options: UpdateOptions) -> Result<(), Error> {
    let client = ApiClient::new(config.clone())?;
    let id = project::resolve_id(&client, config, options.project.as_deref())?;
    let proj = project::load(&client, id)?;
    let get = |key: &str| proj.get(key).cloned().unwrap_or(Value::Null);
    let bool_or = |value: &Option<String>, current: &Value| -> Value {
        match value {
            Some(v) => json!(parse_bool(v)),
            None => current.clone(),
        }
    };

    let maintainer_id = match &options.maintainer {
        Some(login) => {
            let json = client.get_json(&format!("/api/v1/users/{}.json", login), &[])?;
            json.get("user")
                .and_then(|u| u.get("id"))
                .and_then(Value::as_i64)
                .unwrap_or(0)
        }
        None => proj
            .get("maintainer")
            .and_then(|m| m.get("id"))
            .and_then(Value::as_i64)
            .unwrap_or(0),
    };

    let body = json!({
        "project": {
            "id": id,
            "name": options.name.clone().unwrap_or_else(|| text(&get("name"))),
            "description": options.desc.clone().unwrap_or_else(|| text(&get("description"))),
            "visibility": options.visibility.clone().unwrap_or_else(|| text(&get("visibility"))),
            "is_package": bool_or(&options.is_pkg, &get("is_package")),
            "default_branch": options.branch.clone().unwrap_or_else(|| text(&get("default_branch"))),
            "has_issues": bool_or(&options.issues, &get("has_issues")),
            "has_wiki": bool_or(&options.wiki, &get("has_wiki")),
            "publish_i686_into_x86_64": bool_or(&options.biarch, &get("publish_i686_into_x86_64")),
            "maintainer_id": maintainer_id
        }
    });
    client.put_json(&format!("/api/v1/projects/{}.json", id), &body)?;
    println!("Project updated");
    Ok(())
}

fn repository_path(repo_id: i64, add: bool) -> String {
    let action = if add { "add" } else { "remove" };
    format!("/api/v1/repositories/{}/{}_project.json", repo_id, action)
}

fn text(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        _ => value.to_string(),
    }
}

fn parse_bool(value: &str) -> bool {
    matches!(value.trim().to_lowercase().as_str(), "true" | "1" | "yes")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_boolean_strings() {
        assert!(parse_bool("true"));
        assert!(parse_bool(" YES "));
        assert!(!parse_bool("false"));
        assert!(!parse_bool("0"));
    }

    #[test]
    fn repository_endpoints_match_reference() {
        assert_eq!(
            repository_path(5, true),
            "/api/v1/repositories/5/add_project.json"
        );
        assert_eq!(
            repository_path(5, false),
            "/api/v1/repositories/5/remove_project.json"
        );
    }

    #[test]
    fn converts_json_to_plain_text() {
        assert_eq!(text(&json!("hello")), "hello");
        assert_eq!(text(&Value::Null), "");
    }
}
