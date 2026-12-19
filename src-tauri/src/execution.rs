use crate::{
    actions::{self, Flow, Progress},
    http,
    model::{ApiRequest, ResponseData, ScriptReport, ScriptStep, Workspace},
    scripts,
};
use std::path::Path;
use tokio_util::sync::CancellationToken;

pub async fn run_phase(
    phase: &str,
    step: ScriptStep,
    request: ApiRequest,
    variables: std::collections::HashMap<String, String>,
    response: Option<ResponseData>,
    cancel: CancellationToken,
    secret_keys: std::collections::HashSet<String>,
) -> Result<scripts::ScriptOutput, String> {
    if step.kind != "javascript" {
        return Err("仅支持 JavaScript 前后置脚本；旧 Shell 文本已保留，请修改后再启用".into());
    }
    let phase = phase.to_owned();
    tokio::task::spawn_blocking(move || {
        let mut output = scripts::run_with_secrets(
            &step.source,
            &phase,
            request,
            variables,
            response,
            cancel,
            &secret_keys,
        );
        output.report.name = Some(step.name);
        output
    })
    .await
    .map_err(|error| error.to_string())
}

fn selected_steps(request: &ApiRequest, pre: bool) -> Result<Vec<ScriptStep>, String> {
    if !request.scripts_enabled {
        return Ok(vec![]);
    }
    let (steps, source, kind) = if pre {
        (
            &request.pre_scripts,
            &request.pre_script,
            &request.pre_script_kind,
        )
    } else {
        (
            &request.post_scripts,
            &request.post_script,
            &request.post_script_kind,
        )
    };
    let steps = steps.clone().unwrap_or_else(|| {
        vec![ScriptStep {
            id: "legacy".into(),
            name: "原有脚本".into(),
            source: source.clone(),
            enabled: true,
            kind: kind.clone(),
            action: None,
        }]
    });
    if steps.len() > 20 {
        return Err("每阶段最多支持 20 个脚本".into());
    }
    let selected: Vec<_> = steps
        .into_iter()
        .filter(|step| {
            step.enabled && (step.kind != "javascript" || !step.source.trim().is_empty())
        })
        .collect();
    for step in &selected {
        if !matches!(step.kind.as_str(), "javascript" | "wait" | "call" | "poll") {
            return Err("仅支持 JavaScript 前后置脚本；请禁用或改写旧 Shell 脚本".into());
        }
        if step.source.len() > 64 * 1024 {
            return Err(format!("脚本「{}」超过 64 KiB", step.name));
        }
    }
    Ok(selected)
}

impl Flow<'_> {
    async fn run_step(
        &mut self,
        phase: &str,
        step: ScriptStep,
        workspace: &Workspace,
        request: &mut ApiRequest,
        main: Option<&ResponseData>,
    ) -> ScriptReport {
        let mut report = ScriptReport {
            phase: phase.into(),
            name: Some(step.name.clone()),
            ..Default::default()
        };
        if self.cancel.is_cancelled() {
            report.error = Some("已取消执行".into());
        } else if step.kind == "javascript" {
            match run_phase(
                phase,
                step,
                request.clone(),
                self.variables.clone(),
                self.latest.as_ref().or(main).cloned(),
                self.cancel.clone(),
                self.secrets.clone(),
            )
            .await
            {
                Ok(output) => {
                    *request = output.request;
                    self.variables = output.variables;
                    self.writes.extend(output.writes);
                    report = output.report;
                }
                Err(error) => report.error = Some(error),
            }
        } else if step.kind != "wait" && main.is_some_and(|data| !(200..300).contains(&data.status))
        {
            report.error = Some("主接口 HTTP 状态非 2xx，未调用子接口".into());
        } else {
            match self.action(phase, &step, workspace).await {
                Ok(summary) => report.logs.push(summary),
                Err(error) => report.error = Some(error),
            }
        }
        report
    }
}

