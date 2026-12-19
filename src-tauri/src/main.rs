mod actions;
mod curl;
mod execution;
mod http;
mod model;
mod scripts;
mod store;

use model::{ApiRequest, Draft, HistoryEntry, Project, ResponseData, Workspace};
use std::{
    collections::HashMap,
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};
use tauri::{Manager, State};
use tokio::io::AsyncReadExt;
use tokio_util::sync::CancellationToken;

struct AppState {
    store: store::Store,
    tasks: Mutex<HashMap<String, CancellationToken>>,
    clients: [reqwest::Client; 2],
}

#[tauri::command]
fn generate_curl_script(request: ApiRequest, workspace: Workspace) -> Result<String, String> {
    curl::script(&request, &workspace)
}

#[tauri::command]
async fn save_curl_script(
    request: ApiRequest,
    workspace: Workspace,
    destination: String,
) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        curl::save_script(&request, &workspace, std::path::Path::new(&destination))
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
async fn load_workspace(
    state: State<'_, AppState>,
    project_id: String,
) -> Result<Option<Workspace>, String> {
    state.store.load(&project_id)
}

#[tauri::command]
async fn projects(state: State<'_, AppState>) -> Result<Vec<Project>, String> {
    state.store.projects()
}

#[tauri::command]
async fn edit_project(
    state: State<'_, AppState>,
    project: Project,
    create: bool,
) -> Result<(), String> {
    state.store.edit_project(&project, create)
}

#[tauri::command]
async fn delete_project(state: State<'_, AppState>, project_id: String) -> Result<(), String> {
    let tasks = state.tasks.lock().map_err(|error| error.to_string())?;
    if !tasks.is_empty() { return Err("请等待或取消正在执行的请求后再删除项目".into()); }
    state.store.delete_project(&project_id)
}

#[tauri::command]
async fn save_workspace(
    state: State<'_, AppState>,
    project_id: String,
    workspace: Workspace,
) -> Result<(), String> {
    state.store.save(&project_id, &workspace)
}

#[tauri::command]
fn save_draft(
    state: State<'_, AppState>,
    project_id: String,
    request: ApiRequest,
) -> Result<(), String> {
    state.store.save_draft(&project_id, &request)
}

#[tauri::command]
fn load_drafts(state: State<'_, AppState>, project_id: String) -> Result<Vec<Draft>, String> {
    state.store.drafts(&project_id)
}

#[tauri::command]
fn delete_draft(
    state: State<'_, AppState>,
    project_id: String,
    id: String,
) -> Result<(), String> {
    state.store.delete_draft(&project_id, &id)
}

#[tauri::command]
async fn history(
    state: State<'_, AppState>,
    project_id: String,
    offset: u32,
) -> Result<Vec<HistoryEntry>, String> {
    state.store.history(&project_id, offset)
}

#[tauri::command]
async fn delete_history(
    state: State<'_, AppState>,
    project_id: String,
    id: Option<String>,
) -> Result<(), String> {
    state.store.delete_history(&project_id, id)
}

#[tauri::command]
async fn send_request(
    state: State<'_, AppState>,
    request: ApiRequest,
    workspace: Workspace,
    project_id: String,
    id: String,
    on_progress: tauri::ipc::Channel<actions::Progress>,
) -> Result<ResponseData, String> {
    uuid::Uuid::parse_str(&id).map_err(|_| "无效请求标识")?;
    let cancel = CancellationToken::new();
    {
        let mut tasks = state.tasks.lock().map_err(|error| error.to_string())?;
        if !state.store.projects()?.iter().any(|project| project.id == project_id) {
            return Err("项目不存在".into());
        }
        if tasks.len() >= 4 {
            return Err("最多同时发送 4 个请求".into());
        }
        if tasks.contains_key(&id) {
            return Err("请求标识重复".into());
        }
        tasks.insert(id.clone(), cancel.clone());
    }
    let cancel_state = cancel.clone();
    let response = execution::execute(
        request.clone(),
        &workspace,
        &id,
        &state.store.cache,
        &state.clients,
        cancel,
        &|event| { let _ = on_progress.send(event); },
    )
    .await;
    let outcome = match response {
        Ok(response) => {
            let mut summary = response.clone();
            summary.preview.clear();
            summary.scripts.clear();
            summary.actual_request = None;
            summary.script_variables.clear();
            let entry = HistoryEntry {
                id: id.clone(),
                created: history_timestamp(),
                request,
                response: summary,
                outcome: response_outcome(&response),
                error: None,
            };
            match state.store.add_history(&project_id, &entry) {
                Ok(()) => Ok(response),
                Err(error) => {
                    let _ = tokio::fs::remove_file(state.store.cache.join(&id)).await;
                    Err(format!(
                        "请求已完成，但历史保存失败（请勿直接重试写操作）：{error}"
                    ))
                }
            }
        }
        Err(error) => {
            let outcome = if cancel_state.is_cancelled() || error.contains("取消") {
                "cancelled"
            } else if error.contains("超时") {
                "timeout"
            } else {
                "error"
            };
            let entry = HistoryEntry {
                id: id.clone(),
                created: history_timestamp(),
                request,
                response: failed_response(&id),
                outcome: outcome.into(),
                error: Some(error.clone()),
            };
            match state.store.add_history(&project_id, &entry) {
                Ok(()) => Err(error),
                Err(history_error) => Err(format!(
                    "{error}（历史保存失败：{history_error}）"
                )),
            }
        }
    };
    state
        .tasks
        .lock()
        .map_err(|error| error.to_string())?
        .remove(&id);
    outcome
}

