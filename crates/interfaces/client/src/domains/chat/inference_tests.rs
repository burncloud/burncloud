#![allow(
    clippy::disallowed_types,
    reason = "推理测试在 HTTP 协议边界捕获和断言 JSON 请求体"
)]

use super::*;

#[test]
fn only_local_model_capacity_503_is_classified_as_local_busy() {
    let local_busy = SseError {
        code: Some("local_model_busy".into()),
        rejected_by: None,
    };
    let scheduler_busy = SseError {
        code: Some("no_available_channels".into()),
        rejected_by: Some("scheduler".into()),
    };

    assert!(is_local_model_busy(
        reqwest::StatusCode::SERVICE_UNAVAILABLE,
        Some(&local_busy)
    ));
    assert!(!is_local_model_busy(
        reqwest::StatusCode::SERVICE_UNAVAILABLE,
        Some(&scheduler_busy)
    ));
    assert!(!is_local_model_busy(
        reqwest::StatusCode::BAD_GATEWAY,
        Some(&local_busy)
    ));
}

async fn read_test_json_request(stream: &mut tokio::net::TcpStream) -> (String, serde_json::Value) {
    use tokio::io::AsyncReadExt;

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
        let count = stream.read(&mut chunk).await.expect("读取 JSON 请求体");
        assert!(count > 0, "JSON 请求体必须完整");
        bytes.extend_from_slice(&chunk[..count]);
    }
    let path = headers
        .lines()
        .next()
        .and_then(|line| line.split_whitespace().nth(1))
        .expect("请求路径")
        .to_owned();
    let body = serde_json::from_slice(&bytes[header_end..header_end + content_length])
        .expect("请求体必须是有效 UTF-8 JSON");
    (path, body)
}

async fn write_test_response(
    stream: &mut tokio::net::TcpStream,
    status: u16,
    content_type: &str,
    body: &str,
) {
    use tokio::io::AsyncWriteExt;

    let response = format!(
        "HTTP/1.1 {status} Test\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(response.as_bytes()).await.expect("响应");
}

#[test]
fn decodes_split_content_and_done_frames() {
    let mut decoder = SseDecoder::default();
    let first = decoder
        .feed(b"data: {\"choices\":[{\"delta\":{\"content\":\"he")
        .expect("半帧应保留");
    assert!(first.events.is_empty());
    let second = decoder
        .feed(b"llo\"}}]}\n\ndata: [DONE]\n\n")
        .expect("完整帧应解析");
    assert_eq!(
        second.events,
        vec![GenerationEvent::Content("hello".into())]
    );
    assert!(second.done);
    assert!(decoder.finish().expect("完成后 EOF 应通过").done);
}

#[tokio::test]
#[allow(
    clippy::too_many_lines,
    reason = "协议测试需同时验证请求身份、鉴权、流式正文与完成事件"
)]
async fn sends_router_request_and_emits_only_real_sse_content() {
    use std::{cell::RefCell, rc::Rc};
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpListener,
    };
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("监听");
    let address = listener.local_addr().expect("地址");
    let server = tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.expect("请求");
        let mut request = Vec::new();
        let mut chunk = [0_u8; 1024];
        loop {
            let count = stream.read(&mut chunk).await.expect("读取请求");
            if count == 0 {
                break;
            }
            request.extend_from_slice(&chunk[..count]);
            if request.windows(4).any(|window| window == b"\r\n\r\n") {
                break;
            }
        }
        let headers_end = request
            .windows(4)
            .position(|window| window == b"\r\n\r\n")
            .map(|position| position + 4)
            .expect("请求头结束标记");
        let headers = String::from_utf8(request[..headers_end].to_vec()).expect("请求头 UTF-8");
        let content_length = headers
            .lines()
            .find_map(|line| {
                let (name, value) = line.split_once(':')?;
                name.eq_ignore_ascii_case("content-length")
                    .then(|| value.trim().parse::<usize>().expect("Content-Length"))
            })
            .expect("JSON 请求应有 Content-Length");
        while request.len() < headers_end + content_length {
            let count = stream.read(&mut chunk).await.expect("读取 JSON 请求体");
            assert!(count > 0, "请求体必须完整到达");
            request.extend_from_slice(&chunk[..count]);
        }
        let request_body = &request[headers_end..headers_end + content_length];
        let payload: serde_json::Value =
            serde_json::from_slice(request_body).expect("Router 请求体必须是有效 UTF-8 JSON");
        assert_eq!(payload["model"], "internal-route-alias");
        assert!(headers.starts_with("POST /v1/chat/completions HTTP/1.1"));
        assert!(headers
            .to_ascii_lowercase()
            .contains("authorization: bearer sk-test"));
        assert_eq!(payload["messages"][0]["role"], "system");
        let identity_instruction = payload["messages"][0]["content"]
            .as_str()
            .expect("系统身份指令");
        assert!(identity_instruction.contains("Route model"));
        assert!(!identity_instruction.contains("internal-route-alias"));
        assert_eq!(payload["messages"][1]["role"], "user");
        assert_eq!(payload["messages"][1]["content"], "你好🙂");
        let body = concat!(
            "data: {\"choices\":[{\"delta\":{\"content\":\"真实\"}}]}\n\n",
            "data: {\"choices\":[{\"delta\":{\"content\":\"答案\"},\"finish_reason\":\"stop\"}]}\n\n",
            "data: [DONE]\n\n"
        );
        let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(), body
            );
        stream.write_all(response.as_bytes()).await.expect("响应");
    });
    let variant = super::super::model::ModelVariant {
        id: "route.gguf".into(),
        quantization: "Q4_K_M".into(),
        runtime: "llama.cpp".into(),
        artifact_source: "https://example.invalid/route.gguf".into(),
        expected_sha256: "a".repeat(64),
        ram_bytes: 1,
        vram_bytes: 0,
        disk_bytes: 1,
        file_size_bytes: None,
    };
    let model = super::super::model::ChatModel {
        id: "route-model".into(),
        name: "Route model".into(),
        description: "真实数据面测试模型".into(),
        updated_at: None,
        variants: vec![variant.clone()],
        catalog_selection: None,
    };
    let request = GenerationRequest {
        prepared: super::super::model::PreparedModel {
            route_model_id: Some("internal-route-alias".into()),
            model,
            variant,
            actual_sha256: "a".repeat(64),
            local_path: r"C:\models\route-model.gguf".into(),
        },
        messages: vec![HistoryMessage {
            role: MessageRole::User,
            content: "你好🙂".into(),
        }],
        reasoning_effort: super::super::state::ReasoningEffort::High,
        continue_incomplete: false,
    };
    let client = Client::new();
    let base = Url::parse(&format!("http://{address}")).expect("地址");
    let events = Rc::new(RefCell::new(Vec::new()));
    let sink = Rc::clone(&events);
    let result = generate_with_client(
        &client,
        &base,
        request,
        "sk-test",
        Box::new(move |event| sink.borrow_mut().push(event)),
    )
    .await
    .expect("真实 SSE 应成功");
    assert!(result.is_none());
    assert_eq!(
        *events.borrow(),
        vec![
            GenerationEvent::Content("真实".into()),
            GenerationEvent::Content("答案".into())
        ]
    );
    server.await.expect("服务端任务");
}

