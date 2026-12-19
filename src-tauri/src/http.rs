use crate::model::{ApiRequest, Pair, ResponseData, Workspace};
use futures_util::StreamExt;
use std::{
    collections::HashMap,
    path::Path,
    time::{Duration, Instant},
};
use tokio::io::AsyncWriteExt;
use tokio_util::sync::CancellationToken;

pub const PREVIEW_LIMIT: usize = 256 * 1024;
pub const RESPONSE_LIMIT: u64 = 100 * 1024 * 1024;

pub fn variables(workspace: &Workspace) -> HashMap<String, String> {
    let mut result = HashMap::new();
    for pair in workspace.globals.iter().chain(
        workspace
            .environments
            .iter()
            .filter(|env| env.id == workspace.active_environment)
            .flat_map(|env| env.variables.iter().chain(env.overrides.iter())),
    ) {
        if pair.enabled && !pair.key.is_empty() {
            result.insert(pair.key.clone(), pair.value.clone());
        }
    }
    result
}

pub fn expand(text: &str, variables: &HashMap<String, String>) -> Result<String, String> {
    let mut output = String::new();
    let mut remaining = text;
    while let Some(start) = remaining.find("{{") {
        output.push_str(&remaining[..start]);
        let tail = &remaining[start + 2..];
        let end = tail.find("}}").ok_or("变量缺少结束符 }}")?;
        let key = tail[..end].trim();
        output.push_str(
            variables
                .get(key)
                .ok_or_else(|| format!("未定义变量：{key}"))?,
        );
        remaining = &tail[end + 2..];
    }
    output.push_str(remaining);
    Ok(output)
}

fn pairs(items: &[Pair], vars: &HashMap<String, String>) -> Result<Vec<(String, String)>, String> {
    items
        .iter()
        .filter(|item| item.enabled && !item.key.is_empty())
        .map(|item| Ok((expand(&item.key, vars)?, expand(&item.value, vars)?)))
        .collect()
}

pub fn request_url(source: &str) -> Result<reqwest::Url, String> {
    let source = source.trim();
    let candidate = if !source.contains("://") {
        reqwest::Url::parse(&format!("http://{source}"))
            .ok()
            .filter(|url| {
                url.host_str().is_some_and(|host| {
                    host.eq_ignore_ascii_case("localhost")
                        || host
                            .trim_matches(['[', ']'])
                            .parse::<std::net::IpAddr>()
                            .is_ok_and(|address| address.is_loopback())
                })
            })
    } else {
        None
    };
    let url = candidate
        .or_else(|| reqwest::Url::parse(source).ok())
        .ok_or("URL 格式不正确，请填写 http:// 或 https:// 地址；本机地址可使用 localhost:端口")?;
    if !["http", "https"].contains(&url.scheme()) || url.host_str().is_none() {
        return Err("仅支持 HTTP 和 HTTPS 地址；本机地址可使用 localhost:端口".into());
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err("请在认证面板设置凭证，不要把密码写进 URL".into());
    }
    Ok(url)
}

pub async fn execute(
    request: &ApiRequest,
    vars: &HashMap<String, String>,
    id: &str,
    cache: &Path,
    client: &reqwest::Client,
    cancel: CancellationToken,
) -> Result<ResponseData, String> {
    let path = cache.join(id);
    let result = send(request, vars, id, Some(&path), client, cancel).await;
    if result.is_err() {
        let _ = tokio::fs::remove_file(path).await;
    }
    result
}

