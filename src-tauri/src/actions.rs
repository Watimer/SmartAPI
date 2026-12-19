use crate::{
    http,
    model::{ApiRequest, Condition, Poll, ResponseData, ScriptStep, Workspace},
    scripts::{self, Decision},
};
use serde::Serialize;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use tokio::time::{sleep, timeout, Duration, Instant};
use tokio_util::sync::CancellationToken;

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub name: String,
    pub phase: String,
    pub attempt: usize,
    pub elapsed: u64,
    pub message: String,
    pub status: Option<u16>,
    pub request: String,
    pub response: String,
}

pub struct Flow<'run> {
    pub clients: &'run [reqwest::Client; 2],
    pub progress: &'run (dyn Fn(Progress) + Sync),
    pub cancel: CancellationToken,
    pub variables: HashMap<String, String>,
    pub secrets: HashSet<String>,
    pub writes: HashSet<String>,
    pub latest: Option<ResponseData>,
}

fn path_parts(path: &str) -> Result<Vec<&str>, String> {
    let mut rest = path.strip_prefix('$').ok_or("路径须以 $ 开头")?;
    let mut parts = vec![];
    while !rest.is_empty() {
        if let Some(tail) = rest.strip_prefix('.') {
            let end = tail.find(['.', '[']).unwrap_or(tail.len());
            let key = &tail[..end];
            if key.is_empty() || key.contains([']', '*']) {
                return Err(format!("无效字段路径 {path}"));
            }
            parts.push(key);
            rest = &tail[end..];
        } else if let Some(tail) = rest.strip_prefix('[') {
            let (index, remaining) = tail.split_once(']').ok_or("数组路径缺少 ]")?;
            index.parse::<usize>().map_err(|_| "无效数组下标")?;
            parts.push(index);
            rest = remaining;
        } else {
            return Err(format!("无效字段路径 {path}"));
        }
    }
    Ok(parts)
}

fn lookup<'data>(data: &'data Value, path: &str) -> Option<&'data Value> {
    let mut current = data;
    for part in path_parts(path).ok()? {
        current = if current.is_array() {
            current.get(part.parse::<usize>().ok()?)?
        } else {
            current.get(part)?
        };
    }
    Some(current)
}

fn scalar(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.clone()),
        Value::Number(_) | Value::Bool(_) => Some(value.to_string()),
        _ => None,
    }
}

fn matches(data: &Value, rule: &Condition) -> bool {
    let Some(value) = lookup(data, &rule.path) else {
        return false;
    };
    if rule.operator == "exists" {
        return true;
    }
    let Some(actual) = scalar(value) else {
        return false;
    };
    match rule.operator.as_str() {
        "eq" => actual == rule.value,
        "ne" => actual != rule.value,
        "contains" => actual.contains(&rule.value),
        "notContains" => !actual.contains(&rule.value),
        "gt" | "lt" => match (actual.parse::<f64>(), rule.value.parse::<f64>()) {
            (Ok(left), Ok(right)) if left.is_finite() && right.is_finite() => {
                if rule.operator == "gt" {
                    left > right
                } else {
                    left < right
                }
            }
            _ => false,
        },
        _ => false,
    }
}

fn check_rules(data: &Value, poll: &Poll) -> Result<Decision, String> {
    let (state, rule) = if matches(data, &poll.failure) {
        ("fail", &poll.failure)
    } else if matches(data, &poll.success) {
        ("success", &poll.success)
    } else if matches(data, &poll.pending) {
        ("retry", &poll.pending)
    } else {
        return Err("响应未匹配任何条件，任务状态未知".into());
    };
    let status = lookup(data, &rule.path)
        .and_then(scalar)
        .unwrap_or_default();
    let detail = lookup(data, &poll.message_path)
        .and_then(scalar)
        .unwrap_or_default();
    Ok(Decision {
        state: state.into(),
        message: format!("{status} {detail}")
            .trim()
            .chars()
            .take(500)
            .collect(),
    })
}

