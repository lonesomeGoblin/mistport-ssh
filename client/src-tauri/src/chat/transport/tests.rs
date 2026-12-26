use super::*;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    time::timeout,
};

#[cfg(windows)]
mod https;

const OLLAMA: &str =
    r#"{"message":{"role":"assistant","content":"你好\n测试"},"done":true,"done_reason":"stop"}"#;
const API: &str =
    r#"{"choices":[{"message":{"role":"assistant","content":"answer"},"finish_reason":"stop"}]}"#;
const SYNTHETIC: &str = "test-only-example";
const MODEL: &str = "local-fixture";
const PROMPT: &str = "第一行\nonly approved text";

#[test]
fn only_public_addresses_are_eligible_without_mixed_answers() {
    for ip in [
        "0.1.2.3",
        "10.2.3.4",
        "100.64.0.1",
        "100.127.255.255",
        "127.1.0.1",
        "169.254.169.254",
        "172.16.2.3",
        "172.31.255.255",
        "192.0.0.8",
        "192.0.2.8",
        "192.88.99.1",
        "192.168.0.1",
        "198.18.0.9",
        "198.51.100.18",
        "203.0.113.20",
        "224.0.0.1",
        "255.255.255.255",
        "::",
        "::1",
        "::ffff:127.0.0.1",
        "::ffff:10.0.0.1",
        "64:ff9b::a00:1",
        "100::1",
        "2001::1",
        "2001:db8::1",
        "2002:7f00:1::",
        "3fff:fff::1",
        "fc00::1",
        "fe80::1",
        "ff02::1",
    ] {
        assert!(!public(ip.parse().unwrap()), "{ip}");
    }
    let v4: SocketAddr = "1.1.1.1:443".parse().unwrap();
    let v6: SocketAddr = "[2606:4700:4700::1111]:443".parse().unwrap();
    let local: SocketAddr = "127.0.0.1:443".parse().unwrap();
    assert_eq!(select_address([v6, v4].into_iter()).ok(), Some(v4));
    assert!(matches!(
        select_address([v4, local].into_iter()),
        Err(Fault::Invalid)
    ));
    assert!(matches!(
        select_address([].into_iter()),
        Err(Fault::Unavailable)
    ));
}

#[tokio::test]
async fn unapproved_destinations_and_inputs_do_not_reach_transport() {
    let api = "https://api.example.com/v1/chat/completions";
    for (destination, key) in [
        ("http://127.0.0.1:11434/api/other", None),
        ("http://localhost:11434/api/chat", None),
        ("http://127.0.0.1:11434/api/chat", Some(SYNTHETIC)),
        ("https://api.example.com/v1/embeddings", Some(SYNTHETIC)),
        ("https://127.0.0.1/chat/completions", Some(SYNTHETIC)),
        (api, None),
        (api, Some("")),
        (api, Some("bad\nheader")),
    ] {
        assert!(matches!(
            send(destination, MODEL, PROMPT, key).await,
            Err(Fault::Invalid)
        ));
    }
    assert!(matches!(
        send(api, "text-embedding-3-small", PROMPT, Some(SYNTHETIC)).await,
        Err(Fault::Invalid)
    ));
    assert!(matches!(
        send(api, MODEL, "  ", Some(SYNTHETIC)).await,
        Err(Fault::Invalid)
    ));
    assert!(matches!(
        send(api, MODEL, &"a".repeat(16385), Some(SYNTHETIC)).await,
        Err(Fault::Limit)
    ));
}

#[test]
fn cloud_request_marks_auth_sensitive_and_never_embeds_it_in_json() {
    let url = Url::parse("https://api.example.com/v1/chat/completions").unwrap();
    let client = client_builder().build().unwrap();
    let post = request(&client, url, MODEL, PROMPT, Some(SYNTHETIC))
        .build()
        .unwrap();
    let auth = &post.headers()[header::AUTHORIZATION];
    assert!(auth.is_sensitive());
    assert!(auth == format!("Bearer {SYNTHETIC}").as_str());
    assert!(!format!("{post:?}").contains(SYNTHETIC));
    check_body(post.body().unwrap().as_bytes().unwrap());
}

