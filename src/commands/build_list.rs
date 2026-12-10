//! `rabf build-list` — список заданий сборки с фильтрами (см. build_lists.md).

use crate::api::{project, ApiClient};
use crate::commands::status::short_line;
use crate::config::AbfConfig;
use crate::error::Error;
use serde_json::Value;

pub struct BuildListOptions {
    pub project: Option<String>,
    pub page: u32,
    pub per_page: u32,
    pub filters: Vec<String>,
}

pub fn run(config: &AbfConfig, options: BuildListOptions) -> Result<(), Error> {
    let client = ApiClient::new(config.clone())?;
    let path = match options.project.as_deref() {
        Some(name) => {
            let id = project::resolve_id(&client, config, Some(name))?;
            format!("/api/v1/projects/{}/build_lists.json", id)
        }
        None => "/api/v1/build_lists.json".to_string(),
    };

    let mut params = vec![
        ("page".to_string(), options.page.to_string()),
        (
            "per_page".to_string(),
            options.per_page.clamp(1, 100).to_string(),
        ),
    ];
    for filter in &options.filters {
        if let Some((key, value)) = parse_filter(filter) {
            params.push((key, value));
        } else {
            return Err(Error::Config(format!(
                "invalid filter '{}', expected name=value",
                filter
            )));
        }
    }
    let borrowed: Vec<(&str, String)> = params
        .iter()
        .map(|(key, value)| (key.as_str(), value.clone()))
        .collect();

    let json = client.get_json(&path, &borrowed)?;
    let items = json
        .get("build_lists")
        .and_then(Value::as_array)
        .ok_or_else(|| Error::Api("response has no 'build_lists'".to_string()))?;
    for item in items {
        println!("{}", short_line(item));
    }
    Ok(())
}

fn parse_filter(filter: &str) -> Option<(String, String)> {
    let (key, value) = filter.split_once('=')?;
    let key = key.trim();
    let value = value.trim();
    if key.is_empty() || value.is_empty() {
        return None;
    }
    Some((format!("filter[{}]", key), value.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_server_side_filters() {
        assert_eq!(
            parse_filter("status=6000"),
            Some(("filter[status]".to_string(), "6000".to_string()))
        );
        assert_eq!(parse_filter("broken"), None);
    }
}
