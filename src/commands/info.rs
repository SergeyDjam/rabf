//! `rabf info TYPE [-f FILTER...] [-o OUTPUT...]` — списки платформ/репозиториев/проектов.

use crate::api::ApiClient;
use crate::config::AbfConfig;
use crate::error::Error;
use serde_json::Value;

pub struct InfoOptions {
    pub kind: String,
    pub filters: Vec<String>,
    pub outputs: Vec<String>,
}

pub fn run(config: &AbfConfig, options: InfoOptions) -> Result<(), Error> {
    let client = ApiClient::new(config.clone())?;
    let params = [("page", "1".to_string()), ("per_page", "100".to_string())];
    let path = format!("/api/v1/{}.json", options.kind);
    let json = client.get_json(&path, &params)?;
    let key = &options.kind;
    let items = json
        .get(key)
        .and_then(Value::as_array)
        .ok_or_else(|| Error::Api(format!("no '{}' in response", key)))?;

    let defaults = ["id", "name", "fullname", "description"];
    let outputs: Vec<String> = if options.outputs.is_empty() {
        defaults.iter().map(|s| s.to_string()).collect()
    } else {
        options.outputs.clone()
    };

    for item in items {
        if !matches_filters(item, &options.filters) {
            continue;
        }
        for field in &outputs {
            if let Some(value) = item.get(field.as_str()) {
                println!("{}:\t{}", field, json_value(value));
            }
        }
        println!();
    }
    Ok(())
}

fn matches_filters(item: &Value, filters: &[String]) -> bool {
    let text = item.to_string();
    filters.iter().all(|f| text.contains(f))
}

fn json_value(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        _ => value.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn filters_match_json_text() {
        let item = json!({"name": "hello", "id": 5});
        assert!(matches_filters(&item, &["hello".to_string()]));
        assert!(matches_filters(&item, &["5".to_string()]));
        assert!(!matches_filters(&item, &["world".to_string()]));
    }

    #[test]
    fn json_values_are_plain() {
        assert_eq!(json_value(&json!("x")), "x");
        assert_eq!(json_value(&Value::Null), "");
        assert_eq!(json_value(&json!(7)), "7");
    }
}