#[tokio::test]
#[allow(
    clippy::too_many_lines,
    reason = "集成测试需在一个真实 HTTP 会话中验证摘要、预算和最终生成顺序"
)]
async fn oversized_history_is_summarized_before_the_user_request_is_sent() {
    use serde_json::{json, Value};
    use std::{cell::RefCell, rc::Rc};
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpListener,
        sync::oneshot,
    };

    let listener = TcpListener::bind("127.0.0.1:0").await.expect("监听");
    let address = listener.local_addr().expect("地址");
    let (result_tx, result_rx) = oneshot::channel();
    let server = tokio::spawn(async move {
        let mut captured = Vec::<(String, Value)>::new();
        for _ in 0..6 {
            let (mut stream, _) = listener.accept().await.expect("请求连接");
            let mut request = Vec::new();
            let mut chunk = [0; 2048];
            let header_end = loop {
                let count = stream.read(&mut chunk).await.expect("读取请求");
                assert!(count > 0, "请求应完整到达");
                request.extend_from_slice(&chunk[..count]);
                if let Some(end) = request.windows(4).position(|window| window == b"\r\n\r\n") {
                    break end + 4;
                }
            };
            let headers = String::from_utf8(request[..header_end].to_vec()).expect("请求头 UTF-8");
            let content_length = headers
                .lines()
                .find_map(|line| {
                    let (name, value) = line.split_once(':')?;
                    name.eq_ignore_ascii_case("content-length")
                        .then(|| value.trim().parse::<usize>().expect("Content-Length"))
                })
                .expect("JSON 长度");
            while request.len() < header_end + content_length {
                let count = stream.read(&mut chunk).await.expect("读取请求体");
                assert!(count > 0, "JSON 请求体应完整到达");
                request.extend_from_slice(&chunk[..count]);
            }
            let path = headers
                .lines()
                .next()
                .and_then(|line| line.split_whitespace().nth(1))
                .expect("请求路径")
                .to_owned();
            let payload: Value =
                serde_json::from_slice(&request[header_end..header_end + content_length])
                    .expect("有效 UTF-8 JSON");
            let body = if path.ends_with("/context-budget") {
                let messages = payload["messages"].as_array().expect("消息列表");
                let input_tokens = if messages.len() == 5 {
                    5000
                } else if messages.len() == 1
                    && messages[0]["content"]
                        .as_str()
                        .is_some_and(|text| text.contains("当前问题"))
                {
                    100
                } else if messages.len() == 1 {
                    1500
                } else {
                    700
                };
                json!({"n_ctx":8192,"input_tokens":input_tokens}).to_string()
            } else {
                let content = if payload["max_tokens"] == 1024 {
                    "内部摘要"
                } else {
                    "最终回答"
                };
                format!(
                    "data: {{\"choices\":[{{\"delta\":{{\"content\":\"{content}\"}},\"finish_reason\":\"stop\"}}]}}\n\ndata: [DONE]\n\n"
                )
            };
            captured.push((path.clone(), payload));
            let content_type = if path.ends_with("/context-budget") {
                "application/json"
            } else {
                "text/event-stream"
            };
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            stream.write_all(response.as_bytes()).await.expect("响应");
        }
        result_tx.send(captured).expect("接收端仍在等待记录");
    });

    let base = format!("http://{address}");
    let catalog = CatalogClient::new(&base, std::time::Duration::from_secs(2)).expect("目录客户端");
    let http = Client::new();
    let url = Url::parse(&base).expect("Router 地址");
    let mut request = valid_request();
    request.messages = vec![
        HistoryMessage {
            role: MessageRole::User,
            content: "旧问题一".into(),
        },
        HistoryMessage {
            role: MessageRole::Assistant,
            content: "旧回答一".into(),
        },
        HistoryMessage {
            role: MessageRole::User,
            content: "旧问题二".into(),
        },
        HistoryMessage {
            role: MessageRole::Assistant,
            content: "旧回答二".into(),
        },
        HistoryMessage {
            role: MessageRole::User,
            content: "当前问题".into(),
        },
    ];
    let events = Rc::new(RefCell::new(Vec::new()));
    let event_sink = Rc::clone(&events);
    let result = generate_with_client_and_policy(
        &http,
        &url,
        request,
        "sk-test",
        Box::new(move |event| event_sink.borrow_mut().push(event)),
        super::INFERENCE_TIMEOUTS,
        super::SCHEDULER_RETRY_SETTINGS,
        Some(&catalog),
    )
    .await;

    assert!(result.is_ok(), "历史压缩后应能生成：{result:?}");
    let captured = result_rx.await.expect("请求记录");
    assert!(captured
        .iter()
        .filter(|(path, _)| path.ends_with("/context-budget"))
        .all(
            |(_, payload)| payload["messages"].as_array().is_some_and(|messages| {
                messages.iter().any(|message| {
                    message["content"].as_str().is_some_and(|content| {
                        content.contains("客户端当前确认的模型名称")
                            && content.contains("Route model")
                    })
                })
            })
        ));
    let router_requests = captured
        .iter()
        .filter(|(path, _)| path == "/v1/chat/completions")
        .map(|(_, payload)| payload)
        .collect::<Vec<_>>();
    assert_eq!(router_requests.len(), 2);
    assert_eq!(router_requests[0]["max_tokens"], 1024);
    assert_eq!(router_requests[0]["messages"][0]["role"], "system");
    assert!(router_requests[0]["messages"][0]["content"]
        .as_str()
        .unwrap()
        .contains("Route model"));
    assert_eq!(router_requests[0]["messages"][1]["role"], "user");
    assert!(router_requests[0]["messages"][1]["content"]
        .as_str()
        .unwrap()
        .contains("旧问题一"));
    assert_eq!(router_requests[1]["max_tokens"], 4096);
    assert_eq!(router_requests[1]["messages"].as_array().unwrap().len(), 3);
    assert_eq!(router_requests[1]["messages"][0]["role"], "system");
    assert!(router_requests[1]["messages"][0]["content"]
        .as_str()
        .unwrap()
        .contains("Route model"));
    assert!(router_requests[1]["messages"][1]["content"]
        .as_str()
        .unwrap()
        .contains("内部摘要"));
    assert_eq!(router_requests[1]["messages"][2]["content"], "当前问题");
    assert!(events
        .borrow()
        .contains(&GenerationEvent::Content("最终回答".into())));
    assert!(!events
        .borrow()
        .contains(&GenerationEvent::Content("内部摘要".into())));
    server.await.expect("服务端任务");
}

