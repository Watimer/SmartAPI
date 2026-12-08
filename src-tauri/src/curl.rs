use crate::{
    http,
    model::{ApiRequest, Workspace},
};

fn quote(value: &str) -> Result<String, String> {
    if value.contains('\0') {
        return Err("Shell 参数不能包含 NUL 字符".into());
    }
    Ok(format!("'{}'", value.replace('\'', "'\"'\"'")))
}

pub fn script(request: &ApiRequest, workspace: &Workspace) -> Result<String, String> {
    Ok(format!(
        "#!/bin/sh\nset -eu\n\n{}\n",
        export(request, workspace)?
    ))
}

pub fn save_script(
    request: &ApiRequest,
    workspace: &Workspace,
    destination: &std::path::Path,
) -> Result<(), String> {
    use std::{
        io::Write,
        os::unix::fs::{OpenOptionsExt, PermissionsExt},
    };
    let source = script(request, workspace)?;
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(destination)
        .map_err(|error| error.to_string())?;
    file.write_all(source.as_bytes())
        .map_err(|error| error.to_string())?;
    file.set_permissions(std::fs::Permissions::from_mode(0o700))
        .map_err(|error| error.to_string())?;
    Ok(())
}

pub fn export(request: &ApiRequest, workspace: &Workspace) -> Result<String, String> {
    let variables = http::variables(workspace);
    let expand = |value: &str| http::expand(value, &variables);
    let mut url = http::request_url(&expand(&request.url)?)?;
    for pair in request
        .query
        .iter()
        .filter(|pair| pair.enabled && !pair.key.is_empty())
    {
        url.query_pairs_mut()
            .append_pair(&expand(&pair.key)?, &expand(&pair.value)?);
    }
    let mut args = vec!["curl --globoff".to_string()];
    if request.method == "HEAD" {
        if request.body_kind != "none" {
            return Err("携带请求体的 HEAD 暂不支持导出 cURL".into());
        }
        args.push("--head".into());
    } else {
        args.push(format!("--request {}", quote(&request.method)?));
    }
    args.push(format!("--max-time {}", request.timeout.clamp(1, 300)));
    if request.redirects {
        args.push("--location --max-redirs 10".into());
    }
    let mut has_content_type = false;
    for pair in request
        .headers
        .iter()
        .filter(|pair| pair.enabled && !pair.key.is_empty())
    {
        let key = expand(&pair.key)?;
        has_content_type |= key.eq_ignore_ascii_case("content-type");
        if key.eq_ignore_ascii_case("authorization")
            && ["bearer", "basic"].contains(&request.auth.kind.as_str())
        {
            return Err("请勿同时填写 Authorization Header 与认证面板".into());
        }
        let value = expand(&pair.value)?;
        let header = if value.is_empty() {
            format!("{key};")
        } else {
            format!("{key}: {value}")
        };
        args.push(format!("--header {}", quote(&header)?));
    }
    match request.auth.kind.as_str() {
        "none" => {}
        "basic" => args.push(format!(
            "--basic --user {}",
            quote(&format!(
                "{}:{}",
                expand(&request.auth.username)?,
                expand(&request.auth.password)?
            ))?
        )),
        "bearer" => args.push(format!(
            "--header {}",
            quote(&format!(
                "Authorization: Bearer {}",
                expand(&request.auth.token)?
            ))?
        )),
        "apiKey" => {
            let key = expand(&request.auth.key)?;
            let value = expand(&request.auth.value)?;
            if request.auth.location == "query" {
                url.query_pairs_mut().append_pair(&key, &value);
            } else {
                args.push(format!("--header {}", quote(&format!("{key}: {value}"))?));
            }
        }
        _ => return Err("不支持的认证方式".into()),
    }
    match request.body_kind.as_str() {
        "none" => {}
        "json" | "text" => {
            let body = expand(&request.body)?;
            if request.body_kind == "json" {
                serde_json::from_str::<serde_json::Value>(&body).map_err(|_| "JSON 请求体无效")?;
            }
            if !has_content_type {
                args.push(
                    if request.body_kind == "json" {
                        "--header 'Content-Type: application/json'"
                    } else {
                        "--header 'Content-Type:'"
                    }
                    .into(),
                );
            }
            args.push(format!("--data-raw {}", quote(&body)?));
        }
        "form" => {
            let mut form = reqwest::Url::parse("http://localhost").unwrap();
            for pair in request
                .form
                .iter()
                .filter(|pair| pair.enabled && !pair.key.is_empty())
            {
                form.query_pairs_mut()
                    .append_pair(&expand(&pair.key)?, &expand(&pair.value)?);
            }
            args.push(format!("--data-raw {}", quote(form.query().unwrap_or(""))?));
        }
        "multipart" => {
            if has_content_type {
                return Err("Multipart 请移除手动 Content-Type".into());
            }
            for pair in request
                .form
                .iter()
                .filter(|pair| pair.enabled && !pair.key.is_empty())
            {
                let key = expand(&pair.key)?;
                let value = expand(&pair.value)?;
                if key.contains(['=', ';', '"', '\r', '\n']) {
                    return Err("此 Multipart 字段名无法无损导出 cURL".into());
                }
                if pair.file {
                    let path = value.replace('\\', "\\\\").replace('"', "\\\"");
                    args.push(format!("--form {}", quote(&format!("{key}=@\"{path}\""))?));
                } else {
                    args.push(format!(
                        "--form-string {}",
                        quote(&format!("{key}={value}"))?
                    ));
                }
            }
        }
        _ => return Err("不支持的请求体类型".into()),
    }
    url.set_fragment(None);
    args.push(format!("--url {}", quote(url.as_str())?));
    Ok(args.join(" \\\n  "))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn quoting_preserves_shell_metacharacters() {
        let value = "a'b $(printf injected) `pwd`\nline";
        let script = format!("printf %s {}", quote(value).unwrap());
        let output = std::process::Command::new("/bin/zsh")
            .args(["-f", "-c", &script])
            .output()
            .unwrap();
        assert_eq!(String::from_utf8(output.stdout).unwrap(), value);
        assert!(quote("\0").is_err());
    }

    #[tokio::test]
    async fn exported_curl_sends_real_resolved_request() {
        use tokio::{
            io::{AsyncReadExt, AsyncWriteExt},
            net::TcpListener,
        };
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap().to_string();
        let server = tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut data = Vec::new();
            let mut chunk = [0; 4096];
            loop {
                let count = stream.read(&mut chunk).await.unwrap();
                assert_ne!(count, 0);
                data.extend_from_slice(&chunk[..count]);
                if String::from_utf8_lossy(&data).ends_with("{\"name\":\"O'Reilly $(pwd)\"}") {
                    break;
                }
            }
            let text = String::from_utf8_lossy(&data);
            assert!(text.contains("POST /echo?tag=a+b&tag=c HTTP/1.1"));
            assert!(text.contains("Authorization: Bearer fake-fixture-token"));
            stream
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nOK")
                .await
                .unwrap();
        });
        let request: ApiRequest = serde_json::from_value(serde_json::json!({"id":"test","name":"test","folder":"test","method":"POST","url":"{{baseUrl}}/echo","description":"","query":[{"key":"tag","value":"a b","enabled":true},{"key":"tag","value":"c","enabled":true},{"key":"skip","value":"x","enabled":false}],"headers":[],"bodyKind":"json","body":"{\"name\":\"O'Reilly $(pwd)\"}","form":[],"auth":{"kind":"bearer","token":"{{token}}","username":"","password":"","key":"","value":"","location":"header"},"timeout":5,"redirects":false})).unwrap();
        let workspace: Workspace = serde_json::from_value(serde_json::json!({"version":1,"folders":[],"requests":[],"globals":[{"key":"baseUrl","value":address,"enabled":true},{"key":"token","value":"fake-fixture-token","enabled":true}],"environments":[],"activeEnvironment":""})).unwrap();
        use std::os::unix::fs::PermissionsExt;
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("request.sh");
        save_script(&request, &workspace, &path).unwrap();
        let source = std::fs::read_to_string(&path).unwrap();
        assert!(source.starts_with("#!/bin/sh\nset -eu\n"));
        assert_eq!(source, script(&request, &workspace).unwrap());
        assert_eq!(
            std::fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o700
        );
        let output =
            tokio::task::spawn_blocking(move || std::process::Command::new(path).output().unwrap())
                .await
                .unwrap();
        assert!(output.status.success());
        assert_eq!(output.stdout, b"OK");
        tokio::time::timeout(std::time::Duration::from_secs(5), server)
            .await
            .unwrap()
            .unwrap();
    }
}
