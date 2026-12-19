use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Pair {
    pub key: String,
    pub value: String,
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub default_value: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    #[serde(default)]
    pub secret: bool,
    #[serde(default)]
    pub file: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Auth {
    pub kind: String,
    pub token: String,
    pub username: String,
    pub password: String,
    pub key: String,
    pub value: String,
    pub location: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScriptStep {
    pub id: String,
    pub name: String,
    pub source: String,
    pub enabled: bool,
    #[serde(default = "javascript")]
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action: Option<Action>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Action {
    pub target_id: String,
    pub delay_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub poll: Option<Poll>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Poll {
    pub interval_ms: u64,
    pub timeout: u64,
    pub total_timeout: u64,
    pub retries: u64,
    pub match_task: bool,
    pub task_variable: String,
    pub task_path: String,
    pub mode: String,
    pub success: Condition,
    pub failure: Condition,
    pub pending: Condition,
    pub message_path: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Condition {
    pub path: String,
    pub operator: String,
    pub value: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiRequest {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_request_id: Option<String>,
    pub id: String,
    pub name: String,
    pub folder: String,
    pub method: String,
    pub url: String,
    pub description: String,
    pub query: Vec<Pair>,
    pub headers: Vec<Pair>,
    pub body_kind: String,
    pub body: String,
    pub form: Vec<Pair>,
    pub auth: Auth,
    pub timeout: u64,
    pub redirects: bool,
    #[serde(default)]
    pub pre_script: String,
    #[serde(default)]
    pub post_script: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pre_scripts: Option<Vec<ScriptStep>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub post_scripts: Option<Vec<ScriptStep>>,
    #[serde(default)]
    pub scripts_enabled: bool,
    #[serde(default = "javascript")]
    pub pre_script_kind: String,
    #[serde(default = "javascript")]
    pub post_script_kind: String,
    #[serde(default)]
    pub script_directory: String,
}

fn javascript() -> String {
    "javascript".into()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Environment {
    pub id: String,
    pub name: String,
    pub variables: Vec<Pair>,
    #[serde(default)]
    pub overrides: Vec<Pair>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Project {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct LibraryScript {
    pub id: String,
    pub name: String,
    pub source: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Workspace {
    pub version: u8,
    pub folders: Vec<String>,
    #[serde(default)]
    pub folder_names: std::collections::HashMap<String, String>,
    #[serde(default)]
    pub folder_parents: std::collections::HashMap<String, String>,
    pub requests: Vec<ApiRequest>,
    #[serde(default)]
    pub script_library: Vec<LibraryScript>,
    pub globals: Vec<Pair>,
    pub environments: Vec<Environment>,
    pub active_environment: String,
    #[serde(default = "default_timeout")]
    pub default_timeout: u64,
    #[serde(default = "default_redirects")]
    pub default_redirects: bool,
}

fn default_timeout() -> u64 {
    30
}
fn default_redirects() -> bool {
    true
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ResponseData {
    #[serde(default, rename = "actualRequest")]
    pub actual_request: Option<ActualRequest>,
    pub id: String,
    pub status: u16,
    pub elapsed: u64,
    pub size: u64,
    pub headers: Vec<(String, String)>,
    pub preview: String,
    pub truncated: bool,
    pub binary: bool,
    #[serde(default)]
    pub scripts: Vec<ScriptReport>,
    #[serde(default, rename = "scriptVariables")]
    pub script_variables: Vec<Pair>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActualRequest {
    pub method: String,
    pub url: String,
    pub final_url: String,
    pub headers: Vec<(String, String)>,
    pub body: Option<String>,
    pub body_unavailable: bool,
    pub timeout: u64,
    pub redirects: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ScriptReport {
    pub phase: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub logs: Vec<String>,
    pub assertions: Vec<Assertion>,
    pub error: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Assertion {
    pub name: String,
    pub passed: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub id: String,
    pub created: String,
    pub request: ApiRequest,
    pub response: ResponseData,
    #[serde(default = "history_success")]
    pub outcome: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

fn history_success() -> String {
    "success".into()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Draft {
    pub id: String,
    pub request: ApiRequest,
}

pub fn sensitive(key: &str) -> bool {
    let normalized = key.to_lowercase().replace(['-', '_'], "");
    [
        "authorization",
        "proxyauthorization",
        "cookie",
        "setcookie",
        "token",
        "password",
        "secret",
        "apikey",
        "accesskey",
    ]
    .iter()
    .any(|part| normalized.contains(part))
}

pub fn visit_secrets(
    value: &mut serde_json::Value,
    action: &mut impl FnMut(&mut String) -> Result<(), String>,
) -> Result<(), String> {
    match value {
        serde_json::Value::Object(map) => {
            let pair_secret = map
                .get("secret")
                .and_then(|item| item.as_bool())
                .unwrap_or(false)
                || map
                    .get("key")
                    .and_then(|item| item.as_str())
                    .is_some_and(sensitive);
            let auth = map.contains_key("kind") && map.contains_key("token");
            for (key, item) in map {
                if key == "headers" {
                    if let Some(headers) = item.as_array_mut() {
                        for header in headers {
                            if let Some(parts) = header.as_array_mut() {
                                if parts.len() == 2
                                    && parts[0].as_str().is_some_and(sensitive)
                                    && parts[1].is_string()
                                {
                                    let mut text = parts[1].as_str().unwrap_or_default().to_owned();
                                    action(&mut text)?;
                                    parts[1] = serde_json::Value::String(text);
                                }
                            }
                        }
                    }
                }
                if (pair_secret && key == "value")
                    || (auth && ["token", "password", "value"].contains(&key.as_str()))
                {
                    if let Some(text) = item.as_str() {
                        let mut owned = text.to_owned();
                        action(&mut owned)?;
                        *item = serde_json::Value::String(owned);
                    }
                } else {
                    visit_secrets(item, action)?;
                }
            }
        }
        serde_json::Value::Array(items) => {
            for item in items {
                visit_secrets(item, action)?;
            }
        }
        _ => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pair_metadata_round_trips_and_legacy_pairs_default_empty() {
        let pair: Pair = serde_json::from_value(serde_json::json!({
            "key": "page",
            "value": "1",
            "enabled": true,
            "name": "页码",
            "defaultValue": "1",
            "description": "从第一页开始"
        }))
        .unwrap();
        assert_eq!(pair.name, "页码");
        assert_eq!(pair.default_value, "1");
        assert_eq!(pair.description, "从第一页开始");
        let legacy: Pair = serde_json::from_value(serde_json::json!({
            "key": "q",
            "value": "",
            "enabled": true
        }))
        .unwrap();
        assert!(legacy.name.is_empty() && legacy.default_value.is_empty() && legacy.description.is_empty());
    }

    #[test]
    fn export_redacts_credentials_and_preserves_normal_fields() {
        let mut data = serde_json::json!({"headers":[{"key":"Authorization","value":"Bearer secret"},{"key":"Accept","value":"application/json"}],"auth":{"kind":"basic","token":"","password":"secret","username":"user","value":""}});
        visit_secrets(&mut data, &mut |text| {
            text.clear();
            Ok(())
        })
        .unwrap();
        assert_eq!(data["headers"][0]["value"], "");
        assert_eq!(data["headers"][1]["value"], "application/json");
        assert_eq!(data["auth"]["password"], "");
        assert_eq!(data["auth"]["username"], "user");
    }

    #[test]
    fn response_cookie_headers_use_the_secret_store() {
        let mut data = serde_json::json!({"headers":[["set-cookie", "session=secret"], ["content-type", "text/plain"]]});
        visit_secrets(&mut data, &mut |text| {
            *text = "redacted".into();
            Ok(())
        })
        .unwrap();
        assert_eq!(data["headers"][0][1], "redacted");
        assert_eq!(data["headers"][1][1], "text/plain");
    }
}