#[tokio::test]
async fn failed_history_summary_falls_back_to_recent_complete_turns() {
    use serde_json::{json, Value};
    use std::{cell::RefCell, rc::Rc};
    use tokio::{net::TcpListener, sync::oneshot};

    let listener = TcpListener::bind("127.0.0.1:0").await.expect("监听");
    let address = listener.local_addr().expect("地址");
    let (result_tx, result_rx) = oneshot::channel();
    let server = tokio::spawn(async move {
        let mut captured = Vec::<(String, Value)>::new();
        for _ in 0..7 {
            let (mut stream, _) = listener.accept().await.expect("请求连接");
            let (path, payload) = read_test_json_request(&mut stream).await;
            let (status, content_type, body) = if path.ends_with("/context-budget") {
                let messages = payload["messages"].as_array().expect("消息列表");
                let first_content = messages[0]["content"].as_str().expect("消息正文");
                let input_tokens = if messages.len() == 5 {
                    5000
                } else if messages.len() == 3 {
                    4000
                } else if first_content.contains("当前问题") {
                    100
                } else if first_content.starts_with("请将以下较早的完整对话轮次") {
                    1500
                } else {
                    100
                };
                (
                    200,
                    "application/json",
                    json!({"n_ctx":8192,"input_tokens":input_tokens}).to_string(),
                )
            } else if payload["max_tokens"] == 1024 {
                (
                    500,
                    "application/json",
                    json!({"error":{"message":"summary failure"}}).to_string(),
                )
            } else {
                (
                    200,
                    "text/event-stream",
                    "data: {\"choices\":[{\"delta\":{\"content\":\"最终回答\"},\"finish_reason\":\"stop\"}]}\n\ndata: [DONE]\n\n".into(),
                )
            };
            captured.push((path, payload));
            write_test_response(&mut stream, status, content_type, &body).await;
        }
        result_tx.send(captured).expect("接收端仍在等待记录");
    });

    let base = format!("http://{address}");
    let catalog = CatalogClient::new(&base, std::time::Duration::from_secs(2)).expect("目录客户端");
    let mut request = valid_request();
    request.messages = vec![
        HistoryMessage {
            role: MessageRole::User,
            content: "旧问题一".into(),
        },
        HistoryMessage {
            role: MessageRole::Assistant,
            content: "旧回答一".into(),
        },
        HistoryMessage {
            role: MessageRole::User,
            content: "旧问题二".into(),
        },
        HistoryMessage {
            role: MessageRole::Assistant,
            content: "旧回答二".into(),
        },
        HistoryMessage {
            role: MessageRole::User,
            content: "当前问题".into(),
        },
    ];
    let events = Rc::new(RefCell::new(Vec::new()));
    let event_sink = Rc::clone(&events);
    let result = generate_with_client_and_policy(
        &Client::new(),
        &Url::parse(&base).expect("Router 地址"),
        request,
        "sk-test",
        Box::new(move |event| event_sink.borrow_mut().push(event)),
        super::INFERENCE_TIMEOUTS,
        super::SCHEDULER_RETRY_SETTINGS,
        Some(&catalog),
    )
    .await;

    assert!(result.is_ok(), "回退到最近轮次后应能生成：{result:?}");
    let captured = result_rx.await.expect("请求记录");
    let final_request = captured
        .iter()
        .find(|(path, payload)| path == "/v1/chat/completions" && payload["max_tokens"] == 4096)
        .map(|(_, payload)| payload)
        .expect("最终对话请求");
    assert_eq!(final_request["messages"].as_array().expect("消息").len(), 2);
    assert_eq!(final_request["messages"][0]["role"], "system");
    assert!(final_request["messages"][0]["content"]
        .as_str()
        .expect("身份指令")
        .contains("Route model"));
    assert_eq!(final_request["messages"][1]["content"], "当前问题");
    assert!(events.borrow().iter().any(|event| matches!(
        event,
        GenerationEvent::Notice(notice) if notice.contains("仅保留当前问题")
    )));
    server.await.expect("服务端任务");
}

#[tokio::test]
async fn oversized_current_question_is_not_sent_to_the_chat_endpoint() {
    use serde_json::json;
    use tokio::{net::TcpListener, sync::oneshot};

    let listener = TcpListener::bind("127.0.0.1:0").await.expect("监听");
    let address = listener.local_addr().expect("地址");
    let (result_tx, result_rx) = oneshot::channel();
    let server = tokio::spawn(async move {
        let mut paths = Vec::new();
        for _ in 0..2 {
            let (mut stream, _) = listener.accept().await.expect("预算请求");
            let (path, _) = read_test_json_request(&mut stream).await;
            paths.push(path);
            let body = json!({"n_ctx":8192,"input_tokens":5000}).to_string();
            write_test_response(&mut stream, 200, "application/json", &body).await;
        }
        result_tx.send(paths).expect("接收端仍在等待记录");
    });

    let base = format!("http://{address}");
    let catalog = CatalogClient::new(&base, std::time::Duration::from_secs(2)).expect("目录客户端");
    let mut request = valid_request();
    request.messages = vec![
        HistoryMessage {
            role: MessageRole::User,
            content: "旧问题".into(),
        },
        HistoryMessage {
            role: MessageRole::Assistant,
            content: "旧回答".into(),
        },
        HistoryMessage {
            role: MessageRole::User,
            content: "超长问题".into(),
        },
    ];
    let result = generate_with_client_and_policy(
        &Client::new(),
        &Url::parse(&base).expect("Router 地址"),
        request,
        "sk-test",
        Box::new(|_| {}),
        super::INFERENCE_TIMEOUTS,
        super::SCHEDULER_RETRY_SETTINGS,
        Some(&catalog),
    )
    .await;

    assert_eq!(
        result.expect_err("超预算必须阻止推理").kind,
        ErrorKind::ContextBudget
    );
    let paths = result_rx.await.expect("预算请求记录");
    assert_eq!(paths.len(), 2);
    assert!(paths.iter().all(|path| path.ends_with("/context-budget")));
    server.await.expect("服务端任务");
}

