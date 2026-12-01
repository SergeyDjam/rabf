//! `rabf search TYPE QUERY` — поиск по ABF.

use crate::api::ApiClient;
use crate::config::AbfConfig;
use crate::error::Error;
use serde_json::Value;

pub fn run(config: &AbfConfig, kind: &str, query: &str) -> Result<(), Error> {
    let client = ApiClient::new(config.clone())?;
    let params = [
        ("type", kind.to_string()),
        ("query", query.to_string()),
        ("per_page", "100".to_string()),
    ];
    let json = client.get_json("/api/v1/search.json", &params)?;
    let items = json
        .get("results")
        .and_then(|r| r.get(kind))
        .and_then(Value::as_array)
        .ok_or_else(|| Error::Api(format!("no '{}' in search results", kind)))?;
    for item in items {
        println!("{}", display(item));
    }
    Ok(())
}

fn display(item: &Value) -> String {
    if let Some(fullname) = item.get("fullname").and_then(Value::as_str) {
        return fullname.to_string();
    }
    if let Some(uname) = item.get("uname").and_then(Value::as_str) {
        return uname.to_string();
    }
    if let Some(name) = item.get("name").and_then(Value::as_str) {
        return name.to_string();
    }
    item.to_string()
}