pub async fn send(
    request: &ApiRequest,
    vars: &HashMap<String, String>,
    id: &str,
    path: Option<&Path>,
    client: &reqwest::Client,
    cancel: CancellationToken,
) -> Result<ResponseData, String> {
    if !(1..=300).contains(&request.timeout) {
        return Err("超时必须为 1–300 秒".into());
    }
    let operation = async {
        let started = Instant::now();
        let url = expand(&request.url, vars)?;
        let mut url = request_url(&url)?;
        let query = pairs(&request.query, vars)?;
        if !query.is_empty() {
            url.query_pairs_mut().extend_pairs(query);
        }
        let method =
            reqwest::Method::from_bytes(request.method.as_bytes()).map_err(|_| "HTTP 方法无效")?;
        let mut builder = client
            .request(method, url)
            .timeout(Duration::from_secs(request.timeout.clamp(1, 300)));
        let headers = pairs(&request.headers, vars)?;
        let has_content_type = headers
            .iter()
            .any(|(key, _)| key.eq_ignore_ascii_case("content-type"));
        if request.body_kind == "multipart" && has_content_type {
            return Err(
                "Multipart 的 Content-Type 及 boundary 由客户端生成，请移除手动设置的 Content-Type"
                    .into(),
            );
        }
        if ["basic", "bearer"].contains(&request.auth.kind.as_str())
            && headers
                .iter()
                .any(|(key, _)| key.eq_ignore_ascii_case("authorization"))
        {
            return Err("请勿同时填写 Authorization Header 和认证面板".into());
        }
        for (key, value) in headers {
            let name = reqwest::header::HeaderName::from_bytes(key.as_bytes())
                .map_err(|_| format!("无效 Header 名称：{key}"))?;
            let value = reqwest::header::HeaderValue::from_str(&value)
                .map_err(|_| format!("Header 值包含非法字符：{key}"))?;
            builder = builder.header(name, value);
        }
        match request.auth.kind.as_str() {
            "none" => {}
            "bearer" => builder = builder.bearer_auth(expand(&request.auth.token, vars)?),
            "basic" => {
                builder = builder.basic_auth(
                    expand(&request.auth.username, vars)?,
                    Some(expand(&request.auth.password, vars)?),
                )
            }
            "apiKey" => {
                let key = expand(&request.auth.key, vars)?;
                let value = expand(&request.auth.value, vars)?;
                if request.auth.location == "query" {
                    builder = builder.query(&[(key, value)]);
                } else {
                    builder = builder.header(key, value);
                }
            }
            _ => return Err("不支持的认证方式".into()),
        }
        match request.body_kind.as_str() {
            "none" => {}
            "json" => {
                let body = expand(&request.body, vars)?;
                serde_json::from_str::<serde_json::Value>(&body).map_err(|error| {
                    format!(
                        "JSON 请求体无效（第 {} 行，第 {} 列）",
                        error.line(),
                        error.column()
                    )
                })?;
                if !has_content_type {
                    builder = builder.header("Content-Type", "application/json");
                }
                builder = builder.body(body);
            }
            "text" => builder = builder.body(expand(&request.body, vars)?),
            "form" => builder = builder.form(&pairs(&request.form, vars)?),
            "multipart" => {
                let mut form = reqwest::multipart::Form::new();
                for pair in request
                    .form
                    .iter()
                    .filter(|pair| pair.enabled && !pair.key.is_empty())
                {
                    let name = expand(&pair.key, vars)?;
                    let value = expand(&pair.value, vars)?;
                    if pair.file {
                        let file = tokio::fs::File::open(&value)
                            .await
                            .map_err(|_| format!("无法读取上传文件：{}", pair.key))?;
                        let length = file
                            .metadata()
                            .await
                            .map_err(|error| error.to_string())?
                            .len();
                        let filename = Path::new(&value)
                            .file_name()
                            .and_then(|name| name.to_str())
                            .unwrap_or("upload")
                            .to_owned();
                        let stream = tokio_util::io::ReaderStream::new(file);
                        let part = reqwest::multipart::Part::stream_with_length(
                            reqwest::Body::wrap_stream(stream),
                            length,
                        )
                        .file_name(filename);
                        form = form.part(name, part);
                    } else {
                        form = form.text(name, value);
                    }
                }
                builder = builder.multipart(form);
            }
            _ => return Err("不支持的请求体类型".into()),
        }
        let built = builder.build().map_err(network_error)?;
        let body = built.body().and_then(|body| body.as_bytes());
        let mut actual_request = crate::model::ActualRequest {
            method: built.method().to_string(),
            url: built.url().to_string(),
            final_url: String::new(),
            headers: built
                .headers()
                .iter()
                .map(|(name, value)| {
                    (
                        name.to_string(),
                        value.to_str().unwrap_or("[非文本 Header]").to_owned(),
                    )
                })
                .collect(),
            body: body
                .filter(|bytes| bytes.len() <= PREVIEW_LIMIT)
                .map(|bytes| String::from_utf8_lossy(bytes).into_owned()),
            body_unavailable: built.body().is_some()
                && body.is_none_or(|bytes| bytes.len() > PREVIEW_LIMIT),
            timeout: request.timeout,
            redirects: request.redirects,
        };
        let response = client.execute(built).await.map_err(network_error)?;
        actual_request.final_url = response.url().to_string();
        let status = response.status().as_u16();
        let headers = response
            .headers()
            .iter()
            .map(|(name, value)| {
                (
                    name.to_string(),
                    value.to_str().unwrap_or("[非文本 Header]").to_owned(),
                )
            })
            .collect();
        let content_type = response
            .headers()
            .get("content-type")
            .and_then(|value| value.to_str().ok())
            .unwrap_or("");
        let mut binary = !(content_type.is_empty()
            || content_type.starts_with("text/")
            || content_type.contains("json")
            || content_type.contains("xml")
            || content_type.contains("javascript")
            || content_type.contains("x-www-form-urlencoded"));
        binary |= response
            .headers()
            .get("content-encoding")
            .is_some_and(|value| value != "identity");
        if response
            .content_length()
            .is_some_and(|size| size > RESPONSE_LIMIT)
        {
            return Err("响应超过 100 MiB 上限，请使用专用下载工具".into());
        }
        let mut file = match path {
            Some(path) => Some(
                tokio::fs::File::create(path)
                    .await
                    .map_err(|error| error.to_string())?,
            ),
            None => None,
        };
        let mut stream = response.bytes_stream();
        let mut size = 0u64;
        let mut preview = Vec::new();
        while let Some(chunk) = stream.next().await {
            let chunk = chunk.map_err(network_error)?;
            size += chunk.len() as u64;
            if size > RESPONSE_LIMIT {
                return Err("响应超过 100 MiB 上限，已停止接收".into());
            }
            if let Some(file) = &mut file {
                file.write_all(&chunk)
                    .await
                    .map_err(|error| error.to_string())?;
            } else if size > PREVIEW_LIMIT as u64 {
                return Err("子接口响应超过 256 KiB，已停止处理".into());
            }
            let take = chunk.len().min(PREVIEW_LIMIT - preview.len());
            preview.extend_from_slice(&chunk[..take]);
        }
        if let Some(mut file) = file {
            file.flush().await.map_err(|error| error.to_string())?;
        }
        binary |= preview.contains(&0);
        Ok(ResponseData {
            actual_request: Some(actual_request),
            scripts: vec![],
            script_variables: vec![],
            id: id.into(),
            status,
            elapsed: started.elapsed().as_millis() as u64,
            size,
            headers,
            preview: if binary {
                String::new()
            } else {
                String::from_utf8_lossy(&preview).into_owned()
            },
            truncated: size > PREVIEW_LIMIT as u64,
            binary,
        })
    };
    tokio::select! {
        biased;
        _ = cancel.cancelled() => Err("请求已取消".into()),
        result = tokio::time::timeout(Duration::from_secs(request.timeout.clamp(1, 300)), operation) => result.unwrap_or_else(|_| Err("请求超时".into())),
    }
}