#[tokio::test]
async fn stalled_stream_returns_a_timeout_without_discarding_received_content() {
    use std::{cell::RefCell, rc::Rc, time::Duration};
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpListener,
        time::sleep,
    };

    let listener = TcpListener::bind("127.0.0.1:0").await.expect("监听");
    let address = listener.local_addr().expect("地址");
    let server = tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.expect("请求");
        let mut request = Vec::new();
        let mut chunk = [0_u8; 1024];
        while !request.windows(4).any(|window| window == b"\r\n\r\n") {
            let count = stream.read(&mut chunk).await.expect("读取请求头");
            assert!(count > 0, "请求头必须到达");
            request.extend_from_slice(&chunk[..count]);
        }
        let partial = b"data: {\"choices\":[{\"delta\":{\"content\":\"partial\"}}]}\n\n";
        let tail = b"data: [DONE]\n\n";
        let body_length = partial.len() + tail.len();
        let headers = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {body_length}\r\nConnection: close\r\n\r\n"
        );
        stream.write_all(headers.as_bytes()).await.expect("响应头");
        stream.write_all(partial).await.expect("部分 SSE");
        sleep(Duration::from_millis(100)).await;
    });

    let base = Url::parse(&format!("http://{address}")).expect("地址");
    let events = Rc::new(RefCell::new(Vec::new()));
    let sink = Rc::clone(&events);
    let result = generate_with_client_and_timeouts(
        &Client::new(),
        &base,
        valid_request(),
        "sk-test",
        Box::new(move |event| sink.borrow_mut().push(event)),
        super::InferenceTimeouts {
            response_headers: Duration::from_millis(50),
            idle: Duration::from_millis(20),
        },
    )
    .await;

    let error = result.expect_err("连续无数据超过限制后必须明确失败");
    assert_eq!(error.kind, ErrorKind::Timeout);
    assert!(error.reason.contains("连续无数据"));
    assert_eq!(
        *events.borrow(),
        vec![GenerationEvent::Content("partial".into())]
    );
    server.await.expect("服务端任务");
}

#[tokio::test]
async fn partial_transport_timeout_replaces_only_after_a_complete_candidate() {
    use std::{cell::RefCell, rc::Rc, time::Duration};
    use tokio::{io::AsyncWriteExt, net::TcpListener};

    for candidate_succeeds in [true, false] {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("监听");
        let address = listener.local_addr().expect("地址");
        let server = tokio::spawn(async move {
            let (mut first, _) = listener.accept().await.expect("首个请求");
            let _ = read_complete_http_request(&mut first).await;
            let partial = "data: {\"choices\":[{\"delta\":{\"content\":\"部分\"}}]}\n\n".as_bytes();
            let headers = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\n\r\n",
                partial.len() + 100
            );
            first
                .write_all(headers.as_bytes())
                .await
                .expect("首段响应头");
            first.write_all(partial).await.expect("部分正文");

            let (mut second, _) = listener.accept().await.expect("候选重生成请求");
            let _ = read_complete_http_request(&mut second).await;
            if candidate_succeeds {
                let body = "data: {\"choices\":[{\"delta\":{\"content\":\"完整重生成\"},\"finish_reason\":\"stop\"}]}\n\ndata: [DONE]\n\n";
                write_sse_response(&mut second, body).await;
            } else {
                write_test_response(
                    &mut second,
                    500,
                    "application/json",
                    r#"{"error":{"message":"candidate failed"}}"#,
                )
                .await;
            }
        });

        let events = Rc::new(RefCell::new(Vec::new()));
        let event_sink = Rc::clone(&events);
        let result = generate_with_client_and_timeouts(
            &Client::new(),
            &Url::parse(&format!("http://{address}")).expect("地址"),
            valid_request(),
            "sk-test",
            Box::new(move |event| event_sink.borrow_mut().push(event)),
            InferenceTimeouts {
                response_headers: Duration::from_secs(1),
                idle: Duration::from_millis(40),
            },
        )
        .await;

        if candidate_succeeds {
            assert!(result.is_ok(), "完整候选回复应替换原片段：{result:?}");
            assert_eq!(
                *events.borrow(),
                vec![
                    GenerationEvent::Content("部分".into()),
                    GenerationEvent::ReplaceContent("完整重生成".into()),
                ]
            );
        } else {
            assert_eq!(
                result.expect_err("失败候选不能覆盖原片段").kind,
                ErrorKind::Timeout
            );
            assert_eq!(
                *events.borrow(),
                vec![GenerationEvent::Content("部分".into())]
            );
        }
        server.await.expect("服务端任务");
    }
}