fn target<'project>(
    workspace: &'project Workspace,
    id: &str,
) -> Result<&'project ApiRequest, String> {
    workspace
        .requests
        .iter()
        .find(|request| request.id == id && !id.is_empty())
        .ok_or_else(|| "请选择当前项目中已保存的目标接口，原接口可能已删除".into())
}

fn preview(text: &str, secrets: &[String]) -> String {
    let mut masked = text.to_owned();
    for secret in secrets {
        masked = masked.replace(secret, "[已隐藏]");
    }
    if masked.chars().count() > 4096 {
        format!(
            "{}…（已截断）",
            masked.chars().take(4096).collect::<String>()
        )
    } else {
        masked
    }
}

fn mask_fields(value: &mut Value) {
    match value {
        Value::Object(object) => {
            for (key, field) in object {
                if crate::model::sensitive(key) {
                    *field = Value::String("[已隐藏]".into());
                } else {
                    mask_fields(field);
                }
            }
        }
        Value::Array(items) => items.iter_mut().for_each(mask_fields),
        _ => (),
    }
}

fn body_preview(text: &str, secrets: &[String]) -> String {
    if let Ok(mut json) = serde_json::from_str::<Value>(text) {
        mask_fields(&mut json);
        return preview(&json.to_string(), secrets);
    }
    preview(text, secrets)
}

pub fn validate(
    step: &ScriptStep,
    owner: &ApiRequest,
    workspace: &Workspace,
) -> Result<(), String> {
    let action = step.action.as_ref().ok_or("缺少操作配置")?;
    if action.delay_ms > 3_600_000 {
        return Err("等待时间不能超过 1 小时".into());
    }
    if step.kind == "wait" {
        return Ok(());
    }
    let request = target(workspace, &action.target_id)?;
    if request.id == owner.id || request.url.trim().is_empty() {
        return Err("目标接口不能是当前接口，且须填写 URL".into());
    }
    if step.kind == "call" {
        return Ok(());
    }
    let poll = action.poll.as_ref().ok_or("缺少轮询配置")?;
    if !(100..=3_600_000).contains(&poll.interval_ms)
        || !(1..=300).contains(&poll.timeout)
        || !(1..=3600).contains(&poll.total_timeout)
        || poll.retries > 10
        || action.delay_ms >= poll.total_timeout * 1000
    {
        return Err("轮询时间或重试次数无效，首次等待必须小于总超时".into());
    }
    if poll.match_task {
        path_parts(&poll.task_path)?;
        let variable = poll.task_variable.trim();
        let uses = |text: &str| {
            text.split("{{").skip(1).any(|part| {
                part.split_once("}}")
                    .is_some_and(|(key, _)| key.trim() == variable)
            })
        };
        if variable.is_empty()
            || !(uses(&request.url)
                || (matches!(request.body_kind.as_str(), "json" | "text") && uses(&request.body))
                || request
                    .query
                    .iter()
                    .chain(&request.headers)
                    .chain(
                        request
                            .form
                            .iter()
                            .filter(|_| matches!(request.body_kind.as_str(), "form" | "multipart")),
                    )
                    .any(|pair| pair.enabled && !pair.key.is_empty() && uses(&pair.value)))
        {
            return Err(format!("查询接口须引用任务变量 {{{{{variable}}}}}"));
        }
    }
    if poll.mode == "javascript" {
        return if step.source.trim().is_empty() {
            Err("请填写轮询判断脚本".into())
        } else {
            Ok(())
        };
    }
    if poll.mode != "rules" {
        return Err("不支持的轮询判断方式".into());
    }
    if !poll.message_path.is_empty() {
        path_parts(&poll.message_path)?;
    }
    for rule in [&poll.success, &poll.failure, &poll.pending] {
        path_parts(&rule.path)?;
        match rule.operator.as_str() {
            "exists" => (),
            "gt" | "lt" if rule.value.parse::<f64>().is_ok_and(f64::is_finite) => (),
            "eq" | "ne" | "contains" | "notContains" if !rule.value.is_empty() => (),
            _ => return Err("请检查轮询条件的运算符和期望值".into()),
        }
    }
    Ok(())
}

