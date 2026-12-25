//! A single, explicitly approved user message. No tools, history or provider fallback.
use super::{Fault, Provider, validation};
use reqwest::{Client, ClientBuilder, RequestBuilder, StatusCode, Url, header};
use serde::{Deserialize, Serialize, de::IgnoredAny};
use std::{
    net::{IpAddr, SocketAddr},
    time::Duration,
};

#[cfg(test)]
mod tests;

const MAX_BODY: usize = 1024 * 1024;
const MAX_TEXT: usize = 64 * 1024;

// Conservatively exclude the IANA special-purpose registries, including
// IPv4-mapped addresses, translation/transition prefixes and documentation.
fn public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => !matches!(
            v4.octets(),
            [0 | 10 | 127 | 224..=255, ..]
                | [100, 64..=127, ..]
                | [169, 254, ..]
                | [172, 16..=31, ..]
                | [192, 0, 0 | 2, _]
                | [192, 31, 196, _]
                | [192, 52, 193, _]
                | [192, 88, 99, _]
                | [192, 168, ..]
                | [192, 175, 48, _]
                | [198, 18 | 19, ..]
                | [198, 51, 100, _]
                | [203, 0, 113, _]
        ),
        IpAddr::V6(v6) => {
            let [a, b, c, ..] = v6.segments();
            (0x2000..=0x3fff).contains(&a)
                && !matches!(
                    (a, b, c),
                    (0x2001, 0..=0x01ff | 0x0db8, _)
                        | (0x2002, _, _)
                        | (0x2620, 0x004f, 0x8000)
                        | (0x3fff, 0..=0x0fff, _)
                )
        }
    }
}

fn select_address(addresses: impl Iterator<Item = SocketAddr>) -> Result<SocketAddr, Fault> {
    let mut selected: Option<SocketAddr> = None;
    for address in addresses {
        // Fail closed on mixed public/private answers. Prefer IPv4 when both
        // families are offered, without issuing a second connection attempt.
        if !public(address.ip()) {
            return Err(Fault::Invalid);
        }
        if selected.is_none_or(|previous| previous.is_ipv6() && address.is_ipv4()) {
            selected = Some(address);
        }
    }
    selected.ok_or(Fault::Unavailable)
}

async fn resolve(host: &str, port: u16) -> Result<SocketAddr, Fault> {
    let addresses = tokio::net::lookup_host((host, port))
        .await
        .map_err(|_| Fault::Unavailable)?;
    select_address(addresses)
}

fn client_builder() -> ClientBuilder {
    Client::builder()
        .tls_backend_native()
        .tls_version_min(reqwest::tls::Version::TLS_1_2)
        .http1_only()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .retry(reqwest::retry::never())
        .pool_max_idle_per_host(0)
        .no_gzip()
        .no_brotli()
        .no_zstd()
        .no_deflate()
        .connect_timeout(Duration::from_secs(10))
}

#[derive(Serialize)]
struct Payload<'a> {
    model: &'a str,
    messages: [UserMessage<'a>; 1],
    stream: bool,
}

#[derive(Serialize)]
struct UserMessage<'a> {
    role: &'static str,
    content: &'a str,
}

fn request(
    client: &Client,
    url: Url,
    model: &str,
    prompt: &str,
    key: Option<&str>,
) -> RequestBuilder {
    let post = client
        .post(url)
        .header(header::ACCEPT, "application/json")
        .json(&Payload {
            model,
            messages: [UserMessage {
                role: "user",
                content: prompt,
            }],
            stream: false,
        });
    match key {
        Some(secret) => post.bearer_auth(secret),
        None => post,
    }
}

#[derive(Deserialize)]
struct Envelope {
    error: Option<IgnoredAny>,
    choices: Option<[Choice; 1]>,
    message: Option<Answer>,
    done: Option<bool>,
    done_reason: Option<String>,
}

#[derive(Deserialize)]
struct Choice {
    finish_reason: String,
    message: Answer,
}

#[derive(Deserialize)]
struct Answer {
    role: String,
    content: String,
    tool_calls: Option<Vec<IgnoredAny>>,
    function_call: Option<IgnoredAny>,
    refusal: Option<IgnoredAny>,
}