#[tokio::test]
async fn authentication_failure_after_partial_output_does_not_trigger_regeneration() {
    use std::{cell::RefCell, rc::Rc, time::Duration};
    use tokio::{net::TcpListener, time::timeout};

    let listener = TcpListener::bind("127.0.0.1:0").await.expect("监听");
    let address = listener.local_addr().expect("地址");
    let server = tokio::spawn(async move {
        let (mut first, _) = listener.accept().await.expect("首个请求");
        let _ = read_complete_http_request(&mut first).await;
        write_sse_response(
            &mut first,
            "data: {\"choices\":[{\"delta\":{\"content\":\"部分\"},\"finish_reason\":\"length\"}]}\n\ndata: [DONE]\n\n",
        )
        .await;

        let (mut continuation, _) = listener.accept().await.expect("续写请求");
        let _ = read_complete_http_request(&mut continuation).await;
        write_test_response(
            &mut continuation,
            401,
            "application/json",
            r#"{"error":{"message":"unauthorized"}}"#,
        )
        .await;

        match timeout(Duration::from_millis(100), listener.accept()).await {
            Ok(Ok((mut regeneration, _))) => {
                let _ = read_complete_http_request(&mut regeneration).await;
                write_sse_response(
                    &mut regeneration,
                    "data: {\"choices\":[{\"delta\":{\"content\":\"不应重生成\"},\"finish_reason\":\"stop\"}]}\n\ndata: [DONE]\n\n",
                )
                .await;
                true
            }
            _ => false,
        }
    });

    let events = Rc::new(RefCell::new(Vec::new()));
    let event_sink = Rc::clone(&events);
    let result = generate_with_client_and_timeouts(
        &Client::new(),
        &Url::parse(&format!("http://{address}")).expect("地址"),
        valid_request(),
        "sk-test",
        Box::new(move |event| event_sink.borrow_mut().push(event)),
        InferenceTimeouts {
            response_headers: Duration::from_secs(1),
            idle: Duration::from_secs(1),
        },
    )
    .await;

    let error = result.expect_err("认证失败后不应将半截回复误报为成功");
    assert_eq!(error.kind, ErrorKind::AuthenticationFailed);
    assert_eq!(
        *events.borrow(),
        vec![
            GenerationEvent::Content("部分".into()),
            GenerationEvent::Status("回复达到单段长度上限，正在自动续写（1/3）…".into()),
        ]
    );
    assert!(!server.await.expect("服务端任务"));
}

#[tokio::test]
async fn streaming_client_has_no_catalog_total_timeout_when_chunks_keep_arriving() {
    use std::{cell::RefCell, rc::Rc, time::Duration};
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpListener,
        time::{sleep, timeout},
    };

    let listener = TcpListener::bind("127.0.0.1:0").await.expect("监听");
    let address = listener.local_addr().expect("地址");
    let server = tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.expect("请求");
        let mut request = Vec::new();
        let mut chunk = [0_u8; 1024];
        while !request.windows(4).any(|window| window == b"\r\n\r\n") {
            let count = stream.read(&mut chunk).await.expect("读取请求头");
            assert!(count > 0, "请求头必须到达");
            request.extend_from_slice(&chunk[..count]);
        }
        stream
            .write_all(
                b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n",
            )
            .await
            .expect("响应头");
        for frame in [
            &b"data: {\"choices\":[{\"delta\":{\"content\":\"a\"}}]}\n\n"[..],
            &b"data: {\"choices\":[{\"delta\":{\"content\":\"b\"}}]}\n\n"[..],
            &b"data: {\"choices\":[{\"delta\":{\"content\":\"c\"},\"finish_reason\":\"stop\"}]}\n\n"[..],
            &b"data: [DONE]\n\n"[..],
        ] {
            sleep(Duration::from_millis(15)).await;
            let prefix = format!("{:X}\r\n", frame.len());
            stream.write_all(prefix.as_bytes()).await.expect("分块长度");
            stream.write_all(frame).await.expect("SSE 帧");
            stream.write_all(b"\r\n").await.expect("分块结束");
        }
        stream.write_all(b"0\r\n\r\n").await.expect("结束分块");
    });

    let base = Url::parse(&format!("http://{address}")).expect("地址");
    let catalog = CatalogClient::new(base.as_ref(), Duration::from_millis(20)).expect("目录客户端");
    let events = Rc::new(RefCell::new(Vec::new()));
    let sink = Rc::clone(&events);
    let result = timeout(
        Duration::from_secs(1),
        generate_with_client(
            catalog.inference_http_client(),
            &base,
            valid_request(),
            "sk-test",
            Box::new(move |event| sink.borrow_mut().push(event)),
        ),
    )
    .await
    .expect("持续有数据的流不应因总耗时中断")
    .expect("长流应完整成功");
    assert!(result.is_none());
    assert_eq!(
        *events.borrow(),
        vec![
            GenerationEvent::Content("a".into()),
            GenerationEvent::Content("b".into()),
            GenerationEvent::Content("c".into())
        ]
    );
    server.await.expect("服务端任务");
}

#[test]
fn accepts_standard_sse_fields_multiline_data_and_large_complete_chunks() {
    let mut decoder = SseDecoder::default();
    let parsed = decoder
        .feed(
            ": keepalive\r\nevent: message\r\nid: 7\r\nretry: 1000\r\ndata: {\"choices\":[\r\ndata: {\"delta\":{\"content\":\"你好🙂\"}}]}\r\n\r\n"
                .as_bytes(),
        )
        .expect("标准 SSE 元字段和多行 data 应被接受");
    assert_eq!(
        parsed.events,
        vec![GenerationEvent::Content("你好🙂".into())]
    );

    let mut large_chunk = Vec::new();
    for _ in 0..6000 {
        large_chunk.extend_from_slice(b"data: {\"choices\":[{\"delta\":{\"content\":\"x\"}}]}\n\n");
    }
    assert!(large_chunk.len() > 256 * 1024);
    let parsed = decoder
        .feed(&large_chunk)
        .expect("完整小帧组成的大网络块不应受未完成帧上限拒绝");
    assert_eq!(parsed.events.len(), 6000);

    let mut decoder = SseDecoder::default();
    let error = decoder
        .feed(&vec![b'x'; MAX_SSE_BUFFER_BYTES + 1])
        .expect_err("超限未完成帧必须拒绝");
    assert_eq!(error.kind, ErrorKind::InvalidResult);
}

#[test]
fn captures_stop_and_length_finish_reasons_and_rejects_bad_sse_bytes() {
    for (reason, expected) in [("stop", "stop"), ("length", "length")] {
        let frame = format!(
            "data: {{\"choices\":[{{\"delta\":{{\"content\":\"x\"}},\"finish_reason\":\"{reason}\"}}]}}\n\n"
        );
        let parsed = parse_frame(frame.as_bytes()).expect("finish_reason 应被保留");
        assert_eq!(parsed.finish_reason.as_deref(), Some(expected));
    }

    let invalid_utf8 = parse_frame(b"data: \xff\n\n").expect_err("无效 UTF-8 必须拒绝");
    assert_eq!(invalid_utf8.kind, ErrorKind::InvalidResult);
    let invalid_json = parse_frame(b"data: {not-json}\n\n").expect_err("无效 JSON 必须拒绝");
    assert_eq!(invalid_json.kind, ErrorKind::InvalidResult);
    assert!(
        parse_frame(b"data: [DONE]\n\n")
            .expect("完成标记应单独解析")
            .done
    );
}

