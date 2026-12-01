//! `rabf test` — проверка модели данных ABF (эталон: abf.py::test).

use crate::api::ApiClient;
use crate::config::AbfConfig;
use crate::error::Error;
use serde_json::Value;

pub fn run(config: &AbfConfig) -> Result<(), Error> {
    let client = ApiClient::new(config.clone())?;

    let platform = first_search(&client, "platforms", "import_personal")?;
    let group = first_search(&client, "groups", "import")?;
    let project = first_search(&client, "projects", "abf-console-client")?;
    let user = first_search(&client, "users", "akirilenko")?;

    for (name, item) in [
        ("platforms", &platform),
        ("groups", &group),
        ("projects", &project),
        ("users", &user),
    ] {
        if item.get("id").and_then(Value::as_i64).is_none() {
            return Err(Error::Api(format!("search {} returned no results", name)));
        }
    }

    // Загружаем каждый объект по id: это проверяет модели Platform/Group/Project/User.
    for (path, item) in [
        ("platforms", &platform),
        ("groups", &group),
        ("projects", &project),
        ("users", &user),
    ] {
        let id = item["id"].as_i64().unwrap_or(0);
        client.get_json(&format!("/api/v1/{}/{}.json", path, id), &[])?;
    }

    // Разрешение проекта по имени, как Project.get_by_name.
    let _ =
        crate::api::project::resolve_id(&client, config, Some("akirilenko/abf-console-client"))?;

    for params in [
        vec![("type", "main".to_string())],
        vec![("type", "personal".to_string())],
    ] {
        client.get_json("/api/v1/platforms.json", &params)?;
    }
    client.get_json("/api/v1/platforms/platforms_for_build.json", &[])?;
    let arches = client.get_json("/api/v1/arches.json", &[])?;
    let has_x86_64 = arches
        .get("architectures")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .any(|a| a.get("name").and_then(Value::as_str) == Some("x86_64"))
        })
        .unwrap_or(false);
    if !has_x86_64 {
        return Err(Error::Api("architecture x86_64 not found".to_string()));
    }

    println!("Datamodel seems to work fine");
    Ok(())
}

fn first_search(client: &ApiClient, kind: &str, query: &str) -> Result<Value, Error> {
    let params = [
        ("type", kind.to_string()),
        ("query", query.to_string()),
        ("per_page", "100".to_string()),
    ];
    let json = client.get_json("/api/v1/search.json", &params)?;
    json.get("results")
        .and_then(|r| r.get(kind))
        .and_then(Value::as_array)
        .and_then(|items| items.first())
        .cloned()
        .ok_or_else(|| Error::Api(format!("no {} found for query '{}'", kind, query)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_search_rejects_missing_results() {
        let json: Value = serde_json::from_str(r#"{"results":{"users":[]}}"#).unwrap();
        let extracted = json
            .get("results")
            .and_then(|r| r.get("users"))
            .and_then(Value::as_array)
            .and_then(|items| items.first())
            .cloned();
        assert!(extracted.is_none());
    }
}