fn unsafe_character(c: char) -> bool {
    (c.is_control() && !matches!(c, '\t' | '\r' | '\n'))
        || matches!(c, '\u{00ad}' | '\u{061c}' | '\u{200b}'..='\u{200f}'
          | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}')
}

fn decode(body: &[u8], key: Option<&str>) -> Result<String, Fault> {
    let reply: Envelope = serde_json::from_slice(body).map_err(|_| Fault::Protocol)?;
    if reply.error.is_some() {
        return Err(Fault::Rejected);
    }
    let (answer, reason) = match (
        key.is_some(),
        reply.choices,
        reply.message,
        reply.done,
        reply.done_reason,
    ) {
        (true, Some([choice]), None, None, None) => (choice.message, Some(choice.finish_reason)),
        (false, None, Some(message), Some(true), reason) => (message, reason),
        _ => return Err(Fault::Protocol),
    };
    match reason.as_deref() {
        Some("length") => return Err(Fault::Limit),
        Some("stop") | None => {}
        Some(_) => return Err(Fault::Rejected),
    }
    if answer.role != "assistant"
        || answer.tool_calls.is_some_and(|tools| !tools.is_empty())
        || answer.function_call.is_some()
        || answer.refusal.is_some()
    {
        return Err(Fault::Rejected);
    }
    let text = answer.content;
    if text.len() > MAX_TEXT {
        return Err(Fault::Limit);
    }
    if text.trim().is_empty()
        || key.is_some_and(|secret| text.contains(secret))
        || text.chars().any(unsafe_character)
    {
        return Err(Fault::Protocol);
    }
    Ok(text)
}

async fn exchange(post: RequestBuilder, key: Option<&str>) -> Result<String, Fault> {
    let mut response = post.send().await.map_err(|e| {
        if e.is_timeout() {
            Fault::Timeout
        } else {
            Fault::Unavailable
        }
    })?;
    if response.status() != StatusCode::OK {
        return Err(Fault::Rejected);
    }
    let mut content_types = response.headers().get_all(header::CONTENT_TYPE).iter();
    let json = content_types
        .next()
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split(';').next())
        .is_some_and(|typ| typ.trim().eq_ignore_ascii_case("application/json"));
    if !json
        || content_types.next().is_some()
        || response.headers().contains_key(header::CONTENT_ENCODING)
    {
        return Err(Fault::Protocol);
    }
    if response
        .content_length()
        .is_some_and(|n| n > MAX_BODY as u64)
    {
        return Err(Fault::Limit);
    }
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|e| {
        if e.is_timeout() {
            Fault::Timeout
        } else {
            Fault::Protocol
        }
    })? {
        if chunk.len() > MAX_BODY - body.len() {
            return Err(Fault::Limit);
        }
        body.extend_from_slice(&chunk);
    }
    decode(&body, key)
}

pub(super) async fn send(
    destination: &str,
    model: &str,
    prompt: &str,
    key: Option<&str>,
) -> Result<String, Fault> {
    validation::model(model)?;
    if prompt.len() > 16 * 1024 {
        return Err(Fault::Limit);
    }
    if prompt.trim().is_empty()
        || key.is_some_and(|secret| {
            secret.is_empty()
                || secret.len() > 2048
                || !secret.bytes().all(|b| b.is_ascii_graphic())
        })
    {
        return Err(Fault::Invalid);
    }
    let expected = match key {
        Some(_) => validation::destination(Provider::Api, destination)?,
        None => validation::destination(Provider::Local, "")?,
    };
    if destination != expected {
        return Err(Fault::Invalid);
    }
    let url = Url::parse(destination).map_err(|_| Fault::Invalid)?;
    let mut builder = client_builder();
    if key.is_some() {
        let host = url.domain().ok_or(Fault::Invalid)?;
        let port = url.port_or_known_default().ok_or(Fault::Invalid)?;
        let address = resolve(host, port).await?;
        // Keep the validated domain for Host, SNI and certificate verification.
        // Pin only the TCP destination. Never replace the URL with an IP.
        builder = builder.https_only(true).resolve(host, address);
    }
    let client = builder.build().map_err(|_| Fault::Unavailable)?;
    exchange(request(&client, url, model, prompt, key), key).await
}