async fn read_complete_http_request(stream: &mut tokio::net::TcpStream) -> Vec<u8> {
    use tokio::io::AsyncReadExt;

    let mut request = Vec::new();
    let mut chunk = [0_u8; 1024];
    let (headers_end, content_end) = loop {
        let headers_end = request
            .windows(4)
            .position(|window| window == b"\r\n\r\n")
            .map(|position| position + 4);
        if let Some(headers_end) = headers_end {
            let headers = std::str::from_utf8(&request[..headers_end]).expect("HTTP 请求头 UTF-8");
            let content_length = headers
                .lines()
                .find_map(|line| {
                    let (name, value) = line.split_once(':')?;
                    name.eq_ignore_ascii_case("content-length")
                        .then(|| value.trim().parse::<usize>().expect("Content-Length"))
                })
                .unwrap_or_default();
            let content_end = headers_end + content_length;
            if request.len() >= content_end {
                break (headers_end, content_end);
            }
        }
        let count = stream.read(&mut chunk).await.expect("读取完整 HTTP 请求");
        assert!(count > 0, "HTTP 请求体必须完整到达");
        request.extend_from_slice(&chunk[..count]);
    };
    assert!(content_end >= headers_end);
    request
}

fn captured_request_json(request: &[u8]) -> serde_json::Value {
    let headers_end = request
        .windows(4)
        .position(|window| window == b"\r\n\r\n")
        .map(|position| position + 4)
        .expect("HTTP 请求头");
    serde_json::from_slice(&request[headers_end..]).expect("捕获的请求体应为有效 JSON")
}

async fn write_sse_response(stream: &mut tokio::net::TcpStream, body: &str) {
    use tokio::io::AsyncWriteExt;

    let response = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        body.len(), body
    );
    stream
        .write_all(response.as_bytes())
        .await
        .expect("SSE 响应");
}

#[tokio::test]
async fn length_finish_reason_continues_and_only_stop_completes_the_round() {
    use std::{cell::RefCell, rc::Rc};
    use tokio::net::TcpListener;

    let listener = TcpListener::bind("127.0.0.1:0").await.expect("监听");
    let address = listener.local_addr().expect("地址");
    let server = tokio::spawn(async move {
        for attempt in 0..2 {
            let (mut stream, _) = listener.accept().await.expect("续写请求");
            let request = read_complete_http_request(&mut stream).await;
            let payload = captured_request_json(&request);
            assert_eq!(payload["max_tokens"], 4096);
            if attempt == 0 {
                let messages = payload["messages"].as_array().expect("首段消息列表");
                assert_eq!(messages.len(), 2);
                assert_eq!(messages[0]["role"], "system");
                assert!(messages[0]["content"]
                    .as_str()
                    .unwrap()
                    .contains("Route model"));
                write_sse_response(
                    &mut stream,
                    "data: {\"choices\":[{\"delta\":{\"content\":\"第一段\"},\"finish_reason\":\"length\"}]}\n\ndata: [DONE]\n\n",
                )
                .await;
            } else {
                let messages = payload["messages"].as_array().expect("续写消息列表");
                assert_eq!(messages.len(), 4);
                assert_eq!(messages[0]["role"], "system");
                assert!(messages[0]["content"]
                    .as_str()
                    .unwrap()
                    .contains("Route model"));
                assert_eq!(messages[1]["role"], "user");
                assert_eq!(messages[2]["role"], "assistant");
                assert_eq!(messages[2]["content"], "第一段");
                assert_eq!(messages[3]["role"], "user");
                assert!(messages[3]["content"]
                    .as_str()
                    .is_some_and(|text| text.contains("继续")));
                write_sse_response(
                    &mut stream,
                    "data: {\"choices\":[{\"delta\":{\"content\":\"第二段\"},\"finish_reason\":\"stop\"}]}\n\ndata: [DONE]\n\n",
                )
                .await;
            }
        }
    });

    let base = Url::parse(&format!("http://{address}")).expect("地址");
    let events = Rc::new(RefCell::new(Vec::new()));
    let sink = Rc::clone(&events);
    generate_with_client(
        &Client::new(),
        &base,
        valid_request(),
        "sk-test",
        Box::new(move |event| sink.borrow_mut().push(event)),
    )
    .await
    .expect("length 应续写，stop 才能完成");
    let content = events
        .borrow()
        .iter()
        .filter_map(|event| match event {
            GenerationEvent::Content(text) => Some(text.as_str()),
            _ => None,
        })
        .collect::<String>();
    assert_eq!(content, "第一段第二段");
    server.await.expect("服务端任务");
}

#[tokio::test]
async fn automatic_continuation_is_limited_to_three_requests_after_the_first_segment() {
    use std::{cell::RefCell, rc::Rc};
    use tokio::net::TcpListener;

    let listener = TcpListener::bind("127.0.0.1:0").await.expect("监听");
    let address = listener.local_addr().expect("地址");
    let server = tokio::spawn(async move {
        for part in 1..=4 {
            let (mut stream, _) = listener.accept().await.expect("自动续写请求");
            let _request = read_complete_http_request(&mut stream).await;
            let body = format!(
                "data: {{\"choices\":[{{\"delta\":{{\"content\":\"片段{part}\"}},\"finish_reason\":\"length\"}}]}}\n\ndata: [DONE]\n\n"
            );
            write_sse_response(&mut stream, &body).await;
        }
    });

    let base = Url::parse(&format!("http://{address}")).expect("地址");
    let events = Rc::new(RefCell::new(Vec::new()));
    let sink = Rc::clone(&events);
    let error = generate_with_client(
        &Client::new(),
        &base,
        valid_request(),
        "sk-test",
        Box::new(move |event| sink.borrow_mut().push(event)),
    )
    .await
    .expect_err("超过续写次数必须明确标记未完成");
    assert_eq!(error.kind, ErrorKind::Incomplete);
    assert!(error.reason.contains("手动继续"));
    let content = events
        .borrow()
        .iter()
        .filter_map(|event| match event {
            GenerationEvent::Content(text) => Some(text.as_str()),
            _ => None,
        })
        .collect::<String>();
    assert_eq!(content, "片段1片段2片段3片段4");
    server.await.expect("服务端任务");
}