pub async fn execute(
    request: ApiRequest,
    workspace: &Workspace,
    id: &str,
    cache: &Path,
    clients: &[reqwest::Client; 2],
    cancel: CancellationToken,
    progress: &(dyn Fn(Progress) + Sync),
) -> Result<ResponseData, String> {
    let mut secret_keys = std::collections::HashSet::new();
    for pair in workspace.globals.iter().chain(
        workspace
            .environments
            .iter()
            .filter(|environment| environment.id == workspace.active_environment)
            .flat_map(|environment| {
                environment
                    .variables
                    .iter()
                    .chain(environment.overrides.iter())
            }),
    ) {
        if pair.enabled && !pair.key.is_empty() {
            if (pair.secret && !pair.value.is_empty()) || crate::model::sensitive(&pair.key) {
                secret_keys.insert(pair.key.clone());
            } else {
                secret_keys.remove(&pair.key);
            }
        }
    }
    let mut effective = request.clone();
    let mut reports = vec![];
    let pre_steps = selected_steps(&request, true)?;
    let post_steps = selected_steps(&request, false)?;
    let mut flow = Flow {
        clients,
        progress,
        cancel: cancel.clone(),
        variables: http::variables(workspace),
        secrets: secret_keys,
        writes: Default::default(),
        latest: None,
    };
    for step in pre_steps
        .iter()
        .chain(&post_steps)
        .filter(|step| step.kind != "javascript")
    {
        actions::validate(step, &request, workspace)
            .map_err(|error| format!("操作「{}」配置无效，主请求未发送：{error}", step.name))?;
    }
    for step in pre_steps {
        let name = step.name.clone();
        let report = flow
            .run_step("pre", step, workspace, &mut effective, None)
            .await;
        if let Some(error) = report.error {
            return Err(format!("前置操作「{name}」失败，未发送主请求：{error}"));
        }
        if report.assertions.iter().any(|assertion| !assertion.passed) {
            return Err(format!("前置脚本「{name}」断言失败，未发送 HTTP 请求"));
        }
        reports.push(report);
    }
    flow.latest = None;
    let mut response = http::execute(
        &effective,
        &flow.variables,
        id,
        cache,
        &clients[usize::from(effective.redirects)],
        cancel.clone(),
    )
    .await?;
    if !post_steps.is_empty() {
        let before = flow.variables.clone();
        let mut completed = true;
        for step in post_steps {
            let report = flow
                .run_step("post", step, workspace, &mut effective, Some(&response))
                .await;
            completed = report.error.is_none() && report.assertions.iter().all(|item| item.passed);
            reports.push(report);
            if !completed {
                break;
            }
        }
        if completed && !cancel.is_cancelled() {
            response.script_variables = flow
                .variables
                .into_iter()
                .filter(|(key, value)| before.get(key) != Some(value))
                .map(|(key, value)| crate::model::Pair {
                    secret: flow.secrets.contains(&key) || crate::model::sensitive(&key),
                    key,
                    value,
                    enabled: true,
                    name: String::new(),
                    default_value: String::new(),
                    description: String::new(),
                    file: false,
                })
                .collect();
            response
                .script_variables
                .sort_by(|left, right| left.key.cmp(&right.key));
        }
    }
    response.scripts = reports;
    Ok(response)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpListener,
    };

    async fn execute(
        request: ApiRequest,
        workspace: &Workspace,
        id: &str,
        cache: &Path,
        client: &reqwest::Client,
        cancel: CancellationToken,
    ) -> Result<ResponseData, String> {
        super::execute(
            request,
            workspace,
            id,
            cache,
            &[client.clone(), client.clone()],
            cancel,
            &|_| {},
        )
        .await
    }

    fn request(url: String) -> ApiRequest {
        serde_json::from_value(serde_json::json!({"id":"test","name":"test","folder":"test","method":"GET","url":url,"description":"","query":[],"headers":[],"bodyKind":"none","body":"","form":[],"auth":{"kind":"none","token":"","username":"","password":"","key":"","value":"","location":"header"},"timeout":5,"redirects":false,"scriptsEnabled":true})).unwrap()
    }
    fn workspace() -> Workspace {
        serde_json::from_value(serde_json::json!({"version":1,"folders":[],"requests":[],"globals":[{"key":"scope","value":"global","enabled":true}],"environments":[{"id":"dev","name":"dev","variables":[{"key":"scope","value":"environment","enabled":true}],"overrides":[{"key":"scope","value":"personal","enabled":true}]}],"activeEnvironment":"dev"})).unwrap()
    }

    fn step(name: &str, source: &str, enabled: bool) -> ScriptStep {
        ScriptStep {
            id: name.into(),
            name: name.into(),
            source: source.into(),
            enabled,
            kind: "javascript".into(),
            action: None,
        }
    }

    #[test]
    fn lists_override_legacy_and_respect_master_switch_and_limits() {
        let mut request = request("http://localhost".into());
        request.pre_script = "throw new Error('legacy')".into();
        request.pre_scripts = Some(vec![]);
        assert!(selected_steps(&request, true).unwrap().is_empty());
        request.pre_scripts = Some(vec![step("disabled", "throw 1", false)]);
        assert!(selected_steps(&request, true).unwrap().is_empty());
        request.pre_scripts = Some(vec![step("one", "console.log(1)", true); 21]);
        assert!(selected_steps(&request, true).is_err());
        request.scripts_enabled = false;
        assert!(selected_steps(&request, true).unwrap().is_empty());
    }

    mod workflow;

    #[tokio::test]
    async fn multiple_scripts_run_in_order_and_post_failure_stops_chain() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let mut request = request(format!("http://{}", listener.local_addr().unwrap()));
        let server = tokio::spawn(async move {
            for _ in 0..2 {
                let (mut stream, _) = listener.accept().await.unwrap();
                let mut bytes = vec![0; 8192];
                let count = stream.read(&mut bytes).await.unwrap();
                assert!(String::from_utf8_lossy(&bytes[..count])
                    .contains("GET /?order=first-second HTTP/1.1"));
                stream
                    .write_all(
                        b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}",
                    )
                    .await
                    .unwrap();
            }
        });
        request.pre_script = "throw new Error('must not run legacy')".into();
        request.pre_scripts = Some(vec![
            step("first", "api.variables.set('order', 'first');", true),
            step("disabled", "throw new Error('disabled');", false),
            step("second", "api.variables.set('order', api.variables.get('order') + '-second'); api.request.query.push({key:'order',value:'{{order}}',enabled:true});", true),
        ]);
        request.post_scripts = Some(vec![
            step("extract", "api.variables.set('result', 'one');", true),
            step("verify", "api.assert(api.variables.get('result') === 'one'); api.variables.set('result', 'two');", true),
        ]);
        let root = tempfile::tempdir().unwrap();
        let response = execute(
            request.clone(),
            &workspace(),
            "ordered",
            root.path(),
            &reqwest::Client::new(),
            CancellationToken::new(),
        )
        .await
        .unwrap();
        assert_eq!(
            response
                .scripts
                .iter()
                .map(|report| report.name.as_deref().unwrap())
                .collect::<Vec<_>>(),
            vec!["first", "second", "extract", "verify"]
        );
        assert_eq!(response.script_variables[0].value, "two");
        assert!(!response.script_variables[0].secret);
        request.post_scripts.as_mut().unwrap().push(step(
            "failure",
            "api.test('failed', () => api.assert(false));",
            true,
        ));
        request.post_scripts.as_mut().unwrap().push(step(
            "never",
            "throw new Error('must not run');",
            true,
        ));
        let response = execute(
            request,
            &workspace(),
            "failed-post",
            root.path(),
            &reqwest::Client::new(),
            CancellationToken::new(),
        )
        .await
        .unwrap();
        assert_eq!(response.status, 200);
        assert_eq!(response.preview, "{}");
        assert_eq!(response.scripts.len(), 5);
        assert_eq!(
            response.scripts.last().unwrap().name.as_deref(),
            Some("failure")
        );
        assert!(!response.scripts.last().unwrap().assertions[0].passed);
        assert!(response.script_variables.is_empty());
        server.await.unwrap();
    }

    #[tokio::test]
    async fn failing_pre_list_blocks_http() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let mut request = request(format!("http://{}", listener.local_addr().unwrap()));
        request.pre_scripts = Some(vec![
            step("setup", "api.variables.set('ready', 'yes');", true),
            step("stop", "throw new Error('halt');", true),
        ]);
        let root = tempfile::tempdir().unwrap();
        let error = execute(
            request,
            &workspace(),
            "blocked",
            root.path(),
            &reqwest::Client::new(),
            CancellationToken::new(),
        )
        .await
        .unwrap_err();
        assert!(error.contains("stop") && error.contains("未发送"));
        assert!(
            tokio::time::timeout(std::time::Duration::from_millis(50), listener.accept())
                .await
                .is_err()
        );
    }

    #[tokio::test]
    async fn pre_failure_never_reaches_server() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let mut request = request(format!("http://{}", listener.local_addr().unwrap()));
        request.pre_script = "throw new Error('stop');".into();
        let root = tempfile::tempdir().unwrap();
        let error = execute(
            request,
            &workspace(),
            "test",
            root.path(),
            &reqwest::Client::new(),
            CancellationToken::new(),
        )
        .await
        .unwrap_err();
        assert!(error.contains("未发送"));
        assert!(
            tokio::time::timeout(std::time::Duration::from_millis(50), listener.accept())
                .await
                .is_err()
        );
    }

    #[tokio::test]
    async fn execution_orders_scripts_and_preserves_response_on_post_failure() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let server = tokio::spawn(async move {
            for _ in 0..2 {
                let (mut stream, _) = listener.accept().await.unwrap();
                let mut bytes = vec![0; 8192];
                let count = stream.read(&mut bytes).await.unwrap();
                let wire = String::from_utf8_lossy(&bytes[..count]);
                assert!(wire.contains("GET /?scope=local HTTP/1.1"));
                let body = r#"{"token":"extracted"}"#;
                stream.write_all(format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nContent-Type: application/json\r\nConnection: close\r\n\r\n{body}", body.len()).as_bytes()).await.unwrap();
            }
        });
        let workspace = workspace();
        assert_eq!(http::variables(&workspace)["scope"], "personal");
        let mut request = request(url);
        request.pre_script = "api.assert(api.variables.get('scope') === 'personal'); api.variables.set('scope', 'local'); api.request.query.push({key: 'scope', value: '{{scope}}', enabled: true});".into();
        request.post_script = "api.variables.set('token', api.response.json().token); api.test('status', () => api.assert(api.response.status === 200));".into();
        let root = tempfile::tempdir().unwrap();
        let response = execute(
            request.clone(),
            &workspace,
            "one",
            root.path(),
            &reqwest::Client::new(),
            CancellationToken::new(),
        )
        .await
        .unwrap();
        assert_eq!(response.scripts.len(), 2);
        assert!(response
            .actual_request
            .as_ref()
            .unwrap()
            .url
            .ends_with("/?scope=local"));
        assert!(response.scripts[1].assertions[0].passed);
        assert_eq!(response.script_variables[0].value, "extracted");
        assert!(response.script_variables[0].secret);
        assert_eq!(http::variables(&workspace)["scope"], "personal");
        request.post_script = "throw new Error('post failed');".into();
        let response = execute(
            request,
            &workspace,
            "two",
            root.path(),
            &reqwest::Client::new(),
            CancellationToken::new(),
        )
        .await
        .unwrap();
        assert_eq!(response.status, 200);
        assert!(response.preview.contains("extracted"));
        assert!(response.scripts[1]
            .error
            .as_ref()
            .unwrap()
            .contains("post failed"));
        assert!(root.path().join("two").exists());
        server.await.unwrap();
    }
}
