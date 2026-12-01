//! Разрешение имен проектов и владельцев через ABF API.

use crate::api::client::ApiClient;
use crate::config::AbfConfig;
use crate::error::Error;
use regex::Regex;
use serde_json::Value;

/// `[owner/]project` → `(owner, project)`.
pub fn split_name(config: &AbfConfig, name: Option<&str>) -> Result<(String, String), Error> {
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
            let url = crate::git::git_output(&["remote", "get-url", "origin"], &cwd)
                .map_err(|_| Error::Config("not in a git project; specify -p".to_string()))?;
            let re = Regex::new(r"[:/]([^/]+)/([^/]+?)(?:\.git)?$")?;
            let caps = re
                .captures(&url)
                .ok_or_else(|| Error::Git(format!("cannot parse project from {}", url)))?;
            Ok((caps[1].to_string(), caps[2].to_string()))
        }
    }
}

/// Найти id проекта по имени (GET /api/v1/projects/get_id.json).
pub fn resolve_id(
    client: &ApiClient,
    config: &AbfConfig,
    name: Option<&str>,
) -> Result<i64, Error> {
    let (owner, project) = split_name(config, name)?;
    let params = [("name", project), ("owner", owner)];
    let json = client.get_json("/api/v1/projects/get_id.json", &params)?;
    json.get("project")
        .and_then(|p| p.get("id"))
        .and_then(Value::as_i64)
        .ok_or_else(|| Error::Api("cannot resolve project id".to_string()))
}

/// Загрузить проект целиком (GET /api/v1/projects/<id>.json).
pub fn load(client: &ApiClient, id: i64) -> Result<Value, Error> {
    let json = client.get_json(&format!("/api/v1/projects/{}.json", id), &[])?;
    json.get("project")
        .cloned()
        .ok_or_else(|| Error::Api("response has no 'project'".to_string()))
}

/// Найти владельца по имени: сначала группу, затем пользователя.
/// Возвращает (id, "Group" | "User").
pub fn resolve_owner(client: &ApiClient, name: &str) -> Result<(i64, &'static str), Error> {
    for kind in ["groups", "users"] {
        let params = [
            ("type", kind.to_string()),
            ("query", name.to_string()),
            ("per_page", "100".to_string()),
        ];
        let json = client.get_json("/api/v1/search.json", &params)?;
        if let Some(items) = json
            .get("results")
            .and_then(|r| r.get(kind))
            .and_then(Value::as_array)
        {
            if let Some(id) = items
                .first()
                .and_then(|item| item.get("id"))
                .and_then(Value::as_i64)
            {
                let owner_type = if kind == "groups" { "Group" } else { "User" };
                return Ok((id, owner_type));
            }
        }
    }
    Err(Error::Config(format!("incorrect owner data: {}", name)))
}