#[tokio::test]
async fn missing_done_or_finish_reason_never_reports_success() {
    use std::{cell::RefCell, rc::Rc};
    use tokio::net::TcpListener;

    for body in [
        "data: {\"choices\":[{\"delta\":{\"content\":\"partial\"},\"finish_reason\":\"stop\"}]}\n\n",
        "data: {\"choices\":[{\"delta\":{\"content\":\"partial\"}}]}\n\ndata: [DONE]\n\n",
    ] {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("监听");
        let address = listener.local_addr().expect("地址");
        let body = body.to_string();
        let server = tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.expect("请求");
            let _request = read_complete_http_request(&mut stream).await;
            write_sse_response(&mut stream, &body).await;
        });
        let base = Url::parse(&format!("http://{address}")).expect("地址");
        let events = Rc::new(RefCell::new(Vec::new()));
        let sink = Rc::clone(&events);
        let error = generate_with_client(
            &Client::new(),
            &base,
            valid_request(),
            "sk-test",
            Box::new(move |event| sink.borrow_mut().push(event)),
        )
        .await
        .expect_err("不完整流不能显示为成功");
        assert_eq!(error.kind, ErrorKind::InvalidResult);
        assert!(error.reason.contains("保留") || error.reason.contains("缺少"));
        assert_eq!(
            *events.borrow(),
            vec![GenerationEvent::Content("partial".into())]
        );
        server.await.expect("服务端任务");
    }
}

fn valid_request() -> GenerationRequest {
    let variant = super::super::model::ModelVariant {
        id: "route.gguf".into(),
        quantization: "Q4_K_M".into(),
        runtime: "llama.cpp".into(),
        artifact_source: "https://example.invalid/route.gguf".into(),
        expected_sha256: "a".repeat(64),
        ram_bytes: 1,
        vram_bytes: 0,
        disk_bytes: 1,
        file_size_bytes: None,
    };
    let model = super::super::model::ChatModel {
        id: "route-model".into(),
        name: "Route model".into(),
        description: "真实数据面测试模型".into(),
        updated_at: None,
        variants: vec![variant.clone()],
        catalog_selection: None,
    };
    GenerationRequest {
        prepared: super::super::model::PreparedModel {
            route_model_id: Some("route-model".into()),
            model,
            variant,
            actual_sha256: "a".repeat(64),
            local_path: r"C:\models\route-model.gguf".into(),
        },
        messages: vec![HistoryMessage {
            role: MessageRole::User,
            content: "你好".into(),
        }],
        reasoning_effort: super::super::state::ReasoningEffort::High,
        continue_incomplete: false,
    }
}

#[tokio::test]
async fn request_validation_reports_each_invalid_input_separately_without_network_calls() {
    use tokio::{
        net::TcpListener,
        time::{timeout, Duration},
    };

    async fn assert_validation_error(request: GenerationRequest, token: &str, expected: &str) {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("监听");
        let address = listener.local_addr().expect("地址");
        let client = Client::new();
        let base = Url::parse(&format!("http://{address}")).expect("地址");
        let result = timeout(
            Duration::from_secs(1),
            generate_with_client(&client, &base, request, token, Box::new(|_| {})),
        )
        .await
        .expect("前置校验应在网络访问前结束")
        .expect_err("无效请求应被拒绝");
        assert_eq!(result.kind, ErrorKind::InvalidParameter);
        assert!(result.reason.contains(expected), "{}", result.reason);
        assert!(
            timeout(Duration::from_millis(10), listener.accept())
                .await
                .is_err(),
            "前置校验失败时不得建立 HTTP 请求"
        );
    }

    assert_validation_error(valid_request(), "  ", "令牌未配置").await;

    let mut invalid_model = valid_request();
    invalid_model.prepared.actual_sha256 = "错误摘要".into();
    assert_validation_error(invalid_model, "token", "模型信息无效").await;

    let mut missing_route_model = valid_request();
    missing_route_model.prepared.route_model_id = None;
    assert_validation_error(missing_route_model, "token", "路由模型标识").await;

    let mut blank_route_model = valid_request();
    blank_route_model.prepared.route_model_id = Some("  ".into());
    assert_validation_error(blank_route_model, "token", "路由模型标识").await;

    let mut no_messages = valid_request();
    no_messages.messages.clear();
    assert_validation_error(no_messages, "token", "消息为空").await;

    let mut blank_message = valid_request();
    blank_message.messages[0].content = "  \n ".into();
    assert_validation_error(blank_message, "token", "消息内容为空").await;

    let mut system_message = valid_request();
    system_message.messages[0].role = MessageRole::System;
    assert_validation_error(system_message, "token", "消息角色无效").await;
}

#[test]
fn retry_after_accepts_delta_seconds_and_http_dates_safely() {
    use reqwest::header::HeaderValue;
    use std::time::{Duration, SystemTime};

    assert_eq!(
        parse_retry_after(Some(&HeaderValue::from_static("60"))),
        Some(Duration::from_secs(60))
    );
    assert_eq!(
        parse_retry_after(Some(&HeaderValue::from_static(
            "Wed, 21 Oct 2015 07:28:00 GMT"
        ))),
        Some(Duration::ZERO)
    );
    let future = httpdate::fmt_http_date(SystemTime::now() + Duration::from_secs(5));
    let future = HeaderValue::from_str(&future).expect("有效 HTTP 日期");
    assert!(parse_retry_after(Some(&future)).is_some_and(|delay| delay <= Duration::from_secs(6)));
    assert_eq!(
        parse_retry_after(Some(&HeaderValue::from_static("sk-test-secret-token"))),
        None
    );
    assert_eq!(parse_retry_after(None), None);
}