fn history_timestamp() -> String {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
        .to_string()
}

fn response_outcome(response: &ResponseData) -> String {
    if response
        .scripts
        .iter()
        .any(|report| report.error.is_some() || report.assertions.iter().any(|item| !item.passed))
    {
        "script_error".into()
    } else if response.status >= 400 {
        "http_error".into()
    } else {
        "success".into()
    }
}

fn failed_response(id: &str) -> ResponseData {
    ResponseData {
        actual_request: None,
        id: id.into(),
        status: 0,
        elapsed: 0,
        size: 0,
        headers: vec![],
        preview: String::new(),
        truncated: false,
        binary: false,
        scripts: vec![],
        script_variables: vec![],
    }
}

#[tauri::command]
fn cancel_request(state: State<'_, AppState>, id: String) -> Result<(), String> {
    if let Some(cancel) = state
        .tasks
        .lock()
        .map_err(|error| error.to_string())?
        .get(&id)
    {
        cancel.cancel();
    }
    Ok(())
}

#[tauri::command]
async fn read_response(
    state: State<'_, AppState>,
    project_id: String,
    id: String,
) -> Result<String, String> {
    state.store.check_response(&project_id, &id)?;
    let file = tokio::fs::File::open(state.store.cache.join(id))
        .await
        .map_err(|_| "响应缓存已清理")?;
    let mut bytes = Vec::new();
    file.take(http::PREVIEW_LIMIT as u64)
        .read_to_end(&mut bytes)
        .await
        .map_err(|error| error.to_string())?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

#[tauri::command]
async fn download_response(
    state: State<'_, AppState>,
    project_id: String,
    id: String,
    destination: String,
) -> Result<(), String> {
    state.store.check_response(&project_id, &id)?;
    tokio::fs::copy(state.store.cache.join(id), destination)
        .await
        .map_err(|error| error.to_string())?;
    Ok(())
}

#[tauri::command]
async fn read_import(path: String) -> Result<String, String> {
    let file = tokio::fs::File::open(path)
        .await
        .map_err(|error| error.to_string())?;
    let mut bytes = Vec::new();
    file.take(10 * 1024 * 1024 + 1)
        .read_to_end(&mut bytes)
        .await
        .map_err(|error| error.to_string())?;
    if bytes.len() > 10 * 1024 * 1024 {
        return Err("导入文件超过 10 MiB 上限".into());
    }
    String::from_utf8(bytes).map_err(|_| "文件必须是 UTF-8 文本".into())
}

#[tauri::command]
async fn export_workspace(workspace: Workspace, destination: String) -> Result<(), String> {
    let mut value = serde_json::to_value(workspace).map_err(|error| error.to_string())?;
    model::visit_secrets(&mut value, &mut |text| {
        text.clear();
        Ok(())
    })?;
    let data = serde_json::to_vec_pretty(&value).map_err(|error| error.to_string())?;
    tokio::fs::write(destination, data)
        .await
        .map_err(|error| error.to_string())
}

#[tauri::command]
async fn export_documentation(source: String, destination: String) -> Result<(), String> {
    if source.len() > 20 * 1024 * 1024 {
        return Err("文档超过 20 MiB 上限".into());
    }
    tokio::fs::write(destination, source)
        .await
        .map_err(|error| error.to_string())
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let root = app.path().app_data_dir()?;
            let store = store::Store::open(&root).map_err(std::io::Error::other)?;
            let make_client = |redirects| {
                reqwest::Client::builder()
                    .redirect(if redirects {
                        reqwest::redirect::Policy::limited(10)
                    } else {
                        reqwest::redirect::Policy::none()
                    })
                    .pool_max_idle_per_host(4)
                    .pool_idle_timeout(std::time::Duration::from_secs(60))
                    .build()
            };
            app.manage(AppState {
                store,
                tasks: Mutex::new(HashMap::new()),
                clients: [make_client(false)?, make_client(true)?],
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            load_workspace,
            projects,
            edit_project,
            delete_project,
            save_workspace,
            save_draft,
            load_drafts,
            delete_draft,
            history,
            delete_history,
            send_request,
            generate_curl_script,
            save_curl_script,
            cancel_request,
            read_response,
            download_response,
            read_import,
            export_workspace,
            export_documentation
        ])
        .run(tauri::generate_context!())
        .expect("无法启动 SmartAPI");
}