impl Flow<'_> {
    async fn decide(
        &mut self,
        step: &ScriptStep,
        poll: &Poll,
        request: &ApiRequest,
        response: &ResponseData,
    ) -> Result<Decision, String> {
        if poll.match_task || poll.mode == "rules" {
            let data: Value =
                serde_json::from_str(&response.preview).map_err(|_| "轮询响应不是有效 JSON")?;
            if poll.match_task {
                let actual = lookup(&data, &poll.task_path)
                    .and_then(scalar)
                    .ok_or("查询结果缺少任务编号")?;
                if self.variables.get(poll.task_variable.trim()) != Some(&actual) {
                    return Err("查询结果的任务编号与本次任务不一致".into());
                }
            }
            if poll.mode == "rules" {
                return check_rules(&data, poll);
            }
        }
        let source = step.source.clone();
        let request = request.clone();
        let response = response.clone();
        let variables = self.variables.clone();
        let secrets = self.secrets.clone();
        let cancel = self.cancel.clone();
        let output = tokio::task::spawn_blocking(move || {
            scripts::run_with_secrets(
                &source,
                "poll",
                request,
                variables,
                Some(response),
                cancel,
                &secrets,
            )
        })
        .await
        .map_err(|error| error.to_string())?;
        if let Some(error) = output.report.error {
            return Err(error);
        }
        if output.report.assertions.iter().any(|item| !item.passed) {
            return Err("轮询脚本断言失败".into());
        }
        let decision = output
            .decision
            .ok_or("判断脚本未调用 api.poll.success、fail 或 retry")?;
        if decision.state == "success" {
            self.variables = output.variables;
            self.writes.extend(output.writes);
        }
        Ok(decision)
    }

    pub async fn action(
        &mut self,
        phase: &str,
        step: &ScriptStep,
        workspace: &Workspace,
    ) -> Result<String, String> {
        let config = step.action.as_ref().ok_or("缺少操作配置")?;
        let cancel = self.cancel.clone();
        let started = Instant::now();
        let delay = Duration::from_millis(config.delay_ms);
        let progress = self.progress;
        let mut secrets: Vec<_> = self
            .variables
            .iter()
            .filter(|(key, value)| {
                !value.is_empty() && (self.secrets.contains(*key) || crate::model::sensitive(key))
            })
            .map(|(_, value)| value.clone())
            .collect();
        if step.kind != "wait" {
            let mut target_config = serde_json::to_value(target(workspace, &config.target_id)?)
                .map_err(|error| error.to_string())?;
            crate::model::visit_secrets(&mut target_config, &mut |value| {
                if !value.is_empty() {
                    secrets.push(value.clone());
                }
                Ok(())
            })?;
        }
        secrets.sort_by_key(|value| std::cmp::Reverse(value.len()));
        secrets.dedup();
        let notify = |attempt, message: String, response: Option<&ResponseData>| {
            progress(Progress {
                phase: phase.into(),
                name: step.name.clone(),
                attempt,
                elapsed: started.elapsed().as_millis() as u64,
                message: preview(&message, &secrets),
                status: response.map(|data| data.status),
                request: response
                    .and_then(|data| data.actual_request.as_ref())
                    .map(|actual| {
                        let url = reqwest::Url::parse(&actual.url)
                            .map(|mut url| {
                                let pairs: Vec<_> = url.query_pairs().into_owned().collect();
                                if !pairs.is_empty() {
                                    let mut query = url.query_pairs_mut();
                                    query.clear();
                                    for (key, value) in pairs {
                                        let hide = crate::model::sensitive(&key)
                                            || secrets.iter().any(|secret| value.contains(secret));
                                        query.append_pair(
                                            &key,
                                            if hide { "[已隐藏]" } else { &value },
                                        );
                                    }
                                }
                                url.to_string()
                            })
                            .unwrap_or_default();
                        format!(
                            "{} {}\n{}",
                            actual.method,
                            preview(&url, &secrets),
                            body_preview(actual.body.as_deref().unwrap_or_default(), &secrets)
                        )
                    })
                    .unwrap_or_default(),
                response: response
                    .map(|data| body_preview(&data.preview, &secrets))
                    .unwrap_or_default(),
            });
        };
        if step.kind == "wait" {
            notify(0, format!("等待 {} ms", config.delay_ms), None);
            return tokio::select! {
                biased;
                _ = cancel.cancelled() => Err("等待已取消".into()),
                _ = sleep(delay) => Ok(format!("等待 {} ms 完成", config.delay_ms)),
            };
        }
        let mut request = target(workspace, &config.target_id)?.clone();
        let poll = config.poll.as_ref().filter(|_| step.kind == "poll");
        if let Some(poll) = poll {
            request.timeout = poll.timeout;
            let key = poll.task_variable.trim();
            if poll.match_task
                && (!self.writes.contains(key)
                    || self
                        .variables
                        .get(key)
                        .is_none_or(|value| value.trim().is_empty()))
            {
                return Err(format!(
                    "请先在本次执行的脚本中提取任务编号 {key}，不能使用历史值"
                ));
            }
        }
        let limit = Duration::from_secs(
            poll.map_or(request.timeout.clamp(1, 300) + 1, |item| item.total_timeout),
        );
        let client = &self.clients[usize::from(request.redirects)];
        let mut attempt = 0;
        let operation = async {
            if !delay.is_zero() && poll.is_some() {
                notify(0, format!("首次等待 {} ms", config.delay_ms), None);
                sleep(delay).await;
            }
            let mut failures = 0;
            loop {
                if started.elapsed() >= limit {
                    return Err("轮询总超时，任务状态未知".into());
                }
                attempt += 1;
                let result =
                    http::send(&request, &self.variables, "", None, client, cancel.clone()).await;
                let (decision, response) = match result {
                    Ok(response) => {
                        let decision = if !(200..300).contains(&response.status) {
                            Err(format!("子接口 HTTP {}", response.status))
                        } else if let Some(poll) = poll {
                            self.decide(step, poll, &request, &response).await
                        } else {
                            Ok(Decision {
                                state: "success".into(),
                                message: "接口调用完成".into(),
                            })
                        };
                        (decision, Some(response))
                    }
                    Err(error) => (Err(error), None),
                };
                let transient = response.as_ref().map_or_else(
                    || {
                        decision.as_ref().is_err_and(|error| {
                            error.starts_with("连接失败")
                                || error.starts_with("请求失败")
                                || error == "请求超时"
                        })
                    },
                    |data| matches!(data.status, 408 | 429 | 500..=599),
                );
                if transient {
                    failures += 1;
                } else {
                    failures = 0;
                }
                let decision = match decision {
                    Ok(value) => value,
                    Err(message)
                        if transient && poll.is_some_and(|item| failures <= item.retries) =>
                    {
                        Decision {
                            state: "retry".into(),
                            message,
                        }
                    }
                    Err(error) => {
                        notify(attempt, error.clone(), response.as_ref());
                        return Err(error);
                    }
                };
                let label = match decision.state.as_str() {
                    "success" => "成功",
                    "retry" => "继续轮询",
                    _ => "失败",
                };
                let message = format!("{label} {}", decision.message);
                notify(attempt, message.clone(), response.as_ref());
                match decision.state.as_str() {
                    "success" => {
                        self.latest = response;
                        return Ok(message);
                    }
                    "retry" => {
                        sleep(Duration::from_millis(poll.ok_or("不允许重试")?.interval_ms)).await
                    }
                    _ => return Err(message),
                }
            }
        };
        let result = tokio::select! {
            biased;
            _ = cancel.cancelled() => Err("操作已取消，远端任务可能仍在执行".to_owned()),
            result = timeout(limit, operation) => result.unwrap_or_else(|_| Err("轮询总超时，任务状态未知".into())),
        };
        let summary = |message: String| {
            format!(
                "{} · 共 {attempt} 次 · {} ms",
                preview(&message, &secrets),
                started.elapsed().as_millis()
            )
        };
        result.map(summary).map_err(summary)
    }
}
