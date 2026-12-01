//! `rabf pullrequest FROM TO TITLE BODY` — отправка pull request'а.

use crate::api::{project, ApiClient};
use crate::config::AbfConfig;
use crate::error::Error;
use serde_json::json;

pub fn run(
    config: &AbfConfig,
    from_ref: &str,
    to_ref: &str,
    title: &str,
    body: &str,
    project_name: Option<&str>,
    dest: Option<&str>,
) -> Result<(), Error> {
    let client = ApiClient::new(config.clone())?;
    let source_id = project::resolve_id(&client, config, project_name)?;
    let dest_id = match dest {
        Some(dest) => project::resolve_id(&client, config, Some(dest))?,
        None => source_id,
    };
    let payload = payload(source_id, from_ref, to_ref, title, body);
    client.post_json(
        &format!("/api/v1/projects/{}/pull_requests.json", dest_id),
        &payload,
    )?;
    println!("Pull request from {} to {} has been sent", from_ref, to_ref);
    Ok(())
}

fn payload(
    source_id: i64,
    from_ref: &str,
    to_ref: &str,
    title: &str,
    body: &str,
) -> serde_json::Value {
    json!({
        "pull_request": {
            "from_project_id": source_id,
            "title": title,
            "body": body,
            "to_ref": to_ref,
            "from_ref": from_ref
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn payload_has_all_fields() {
        let value = payload(7, "master", "cooker", "title", "body");
        let pr = &value["pull_request"];
        assert_eq!(pr["from_project_id"], 7);
        assert_eq!(pr["from_ref"], "master");
        assert_eq!(pr["to_ref"], "cooker");
        assert_eq!(pr["title"], "title");
        assert_eq!(pr["body"], "body");
    }
}
