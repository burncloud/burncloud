#![allow(
    clippy::disallowed_types,
    reason = "运行时 HTTP 测试需在协议边界检查动态 JSON 字节"
)]

use super::*;
use serde_json::{json, Value};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};

#[tokio::test]
async fn runtime_context_budget_uses_slots_template_and_tokenizer_with_utf8() {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("监听");
    let endpoint = format!("http://{}", listener.local_addr().expect("地址"));
    let server = tokio::spawn(async move {
        let mut requests = Vec::<(String, Value)>::new();
        for _ in 0..3 {
            let (mut stream, _) = listener.accept().await.expect("请求");
            let mut bytes = Vec::new();
            let mut chunk = [0; 2048];
            let header_end = loop {
                let count = stream.read(&mut chunk).await.expect("读取请求");
                assert!(count > 0, "请求头必须到达");
                bytes.extend_from_slice(&chunk[..count]);
                if let Some(position) = bytes.windows(4).position(|window| window == b"\r\n\r\n") {
                    break position + 4;
                }
            };
            let headers = String::from_utf8(bytes[..header_end].to_vec()).expect("请求头 UTF-8");
            let content_length = headers
                .lines()
                .find_map(|line| {
                    let (name, value) = line.split_once(':')?;
                    name.eq_ignore_ascii_case("content-length")
                        .then(|| value.trim().parse::<usize>().expect("Content-Length"))
                })
                .unwrap_or_default();
            while bytes.len() < header_end + content_length {
                let count = stream.read(&mut chunk).await.expect("读取请求体");
                assert!(count > 0, "请求体必须完整");
                bytes.extend_from_slice(&chunk[..count]);
            }
            let path = headers
                .lines()
                .next()
                .and_then(|line| line.split_whitespace().nth(1))
                .expect("请求路径")
                .to_owned();
            let body = if content_length == 0 {
                Value::Null
            } else {
                serde_json::from_slice::<Value>(&bytes[header_end..header_end + content_length])
                    .expect("请求体必须是有效 UTF-8 JSON")
            };
            let response_body = match path.as_str() {
                "/slots" => json!([{"n_ctx":8192},{"n_ctx":6144}]).to_string(),
                "/apply-template" => {
                    assert_eq!(body["messages"][0]["content"], "你好🙂");
                    json!({"prompt":"compiled-template:你好🙂"}).to_string()
                }
                "/tokenize" => {
                    assert_eq!(body["content"], "compiled-template:你好🙂");
                    assert_eq!(body["add_special"], false);
                    assert_eq!(body["parse_special"], true);
                    json!({"tokens":[1,2,3,4]}).to_string()
                }
                _ => panic!("unexpected runtime path: {path}"),
            };
            requests.push((path.clone(), body));
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{response_body}",
                response_body.len()
            );
            stream.write_all(response.as_bytes()).await.expect("响应");
        }
        requests
    });

    let messages = [ContextMessage {
        role: "user".into(),
        content: "你好🙂".into(),
    }];
    let budget = query_runtime_context_budget(&endpoint, &messages)
        .await
        .expect("上下文预算");
    assert_eq!(budget.n_ctx, 6144);
    assert_eq!(budget.input_tokens, 4);
    let requests = server.await.expect("运行时请求记录");
    assert_eq!(
        requests
            .iter()
            .map(|(path, _)| path.as_str())
            .collect::<Vec<_>>(),
        vec!["/slots", "/apply-template", "/tokenize"]
    );
}