fn network_error(error: reqwest::Error) -> String {
    if error.is_timeout() {
        "请求超时".into()
    } else if error.is_connect() {
        "连接失败，请检查地址、网络、代理及 TLS 证书".into()
    } else {
        format!("请求失败：{}", error.without_url())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};

    fn request(url: String) -> ApiRequest {
        serde_json::from_value(serde_json::json!({"id":"test","name":"test","folder":"test","method":"GET","url":url,"description":"","query":[],"headers":[],"bodyKind":"none","body":"","form":[],"auth":{"kind":"none","token":"","username":"","password":"","key":"X-API-Key","value":"","location":"header"},"timeout":5,"redirects":false})).unwrap()
    }

    fn server(response: Vec<u8>, delay: Duration) -> (String, std::sync::mpsc::Receiver<String>) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let (sender, receiver) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(3)))
                .unwrap();
            let mut data = Vec::new();
            let mut buffer = [0; 4096];
            loop {
                let length = stream.read(&mut buffer).unwrap_or(0);
                if length == 0 {
                    break;
                }
                data.extend_from_slice(&buffer[..length]);
                if let Some(end) = data.windows(4).position(|part| part == b"\r\n\r\n") {
                    let header = String::from_utf8_lossy(&data[..end]).to_lowercase();
                    let body_length = header
                        .lines()
                        .find_map(|line| line.strip_prefix("content-length: "))
                        .and_then(|value| value.parse::<usize>().ok())
                        .unwrap_or(0);
                    if data.len() >= end + 4 + body_length {
                        break;
                    }
                }
            }
            let _ = sender.send(String::from_utf8_lossy(&data).into_owned());
            std::thread::sleep(delay);
            let _ = stream.write_all(&response);
        });
        (format!("http://{address}/echo"), receiver)
    }

    fn client() -> reqwest::Client {
        reqwest::Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .unwrap()
    }
    #[test]
    fn variable_replacement_is_single_pass_and_requires_defined_names() {
        let vars = HashMap::from([
            ("baseUrl".into(), "http://localhost".into()),
            ("token".into(), "{{literal}}".into()),
        ]);
        assert_eq!(
            expand("{{ baseUrl }}/{{token}}", &vars).unwrap(),
            "http://localhost/{{literal}}"
        );
        assert!(expand("{{missing}}", &vars).is_err());
        assert!(expand("{{baseUrl", &vars).is_err());
    }

    #[test]
    fn local_urls_allow_missing_scheme_without_weakening_validation() {
        for source in [
            "localhost",
            "localhost:8080/api?q=1",
            "127.0.0.1:3000/",
            "[::1]:8080/api",
            " LOCALHOST:8080/api ",
        ] {
            let url = request_url(source).unwrap();
            assert_eq!(url.scheme(), "http");
            assert!(url.host_str().is_some());
        }
        assert_eq!(
            request_url("https://localhost:8443/api").unwrap().as_str(),
            "https://localhost:8443/api"
        );
        for source in [
            "",
            "/api",
            "localhost:99999",
            "localhost.evil.test:8080",
            "ftp://localhost/file",
            "file:///etc/passwd",
            "http://user:password@localhost:8080",
            "user:password@localhost:8080",
        ] {
            assert!(
                request_url(source).is_err(),
                "unexpected valid URL: {source}"
            );
        }
    }

    #[tokio::test]
    async fn sends_schemeless_loopback_url_from_environment() {
        let (url, received) = server(
            b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nOK".to_vec(),
            Duration::ZERO,
        );
        let root = tempfile::tempdir().unwrap();
        let response = execute(
            &request("{{baseUrl}}".into()),
            &HashMap::from([(
                "baseUrl".into(),
                url.trim_start_matches("http://").to_string(),
            )]),
            "local",
            root.path(),
            &client(),
            CancellationToken::new(),
        )
        .await
        .unwrap();
        assert_eq!(response.status, 200);
        assert!(received
            .recv_timeout(Duration::from_secs(1))
            .unwrap()
            .contains("GET /echo HTTP/1.1"));
    }

    #[tokio::test]
    async fn sends_resolved_json_query_and_basic_auth_and_keeps_raw_response() {
        let (url, received) = server(b"HTTP/1.1 201 Created\r\nContent-Type: application/json\r\nContent-Length: 11\r\n\r\n{\"ok\":true}".to_vec(), Duration::ZERO);
        let mut request = request(url);
        request.method = "POST".into();
        request.body_kind = "json".into();
        request.body = "{\"name\":\"{{name}}\"}".into();
        request.query.push(Pair {
            key: "q".into(),
            value: "hello world&".into(),
            enabled: true,
            name: String::new(),
            default_value: String::new(),
            description: String::new(),
            secret: false,
            file: false,
        });
        request.auth.kind = "basic".into();
        request.auth.username = "user".into();
        request.auth.password = "pass".into();
        let root = tempfile::tempdir().unwrap();
        let response = execute(
            &request,
            &HashMap::from([("name".into(), "Ada".into())]),
            "test",
            root.path(),
            &client(),
            CancellationToken::new(),
        )
        .await
        .unwrap();
        let wire = received.recv_timeout(Duration::from_secs(1)).unwrap();
        let actual = response.actual_request.as_ref().unwrap();
        assert_eq!(actual.method, "POST");
        assert!(actual.url.ends_with("/echo?q=hello+world%26"));
        assert_eq!(actual.body.as_deref(), Some("{\"name\":\"Ada\"}"));
        assert!(!actual.body_unavailable);
        assert!(actual
            .headers
            .iter()
            .any(|(name, value)| name == "authorization" && value == "Basic dXNlcjpwYXNz"));
        assert!(wire.starts_with("POST /echo?q=hello+world%26 HTTP/1.1"));
        assert!(wire.contains("authorization: Basic dXNlcjpwYXNz"));
        assert!(wire.ends_with("{\"name\":\"Ada\"}"));
        assert_eq!(response.status, 201);
        assert_eq!(
            std::fs::read_to_string(root.path().join("test")).unwrap(),
            response.preview
        );
    }

    #[tokio::test]
    async fn streams_large_responses_with_bounded_preview() {
        let body = vec![b'x'; PREVIEW_LIMIT * 3];
        let mut raw = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: {}\r\n\r\n",
            body.len()
        )
        .into_bytes();
        raw.extend(&body);
        let (url, _) = server(raw, Duration::ZERO);
        let root = tempfile::tempdir().unwrap();
        let response = execute(
            &request(url),
            &HashMap::new(),
            "large",
            root.path(),
            &client(),
            CancellationToken::new(),
        )
        .await
        .unwrap();
        assert_eq!(response.preview.len(), PREVIEW_LIMIT);
        assert_eq!(response.size as usize, body.len());
        assert!(response.truncated);
        assert_eq!(
            std::fs::metadata(root.path().join("large")).unwrap().len(),
            body.len() as u64
        );
    }

    #[tokio::test]
    async fn cancellation_and_timeout_remove_partial_files() {
        let root = tempfile::tempdir().unwrap();
        for cancelled in [true, false] {
            let (url, _) = server(
                b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n".to_vec(),
                Duration::from_secs(2),
            );
            let mut request = request(url);
            request.timeout = 1;
            let token = CancellationToken::new();
            if cancelled {
                let task_token = token.clone();
                tokio::spawn(async move {
                    tokio::time::sleep(Duration::from_millis(30)).await;
                    task_token.cancel();
                });
            }
            let error = execute(
                &request,
                &HashMap::new(),
                "cancel",
                root.path(),
                &client(),
                token,
            )
            .await
            .unwrap_err();
            assert!(error.contains(if cancelled { "取消" } else { "超时" }));
            assert!(!root.path().join("cancel").exists());
        }
    }

    #[tokio::test]
    async fn multipart_streams_file_and_preserves_field_names() {
        let root = tempfile::tempdir().unwrap();
        let upload = root.path().join("sample.txt");
        std::fs::write(&upload, "file contents").unwrap();
        let (url, received) = server(
            b"HTTP/1.1 204 No Content\r\nContent-Length: 0\r\n\r\n".to_vec(),
            Duration::ZERO,
        );
        let mut request = request(url);
        request.method = "POST".into();
        request.body_kind = "multipart".into();
        request.form.push(Pair {
            key: "attachment".into(),
            value: upload.to_string_lossy().into_owned(),
            enabled: true,
            name: String::new(),
            default_value: String::new(),
            description: String::new(),
            secret: false,
            file: true,
        });
        execute(
            &request,
            &HashMap::new(),
            "upload",
            root.path(),
            &client(),
            CancellationToken::new(),
        )
        .await
        .unwrap();
        let wire = received.recv_timeout(Duration::from_secs(1)).unwrap();
        assert!(wire.contains("multipart/form-data; boundary="));
        assert!(wire.contains("name=\"attachment\"; filename=\"sample.txt\""));
        assert!(wire.contains("file contents"));
    }

    #[tokio::test]
    async fn redirect_policy_and_size_guard_are_enforced() {
        let root = tempfile::tempdir().unwrap();
        let (url, _) = server(
            b"HTTP/1.1 302 Found\r\nLocation: /next\r\nContent-Length: 0\r\n\r\n".to_vec(),
            Duration::ZERO,
        );
        assert_eq!(
            execute(
                &request(url),
                &HashMap::new(),
                "redirect",
                root.path(),
                &client(),
                CancellationToken::new()
            )
            .await
            .unwrap()
            .status,
            302
        );
        let (url, _) = server(
            format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n",
                RESPONSE_LIMIT + 1
            )
            .into_bytes(),
            Duration::ZERO,
        );
        assert!(execute(
            &request(url),
            &HashMap::new(),
            "oversize",
            root.path(),
            &client(),
            CancellationToken::new()
        )
        .await
        .unwrap_err()
        .contains("100 MiB"));
        assert!(!root.path().join("oversize").exists());
    }
}
