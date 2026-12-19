use super::*;
use serde_json::json;
use std::{sync::Mutex, time::Duration};

fn action(kind: &str) -> ScriptStep {
    let rule = |value| json!({"path":"$.data[0].status", "operator":"eq", "value":value});
    serde_json::from_value(json!({
        "id":kind, "name":kind, "kind":kind, "enabled":true, "source":"",
        "action": {"targetId":"query", "delayMs":0, "poll": {
            "intervalMs":100, "timeout":2, "totalTimeout":3, "retries":1,
            "matchTask":true, "taskVariable":"taskCode", "taskPath":"$.data[0].taskCode",
            "mode":"rules", "success":rule("SUCCESS"), "failure":rule("FAILED"),
            "pending":rule("RUNNING"), "messagePath":"$.data[0].message"
        }}
    }))
    .unwrap()
}

async fn run(
    mut steps: Vec<ScriptStep>,
    answers: Vec<(u16, &'static str)>,
    cancel_on_first: bool,
) -> (ResponseData, Vec<Progress>, Vec<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let server = tokio::spawn(async move {
        let mut requests = Vec::new();
        for (status, body) in answers {
            let (mut stream, _) = tokio::time::timeout(Duration::from_secs(4), listener.accept())
                .await
                .unwrap()
                .unwrap();
            let mut bytes = [0; 8192];
            let length = stream.read(&mut bytes).await.unwrap();
            requests.push(
                String::from_utf8_lossy(&bytes[..length])
                    .lines()
                    .next()
                    .unwrap()
                    .to_owned(),
            );
            stream.write_all(format!("HTTP/1.1 {status} Test\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).as_bytes()).await.unwrap();
        }
        assert!(
            tokio::time::timeout(Duration::from_millis(200), listener.accept())
                .await
                .is_err()
        );
        requests
    });
    let mut main = request(format!("{base}/start"));
    main.method = "POST".into();
    let mut query = request(format!("{base}/status?code={{{{taskCode}}}}"));
    query.id = "query".into();
    query.pre_script = "throw new Error('recursive')".into();
    query.post_scripts = Some(vec![action("poll")]);
    let mut project = workspace();
    project.globals[0].key = "taskCode".into();
    project.globals[0].value = "old".into();
    project.requests.push(query);
    steps.push(step(
        "finish",
        "pm.environment.set('done', pm.response.json().data[0].status)",
        true,
    ));
    main.post_scripts = Some(steps);
    let root = tempfile::tempdir().unwrap();
    let cancel = CancellationToken::new();
    let events = Mutex::new(vec![]);
    let result = crate::execution::execute(
        main,
        &project,
        "main",
        root.path(),
        &[reqwest::Client::new(), reqwest::Client::new()],
        cancel.clone(),
        &|event| {
            events.lock().unwrap().push(event);
            if cancel_on_first {
                cancel.cancel();
            }
        },
    )
    .await
    .unwrap();
    assert_eq!(std::fs::read_dir(root.path()).unwrap().count(), 1);
    assert_eq!(
        std::fs::read_to_string(root.path().join("main")).unwrap(),
        result.preview
    );
    (result, events.into_inner().unwrap(), server.await.unwrap())
}

fn extract() -> ScriptStep {
    step("extract", "const data = pm.response.json(); api.assert(data.success === true); pm.environment.set('taskCode', data.code);", true)
}

const START: (u16, &str) = (200, r#"{"success":true,"code":"abc"}"#);
const RUNNING: (u16, &str) = (200, r#"{"data":[{"taskCode":"abc","status":"RUNNING"}]}"#);
const DONE: (u16, &str) = (200, r#"{"data":[{"taskCode":"abc","status":"SUCCESS"}]}"#);

#[tokio::test]
async fn dispatch_once_poll_serially_and_keep_the_original_response() {
    let (main, events, requests) = run(
        vec![extract(), action("poll")],
        vec![START, (503, "busy"), RUNNING, DONE],
        false,
    )
    .await;
    assert_eq!(requests[0], "POST /start HTTP/1.1");
    assert!(requests[1..]
        .iter()
        .all(|line| line == "GET /status?code=abc HTTP/1.1"));
    assert_eq!(main.preview, START.1);
    assert_eq!(events.len(), 3);
    assert_eq!(events[2].attempt, 3);
    assert!(events[2].elapsed >= 200);
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&events[2].response).unwrap(),
        serde_json::from_str::<serde_json::Value>(DONE.1).unwrap()
    );
    assert!(events[2].request.contains("code=abc"));
    assert!(main
        .script_variables
        .iter()
        .any(|item| item.key == "done" && item.value == "SUCCESS"));
}

#[tokio::test]
async fn failed_unknown_or_unrelated_tasks_stop_without_partial_writes() {
    for (body, reason) in [
        (
            r#"{"data":[{"taskCode":"abc","status":"FAILED","message":"offline"}]}"#,
            "offline",
        ),
        (
            r#"{"data":[{"taskCode":"abc","status":"OTHER"}]}"#,
            "未匹配",
        ),
        (
            r#"{"data":[{"taskCode":"old","status":"SUCCESS"}]}"#,
            "不一致",
        ),
        ("invalid", "JSON"),
    ] {
        let (main, _, _) = run(
            vec![extract(), action("poll")],
            vec![START, (200, body)],
            false,
        )
        .await;
        assert_eq!(main.scripts.len(), 2);
        assert!(main.scripts[1].error.as_ref().unwrap().contains(reason));
        assert!(main.script_variables.is_empty());
    }
}

#[tokio::test]
async fn stale_variable_or_failed_dispatch_never_starts_a_query() {
    for (steps, answer) in [
        (vec![action("poll")], START),
        (vec![action("call")], (500, "{}")),
        (
            vec![extract(), action("poll")],
            (200, r#"{"success":false}"#),
        ),
    ] {
        let (main, events, requests) = run(steps, vec![answer], false).await;
        assert_eq!(requests.len(), 1);
        assert!(events.is_empty());
        assert!(main.scripts[0].error.is_some());
    }
}

#[tokio::test]
async fn script_can_retry_then_succeed_and_pass_result_on() {
    let mut poll = action("poll");
    poll.action.as_mut().unwrap().poll.as_mut().unwrap().mode = "javascript".into();
    poll.source = "if(pm.response.json().data[0].status === 'RUNNING') api.poll.retry('pending'); else api.poll.success('ok');".into();
    let (main, events, _) = run(vec![extract(), poll], vec![START, RUNNING, DONE], false).await;
    assert!(events[0].message.contains("pending"));
    assert!(events[1].message.contains("ok"));
    assert_eq!(main.scripts.len(), 3);
    assert!(main.scripts.iter().all(|item| item.error.is_none()));
}

#[tokio::test]
async fn wait_and_single_call_never_retry() {
    let (main, events, _) = run(
        vec![extract(), action("wait"), action("call")],
        vec![START, (503, "busy")],
        false,
    )
    .await;
    assert_eq!(events.len(), 2);
    assert_eq!(main.scripts.len(), 3);
    assert!(main.scripts[2].error.as_ref().unwrap().contains("503"));
}

#[tokio::test]
async fn cancel_and_deadline_interrupt_sleep_without_losing_main_response() {
    for cancel in [true, false] {
        let mut step = action("poll");
        let config = step.action.as_mut().unwrap().poll.as_mut().unwrap();
        config.total_timeout = 1;
        config.interval_ms = 5000;
        let (main, _, _) = run(vec![extract(), step], vec![START, RUNNING], cancel).await;
        assert_eq!(main.preview, START.1);
        assert!(main.script_variables.is_empty());
        assert!(main.scripts[1].error.as_ref().unwrap().contains(if cancel {
            "取消"
        } else {
            "总超时"
        }));
    }
}

#[tokio::test]
async fn invalid_targets_are_rejected_before_the_main_request() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let mut main = request(format!("http://{}", listener.local_addr().unwrap()));
    let mut project = workspace();
    project.requests.push(main.clone());
    let root = tempfile::tempdir().unwrap();
    for id in ["missing", "test"] {
        let mut step = action("call");
        step.action.as_mut().unwrap().target_id = id.into();
        main.post_scripts = Some(vec![step]);
        let error = execute(
            main.clone(),
            &project,
            "main",
            root.path(),
            &reqwest::Client::new(),
            CancellationToken::new(),
        )
        .await
        .unwrap_err();
        assert!(error.contains("主请求未发送"));
    }
    assert!(
        tokio::time::timeout(Duration::from_millis(50), listener.accept())
            .await
            .is_err()
    );
}

#[tokio::test]
async fn exhausted_retries_do_not_fall_through() {
    let (main, events, _) = run(
        vec![extract(), action("poll")],
        vec![START, (503, "busy"), (503, "busy")],
        false,
    )
    .await;
    assert_eq!(events.len(), 2);
    assert!(main.scripts[1].error.as_ref().unwrap().contains("503"));
    assert!(main.script_variables.is_empty());
}

#[tokio::test]
async fn custom_failure_and_missing_decisions_are_terminal() {
    for (source, reason) in [
        ("api.poll.fail('offline')", "offline"),
        ("console.log('no decision')", "未调用"),
    ] {
        let mut poll = action("poll");
        poll.action.as_mut().unwrap().poll.as_mut().unwrap().mode = "javascript".into();
        poll.source = source.into();
        let (main, _, _) = run(vec![extract(), poll], vec![START, RUNNING], false).await;
        assert!(main.scripts[1].error.as_ref().unwrap().contains(reason));
        assert!(main.script_variables.is_empty());
    }
}

#[tokio::test]
async fn call_preview_masks_sensitive_fields_but_script_receives_response() {
    let (main, events, _) = run(
        vec![extract(), action("call")],
        vec![
            START,
            (200, r#"{"data":[{"token":"credential","status":"OK"}]}"#),
        ],
        false,
    )
    .await;
    assert!(!events[0].response.contains("credential"));
    assert!(main
        .script_variables
        .iter()
        .any(|item| item.key == "done" && item.value == "OK"));
}
