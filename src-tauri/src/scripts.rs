use crate::model::{ApiRequest, Assertion, ResponseData, ScriptReport};
use rquickjs::{Context, Runtime};
use serde::Deserialize;
use std::{
    collections::HashMap,
    time::{Duration, Instant},
};
use tokio_util::sync::CancellationToken;

#[derive(Deserialize)]
struct Output {
    request: ApiRequest,
    variables: HashMap<String, String>,
    logs: Vec<String>,
    assertions: Vec<Assertion>,
    decision: Option<Decision>,
    writes: Vec<String>,
}

#[derive(Deserialize)]
pub struct Decision {
    pub state: String,
    pub message: String,
}

pub struct ScriptOutput {
    pub request: ApiRequest,
    pub variables: HashMap<String, String>,
    pub report: ScriptReport,
    pub decision: Option<Decision>,
    pub writes: Vec<String>,
}

#[cfg(test)]
pub fn run(
    source: &str,
    phase: &str,
    request: ApiRequest,
    variables: HashMap<String, String>,
    response: Option<ResponseData>,
    cancel: CancellationToken,
) -> ScriptOutput {
    run_with_secrets(source, phase, request, variables, response, cancel, &Default::default())
}

pub fn run_with_secrets(
    source: &str,
    phase: &str,
    request: ApiRequest,
    variables: HashMap<String, String>,
    response: Option<ResponseData>,
    cancel: CancellationToken,
    secret_keys: &std::collections::HashSet<String>,
) -> ScriptOutput {
    let mut result = ScriptOutput {
        decision: None,
        writes: vec![],
        request: request.clone(),
        variables: variables.clone(),
        report: ScriptReport {
            phase: phase.into(),
            name: None,
            logs: vec![],
            assertions: vec![],
            error: None,
        },
    };
    let execute = || -> Result<Output, String> {
        if source.len() > 64 * 1024 {
            return Err("脚本超过 64 KiB".into());
        }
        if cancel.is_cancelled() {
            return Err("脚本已取消".into());
        }
        let runtime = Runtime::new().map_err(|error| error.to_string())?;
        runtime.set_memory_limit(16 * 1024 * 1024);
        runtime.set_max_stack_size(256 * 1024);
        let deadline = Instant::now() + Duration::from_secs(1);
        let cancellation = cancel.clone();
        runtime.set_interrupt_handler(Some(Box::new(move || {
            cancellation.is_cancelled() || Instant::now() >= deadline
        })));
        let context = Context::full(&runtime).map_err(|error| error.to_string())?;
        context.with(|ctx| {
            let input = serde_json::to_string(&serde_json::json!({"request": request, "variables": variables, "response": response, "poll": phase == "poll"})).map_err(|error| error.to_string())?;
            ctx.globals().set("__input", input).map_err(|error| error.to_string())?;
            let script = format!("(function() {{ 'use strict';\n{source}\n}})()");
            let execution = ctx.eval::<(), _>(include_str!("script_sdk.js")).and_then(|_| ctx.eval::<rquickjs::Value, _>(script));
            match execution {
                Ok(value) if value.is_promise() => return Err("仅支持同步脚本，不支持 Promise/async".into()),
                Ok(_) => {},
                Err(error) => {
                    if cancel.is_cancelled() { return Err("脚本已取消".into()); }
                    if Instant::now() >= deadline { return Err("脚本超过 1 秒执行上限".into()); }
                    let exception = ctx.catch();
                    let message = exception.as_object().and_then(|object| object.get::<_, String>("message").ok()).unwrap_or_else(|| error.to_string());
                    return Err(message.chars().take(2000).collect());
                }
            }
            let output: String = ctx.eval("__result()").map_err(|error| error.to_string())?;
            if output.len() > 2 * 1024 * 1024 { return Err("脚本输出超过 2 MiB".into()); }
            serde_json::from_str(&output).map_err(|error| format!("脚本输出无效：{error}"))
        })
    };
    match execute() {
        Ok(output) => {
            result.request.url = output.request.url;
            result.request.method = output.request.method;
            result.request.headers = output.request.headers;
            result.request.query = output.request.query;
            result.request.body = output.request.body;
            result.request.body_kind = output.request.body_kind;
            result.request.auth = output.request.auth;
            result.variables = output.variables;
            result.report.logs = output.logs;
            result.report.assertions = output.assertions;
            result.decision = output.decision;
            result.writes = output.writes;
        }
        Err(error) => result.report.error = Some(error),
    }
    let mut secrets: Vec<String> = variables
        .iter()
        .chain(result.variables.iter())
        .filter(|(key, _)| secret_keys.contains(*key) || crate::model::sensitive(key))
        .map(|(_, value)| value)
        .filter(|value| !value.is_empty())
        .cloned()
        .collect();
    let mut value = serde_json::to_value(&request).unwrap_or_default();
    let _ = crate::model::visit_secrets(&mut value, &mut |value| {
        if !value.is_empty() {
            secrets.push(value.clone());
        }
        Ok(())
    });
    let mut value = serde_json::to_value(&result.request).unwrap_or_default();
    let _ = crate::model::visit_secrets(&mut value, &mut |value| {
        if !value.is_empty() {
            secrets.push(value.clone());
        }
        Ok(())
    });
    if let Some(response) = response {
        for (key, value) in response.headers {
            if crate::model::sensitive(&key) && !value.is_empty() {
                secrets.push(value);
            }
        }
    }
    secrets.sort_by_key(|value| std::cmp::Reverse(value.len()));
    secrets.dedup();
    let redact = |text: &mut String| {
        for secret in &secrets {
            *text = text.replace(secret, "[已隐藏]");
        }
    };
    for log in &mut result.report.logs {
        redact(log);
    }
    if let Some(decision) = &mut result.decision {
        redact(&mut decision.message);
    }
    for assertion in &mut result.report.assertions {
        redact(&mut assertion.name);
    }
    if let Some(error) = &mut result.report.error {
        redact(error);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    fn request() -> ApiRequest {
        serde_json::from_value(serde_json::json!({"id":"test","name":"test","folder":"test","method":"GET","url":"http://localhost","description":"","query":[],"headers":[],"bodyKind":"none","body":"","form":[],"auth":{"kind":"none","token":"","username":"","password":"","key":"","value":"","location":"header"},"timeout":30,"redirects":true})).unwrap()
    }
    #[test]
    fn pm_compatibility_extracts_response_and_updates_request_copy() {
        let response: ResponseData = serde_json::from_value(serde_json::json!({"id":"test","status":200,"elapsed":1,"size":16,"headers":[],"preview":"{\"pose\":[1,2,3]}","truncated":false,"binary":false})).unwrap();
        let output = run("const data = pm.response.json(); pm.environment.set('pose', JSON.stringify(data.pose)); pm.environment.set('discard', 'temporary'); pm.environment.unset('discard'); pm.test('status', () => api.assert(pm.response.code === 200)); console.log(pm.environment.get('pose'));", "post", request(), HashMap::new(), Some(response), CancellationToken::new());
        assert!(output.report.error.is_none(), "{:?}", output.report.error);
        assert_eq!(output.variables["pose"], "[1,2,3]");
        assert!(!output.variables.contains_key("discard"));
        assert!(output.report.assertions[0].passed);
        assert_eq!(output.report.logs, vec!["[1,2,3]"]);
        let output = run("pm.request.body.raw = JSON.stringify({pose: JSON.parse(pm.environment.get('pose'))}); api.assert(pm.request.body.raw === api.request.body);", "pre", request(), output.variables, None, CancellationToken::new());
        assert!(output.report.error.is_none(), "{:?}", output.report.error);
        assert_eq!(output.request.body, r#"{"pose":[1,2,3]}"#);
    }

    #[test]
    fn pm_compatibility_rejects_truncated_response_and_unsupported_methods() {
        let response: ResponseData = serde_json::from_value(serde_json::json!({"id":"test","status":200,"elapsed":1,"size":400000,"headers":[],"preview":"{}","truncated":true,"binary":false})).unwrap();
        let output = run("pm.response.json();", "post", request(), HashMap::new(), Some(response), CancellationToken::new());
        assert!(output.report.error.unwrap().contains("完整文本"));
        for source in ["pm.sendRequest('http://localhost');", "pm.execution.setNextRequest('next');", "pm.expect(1).to.equal(1);"] {
            let output = run(source, "pre", request(), HashMap::new(), None, CancellationToken::new());
            assert!(output.report.error.unwrap().contains("暂不支持 pm."));
        }
    }

    #[test]
    fn ordinary_values_are_visible_but_credentials_and_marked_secrets_are_hidden() {
        let output = run_with_secrets("api.variables.set('positionLeft', '[1,2,3]'); api.variables.set('token', 'new-token'); console.log('positionLeft =', api.variables.get('positionLeft')); console.log(api.variables.get('privateValue'), api.variables.get('token'));", "post", request(), HashMap::from([("privateValue".into(), "private-value".into())]), None, CancellationToken::new(), &std::collections::HashSet::from(["privateValue".into()]));
        assert!(output.report.error.is_none());
        assert_eq!(output.report.logs, vec!["positionLeft = [1,2,3]", "[已隐藏] [已隐藏]"]);
    }

    #[test]
    fn pre_script_changes_only_execution_copy_and_redacts_logs() {
        let output = run("api.variables.set('token', 'private'); api.request.url += '/users'; console.log(api.variables.get('token')); api.test('works', () => api.assert(true));", "pre", request(), HashMap::new(), None, CancellationToken::new());
        assert!(output.report.error.is_none());
        assert_eq!(output.variables["token"], "private");
        assert_eq!(output.request.url, "http://localhost/users");
        assert_eq!(output.report.logs, vec!["[已隐藏]"]);
        assert!(output.report.assertions[0].passed);
    }
    #[test]
    fn stops_infinite_loops_and_cancelled_scripts() {
        let output = run(
            "while(true) {}",
            "pre",
            request(),
            HashMap::new(),
            None,
            CancellationToken::new(),
        );
        assert!(output.report.error.unwrap().contains("上限"));
        let cancel = CancellationToken::new();
        cancel.cancel();
        assert!(run(
            "api.request.url = 'bad'",
            "pre",
            request(),
            HashMap::new(),
            None,
            cancel
        )
        .report
        .error
        .unwrap()
        .contains("取消"));
    }
    #[test]
    fn no_host_access_and_failed_assertions_are_reported() {
        let output = run("api.test('assertion', () => api.assert(false)); api.test('no host', () => api.assert(typeof fetch === 'undefined' && typeof require === 'undefined' && typeof process === 'undefined'));", "post", request(), HashMap::new(), None, CancellationToken::new());
        assert!(output.report.error.is_none());
        assert!(!output.report.assertions[0].passed);
        assert!(output.report.assertions[1].passed);
    }

    #[test]
    fn limits_memory_and_refuses_truncated_json() {
        let output = run(
            "const values = []; while(true) values.push(new Array(100000).fill('x'));",
            "pre",
            request(),
            HashMap::new(),
            None,
            CancellationToken::new(),
        );
        assert!(output.report.error.is_some());
        let response: ResponseData = serde_json::from_value(serde_json::json!({"id":"test","status":200,"elapsed":1,"size":400000,"headers":[],"preview":"{}","truncated":true,"binary":false})).unwrap();
        let output = run(
            "api.response.json();",
            "post",
            request(),
            HashMap::new(),
            Some(response),
            CancellationToken::new(),
        );
        assert!(output.report.error.unwrap().contains("完整文本"));
    }

    #[test]
    fn concurrent_runtimes_do_not_share_variables() {
        let handles: Vec<_> = ["first", "second"]
            .into_iter()
            .map(|value| {
                std::thread::spawn(move || {
                    let variables = HashMap::from([("project".into(), value.into())]);
                    let output = run(
                        "api.variables.set('copy', api.variables.get('project'));",
                        "pre",
                        request(),
                        variables,
                        None,
                        CancellationToken::new(),
                    );
                    assert!(output.report.error.is_none());
                    assert_eq!(output.variables["copy"], value);
                })
            })
            .collect();
        for handle in handles {
            handle.join().unwrap();
        }
    }
}