#[test]
fn scheduler_retry_backoff_and_total_wait_are_bounded() {
    use std::time::Duration;

    assert_eq!(
        scheduler_retry_delay(None, 0, Duration::ZERO, SCHEDULER_RETRY_SETTINGS),
        Some(Duration::from_secs(2))
    );
    assert_eq!(
        scheduler_retry_delay(None, 1, Duration::from_secs(2), SCHEDULER_RETRY_SETTINGS),
        Some(Duration::from_secs(4))
    );
    assert_eq!(
        scheduler_retry_delay(None, 2, Duration::from_secs(6), SCHEDULER_RETRY_SETTINGS),
        Some(Duration::from_secs(8))
    );
    assert_eq!(
        scheduler_retry_delay(None, 10, Duration::from_secs(210), SCHEDULER_RETRY_SETTINGS),
        Some(Duration::from_secs(30))
    );
    assert_eq!(
        scheduler_retry_delay(
            Some(Duration::from_secs(301)),
            0,
            Duration::ZERO,
            SCHEDULER_RETRY_SETTINGS
        ),
        None
    );
    assert_eq!(
        scheduler_retry_delay(
            Some(Duration::ZERO),
            SCHEDULER_RETRY_SETTINGS.max_retries,
            Duration::ZERO,
            SCHEDULER_RETRY_SETTINGS
        ),
        None
    );
}

#[test]
fn untrusted_stream_error_messages_and_diagnostic_values_are_not_exposed() {
    let error = parse_frame(
        br#"data: {"error":{"message":"sk-test-secret-token","code":"sk-test-secret-token","rejected_by":"credential"}}"#,
    )
    .expect_err("SSE 错误应被安全转换");
    assert_eq!(error.kind, ErrorKind::ExecutionFailed);
    assert!(error.reason.contains("数据面生成失败"));
    assert!(!error.reason.contains("sk-test-secret-token"));
    assert!(!error.reason.contains("credential"));
}

#[test]
fn http_error_summary_omits_unapproved_diagnostic_values() {
    let error = SseError {
        code: Some("sk-test-secret-token".into()),
        rejected_by: Some("credential".into()),
    };
    let summary = summarize_http_error(503, Some(&error), None);
    assert!(summary.contains("HTTP 503"));
    assert!(!summary.contains("sk-test-secret-token"));
    assert!(!summary.contains("credential"));
}

#[tokio::test]
async fn scheduler_busy_retries_after_the_server_delay_before_any_content() {
    use std::sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    };
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpListener,
        time::{timeout, Duration},
    };

    let listener = TcpListener::bind("127.0.0.1:0").await.expect("监听");
    let address = listener.local_addr().expect("地址");
    let requests = Arc::new(AtomicUsize::new(0));
    let server_requests = Arc::clone(&requests);
    let server = tokio::spawn(async move {
        for attempt in 0..2 {
            let (mut stream, _) = timeout(Duration::from_millis(500), listener.accept())
                .await
                .expect("调度器繁忙后应自动重试")
                .expect("监听请求");
            server_requests.fetch_add(1, Ordering::SeqCst);
            let mut request = Vec::new();
            let mut chunk = [0_u8; 1024];
            while !request.windows(4).any(|window| window == b"\r\n\r\n") {
                let count = stream.read(&mut chunk).await.expect("读取请求头");
                assert!(count > 0, "请求头必须到达");
                request.extend_from_slice(&chunk[..count]);
            }
            if attempt == 0 {
                let body = r#"{"error":{"message":"internal secret","type":"service_unavailable","code":"no_available_channels","rejected_by":"scheduler"}}"#;
                let response = format!(
                    "HTTP/1.1 503 Service Unavailable\r\nContent-Type: application/json\r\nRetry-After: 0\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(), body
                );
                stream
                    .write_all(response.as_bytes())
                    .await
                    .expect("503 响应");
            } else {
                let body = concat!(
                    "data: {\"choices\":[{\"delta\":{\"content\":\"恢复\"},\"finish_reason\":\"stop\"}]}\n\n",
                    "data: [DONE]\n\n"
                );
                let response = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(), body
                );
                stream
                    .write_all(response.as_bytes())
                    .await
                    .expect("成功响应");
            }
        }
    });

    let client = Client::new();
    let base = Url::parse(&format!("http://{address}")).expect("地址");
    let events = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let sink = std::rc::Rc::clone(&events);
    let result = generate_with_client(
        &client,
        &base,
        valid_request(),
        "sk-test",
        Box::new(move |event| sink.borrow_mut().push(event)),
    )
    .await
    .expect("503 调度繁忙应在首 token 前按 Retry-After 恢复");
    assert!(result.is_none());
    assert_eq!(
        *events.borrow(),
        vec![
            GenerationEvent::Status("模型繁忙，正在立即重试…".into()),
            GenerationEvent::Content("恢复".into())
        ]
    );
    server.await.expect("服务端任务");
    assert_eq!(requests.load(Ordering::SeqCst), 2);
}

#[tokio::test]
async fn cancelling_during_retry_after_wait_does_not_send_another_attempt() {
    use std::{cell::RefCell, rc::Rc};
    use tokio::{
        io::AsyncWriteExt,
        net::TcpListener,
        time::{timeout, Duration},
    };

    let listener = TcpListener::bind("127.0.0.1:0").await.expect("监听");
    let address = listener.local_addr().expect("地址");
    let server = tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.expect("首个请求");
        let _ = read_complete_http_request(&mut stream).await;
        let body = r#"{"error":{"code":"no_available_channels","rejected_by":"scheduler"}}"#;
        let response = format!(
            "HTTP/1.1 503 Service Unavailable\r\nRetry-After: 30\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        stream
            .write_all(response.as_bytes())
            .await
            .expect("503 响应");
        if timeout(Duration::from_millis(150), listener.accept())
            .await
            .is_ok()
        {
            2
        } else {
            1
        }
    });

    let events = Rc::new(RefCell::new(Vec::new()));
    let event_sink = Rc::clone(&events);
    let result = timeout(
        Duration::from_millis(50),
        generate_with_client(
            &Client::new(),
            &Url::parse(&format!("http://{address}")).expect("地址"),
            valid_request(),
            "sk-test",
            Box::new(move |event| event_sink.borrow_mut().push(event)),
        ),
    )
    .await;

    assert!(result.is_err(), "取消应丢弃仍在等待的推理 future");
    assert!(events.borrow().iter().any(|event| matches!(
        event,
        GenerationEvent::Status(status) if status.contains("30 秒后自动重试")
    )));
    assert_eq!(server.await.expect("服务端任务"), 1);
}
