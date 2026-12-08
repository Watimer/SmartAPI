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
}

pub struct ScriptOutput {
    pub request: ApiRequest,
    pub variables: HashMap<String, String>,
    pub report: ScriptReport,
}

pub fn run(
    source: &str,
    phase: &str,
    request: ApiRequest,
    variables: HashMap<String, String>,
    response: Option<ResponseData>,
    cancel: CancellationToken,
) -> ScriptOutput {
    let mut result = ScriptOutput {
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
            let input = serde_json::to_string(&serde_json::json!({"request": request, "variables": variables, "response": response})).map_err(|error| error.to_string())?;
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
        }
        Err(error) => result.report.error = Some(error),
    }
    let mut secrets: Vec<String> = variables
        .values()
        .chain(result.variables.values())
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