fn check_body(bytes: &[u8]) {
    let value: serde_json::Value = serde_json::from_slice(bytes).unwrap();
    assert_eq!(
        value,
        serde_json::json!({
            "model":MODEL, "messages":[{"role":"user","content":PROMPT}], "stream":false
        })
    );
}

#[test]
fn require_one_complete_text_answer_for_the_approved_provider() {
    let key = Some(SYNTHETIC);
    assert_eq!(decode(API.as_bytes(), key).ok().as_deref(), Some("answer"));
    assert_eq!(
        decode(OLLAMA.as_bytes(), None).ok().as_deref(),
        Some("你好\n测试")
    );
    assert!(decode(API.as_bytes(), None).is_err());
    assert!(decode(OLLAMA.as_bytes(), key).is_err());
    for reply in [
        API.replace("answer", "   "),
        API.replace("answer", SYNTHETIC),
        API.replace("answer", r"\u001b[31m"),
        API.replace("answer", r"\u202e"),
        API.replace("answer", r"\u200b"),
        API.replace("assistant", "user"),
        API.replace("stop", "tool_calls"),
        API.replace(r#""content":"#, r#""tool_calls":[{}],"content":"#),
        API.replace(r#""content":"#, r#""function_call":{},"content":"#),
        API.replace(r#""content":"#, r#""refusal":"blocked","content":"#),
        API.replace(r#""content":"#, r#""content":"duplicate","content":"#),
        API.replace(r#""choices":"#, r#""error":"bad","choices":"#),
        API.replace("]}", " ,{}]}"),
        format!("{API}\n{API}"),
    ] {
        assert!(decode(reply.as_bytes(), key).is_err());
    }
    assert!(matches!(
        decode(API.replace("stop", "length").as_bytes(), key),
        Err(Fault::Limit)
    ));
    assert!(decode(OLLAMA.replace("true", "false").as_bytes(), None).is_err());
    assert!(decode(API.replace("answer", &"x".repeat(MAX_TEXT)).as_bytes(), key).is_ok());
    assert!(matches!(
        decode(
            API.replace("answer", &"文".repeat(MAX_TEXT / 3 + 1))
                .as_bytes(),
            key
        ),
        Err(Fault::Limit)
    ));
}

async fn read_request(socket: &mut TcpStream) {
    let mut bytes = Vec::new();
    while !bytes.ends_with(b"\r\n\r\n") {
        assert!(bytes.len() < 4096);
        bytes.push(socket.read_u8().await.unwrap());
    }
    let headers = String::from_utf8(bytes).unwrap().to_ascii_lowercase();
    assert!(headers.starts_with("post /api/chat http/1.1\r\n"));
    assert!(!headers.contains("authorization:"));
    let len: usize = headers
        .lines()
        .find_map(|line| line.strip_prefix("content-length: "))
        .unwrap()
        .parse()
        .unwrap();
    assert!(len < 4096);
    let mut payload = vec![0; len];
    socket.read_exact(&mut payload).await.unwrap();
    check_body(&payload);
}

async fn fixture() -> (TcpListener, RequestBuilder) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
    let url = Url::parse(&format!(
        "http://{}/api/chat",
        listener.local_addr().unwrap()
    ))
    .unwrap();
    let client = client_builder().build().unwrap();
    (listener, request(&client, url, MODEL, PROMPT, None))
}

async fn reply(raw: String) -> Result<String, Fault> {
    let (listener, post) = fixture().await;
    timeout(Duration::from_secs(5), async {
        let serve = async {
            let (mut socket, _) = listener.accept().await.unwrap();
            read_request(&mut socket).await;
            socket.write_all(raw.as_bytes()).await.unwrap();
        };
        let (result, ()) = tokio::join!(exchange(post, None), serve);
        result
    })
    .await
    .expect("only one request is permitted")
}

#[tokio::test]
async fn loopback_checks_response_type_status_framing_and_size() {
    let headers = "HTTP/1.1 200 OK\r\nContent-Type: application/json; charset=utf-8\r\n";
    let ok = format!("{headers}Content-Length: {}\r\n\r\n{OLLAMA}", OLLAMA.len());
    assert_eq!(reply(ok.clone()).await.ok().as_deref(), Some("你好\n测试"));
    let ambiguous = ok.replace("charset=utf-8", "charset=utf-8\r\nContent-Type: text/html");
    assert!(matches!(reply(ambiguous).await, Err(Fault::Protocol)));
    assert!(matches!(
        reply(ok.replace("application/json", "text/html")).await,
        Err(Fault::Protocol)
    ));
    assert!(matches!(
        reply(ok.replace("200 OK", "401 Rejected")).await,
        Err(Fault::Rejected)
    ));
    assert!(matches!(
        reply(format!("{headers}Content-Length: 1048577\r\n\r\n")).await,
        Err(Fault::Limit)
    ));
    assert!(matches!(
        reply(format!("{headers}Content-Length: 1000\r\n\r\n{OLLAMA}")).await,
        Err(Fault::Protocol)
    ));
    let body = "x".repeat(MAX_BODY + 1);
    let chunked = format!(
        "{headers}Transfer-Encoding: chunked\r\n\r\n{:x}\r\n{body}\r\n0\r\n\r\n",
        body.len()
    );
    assert!(matches!(reply(chunked).await, Err(Fault::Limit)));
}

#[tokio::test]
async fn redirect_never_contacts_the_second_listener() {
    let other = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
    let address = other.local_addr().unwrap();
    let redirect = format!(
        "HTTP/1.1 307 Temporary Redirect\r\nLocation: http://{address}/other\r\nContent-Length: 0\r\n\r\n"
    );
    tokio::select! {
        _=other.accept()=>panic!("redirect followed"),
        result=reply(redirect)=>assert!(matches!(result,Err(Fault::Rejected))),
    }
}

#[tokio::test]
async fn dropping_a_pending_exchange_closes_the_connection() {
    let (listener, post) = fixture().await;
    let mut pending = Box::pin(exchange(post, None));
    timeout(Duration::from_secs(5), async {
        let mut socket = tokio::select! {
            _=&mut pending=>panic!("unexpected reply"),
            socket=async {
                let (mut socket,_)=listener.accept().await.unwrap();
                read_request(&mut socket).await;
                socket
            }=>socket,
        };
        drop(pending);
        match socket.read_u8().await {
            Err(err)
                if matches!(
                    err.kind(),
                    std::io::ErrorKind::ConnectionReset | std::io::ErrorKind::UnexpectedEof
                ) => {}
            _ => panic!("connection still active"),
        }
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn stalled_response_reports_timeout_without_replaying() {
    let (listener, post) = fixture().await;
    let request = post.timeout(Duration::from_millis(250));
    let (result, mut socket) = timeout(Duration::from_secs(5), async {
        tokio::join!(exchange(request, None), async {
            let (mut socket, _) = listener.accept().await.unwrap();
            read_request(&mut socket).await;
            socket
        })
    })
    .await
    .unwrap();
    assert!(matches!(result, Err(Fault::Timeout)));
    assert!(socket.read_u8().await.is_err());
}

#[tokio::test]
async fn pinned_tls_peer_cannot_downgrade_to_cleartext() {
    let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
    let address = listener.local_addr().unwrap();
    let url = Url::parse(&format!(
        "https://api.example.invalid:{}/chat/completions",
        address.port()
    ))
    .unwrap();
    let client = client_builder()
        .https_only(true)
        .resolve(url.domain().unwrap(), address)
        .build()
        .unwrap();
    let post = request(&client, url, MODEL, PROMPT, Some(SYNTHETIC));
    let (result, ()) = timeout(Duration::from_secs(5), async {
        tokio::join!(exchange(post, Some(SYNTHETIC)), async {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut prefix = [0; 2];
            socket.read_exact(&mut prefix).await.unwrap();
            assert_eq!(prefix, [0x16, 0x03]); // TLS handshake record
            socket
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n")
                .await
                .unwrap();
        })
    })
    .await
    .unwrap();
    assert!(matches!(result, Err(Fault::Unavailable)));
}
