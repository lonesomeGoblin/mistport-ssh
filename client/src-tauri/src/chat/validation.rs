//! Pure checks for the exact destination, model and text shown for approval.
//! DNS and the final peer address are checked separately by the transport.
use super::{Fault, Provider};
use regex::Regex;
use std::sync::LazyLock;
use tauri::Url;

#[cfg(test)]
mod tests;

const MAX_TEXT: usize = 16 * 1024;
const MAX_ENDPOINT: usize = 2048;
const MASK: &str = "[已脱敏]";
const CHAT: &str = "/chat/completions";

fn domain(host: &str) -> bool {
    let Some((_, suffix)) = host.rsplit_once('.') else {
        return false;
    };
    if host.len() > 253
        || suffix.len() < 2
        || !suffix.bytes().all(|c| c.is_ascii_alphabetic())
        || matches!(
            suffix,
            "local"
                | "localdomain"
                | "lan"
                | "home"
                | "internal"
                | "intranet"
                | "corp"
                | "private"
                | "arpa"
                | "onion"
                | "invalid"
                | "test"
                | "example"
                | "alt"
                | "svc"
                | "cluster"
                | "consul"
        )
    {
        return false;
    }
    host.split('.').all(|label| {
        !label.is_empty()
            && label.len() <= 63
            && !label.starts_with('-')
            && !label.ends_with('-')
            && !label.starts_with("xn--")
            && !matches!(label, "localhost" | "ip6-localhost" | "localhost6")
            && label
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'-')
    })
}

fn identifier(s: &str) -> bool {
    s.starts_with(|c: char| c.is_ascii_alphanumeric())
        && !s.ends_with('.')
        && !s.contains("..")
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b'.'))
}

pub(super) fn destination(provider: Provider, endpoint: &str) -> Result<String, Fault> {
    if matches!(provider, Provider::Local) {
        return if endpoint.is_empty() {
            Ok("http://127.0.0.1:11434/api/chat".into())
        } else {
            Err(Fault::Invalid)
        };
    }
    // URL parsing can erase dot segments, empty userinfo, whitespace and
    // backslashes. Require an unambiguous original spelling first.
    if endpoint.len() > MAX_ENDPOINT
        || endpoint.bytes().any(|b| !b.is_ascii_graphic())
        || endpoint.contains(['@', '%', '\\', '?', '#'])
    {
        return Err(Fault::Invalid);
    }
    let (scheme, rest) = endpoint.split_once("://").ok_or(Fault::Invalid)?;
    if !scheme.eq_ignore_ascii_case("https") {
        return Err(Fault::Invalid);
    }
    let (authority, path) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
    let hostname = if let Some((host, port)) = authority.split_once(':') {
        if port.starts_with('0')
            || !port.bytes().all(|c| c.is_ascii_digit())
            || port.parse::<u16>().is_err()
        {
            return Err(Fault::Invalid);
        }
        host
    } else {
        authority
    };
    let base = path.strip_suffix('/').unwrap_or(path);
    if !base.split('/').skip(1).all(identifier) || TOKEN.is_match(endpoint) {
        return Err(Fault::Invalid);
    }
    let mut url = Url::parse(endpoint).map_err(|_| Fault::Invalid)?;
    let host = url.domain().ok_or(Fault::Invalid)?;
    if !host.eq_ignore_ascii_case(hostname) || !domain(host) {
        return Err(Fault::Invalid);
    }
    if base.ends_with(CHAT) {
        url.set_path(base)
    } else {
        url.set_path(&format!("{base}{CHAT}"))
    }
    if url.as_str().len() > MAX_ENDPOINT {
        return Err(Fault::Invalid);
    }
    Ok(url.to_string())
}

// A cloud tag can trigger forwarding even when the HTTP endpoint is local.
static UNSUITABLE_MODEL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?ix)(?:^|[-./_:])
            (?: cloud | embed(?:dings?)? | re[-_]?rank(?:er|ing)? | vector | bge | e5
                | gte | colbert | all-minilm | sentence-transformers | whisper | tts
                | dall-e | gpt-image | stable-diffusion | moderation )
            (?:$|[-./_:])",
    )
    .expect("static model classifier")
});

pub(super) fn model(name: &str) -> Result<(), Fault> {
    if name.len() > 128
        || !name.split(['/', ':']).all(identifier)
        || UNSUITABLE_MODEL.is_match(name)
        || TOKEN.is_match(name)
    {
        return Err(Fault::Invalid);
    }
    Ok(())
}

static INVISIBLE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"[\p{Cf}\p{Default_Ignorable_Code_Point}\p{Zl}\p{Zp}\x{2800}]|[\p{Zs}&&[^ ]]")
        .expect("static Unicode categories")
});

// Credentials whose boundaries are ambiguous are never previewed. In
// particular, masking just a PEM header would leave the body intact.
static UNSAFE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"(?ix)
        (?:begin|end)[\s_-]+(?:[a-z0-9]+[\s_-]+){0,5}(?:private|secret)[\s_-]+key
        | putty-user-key-file- | openssh-key-v1 | b3BlbnNzaC1rZXktdjE
        | [a-z][a-z0-9+.-]*://[^\s/?\#]+@
        | (?:password|passphrase|secret|api(?:[_-]|%(?:25)*(?:5f|2d|20))?key|token|authorization)
          %(?:25)*3[ad]
    "#,
    )
    .expect("static credential blockers")
});

static FIELD: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"(?ix)
        (?: (?:password|passwd|passphrase|passcode|pwd|secret|api[-_\x20]?key|private[-_\x20]?key
            |access[-_\x20]?key(?:[-_\x20]?id)?|auth(?:orization)?|token|cookie|session[-_\x20]?id
            |signature|credentials?|密码|密碼|口令|令牌|密钥|金鑰|私钥
            |(?-u:\b)(?:key|sig|jwt|pass|session))
            \\? ["']? \s* [:=：] \s*
        | --(?:password|passphrase|api-key|token|secret|user|proxy-user|oauth2-bearer)\s+
        | \bcurl\b[^\r\n]*?\s-u
        | \b(?:sshpass|mysql|docker\s+login)\b[^\r\n]*?\s-p
        | \bredis-cli\b[^\r\n]*?\s-a
        | \bbearer\s+
        )
    "#,
    )
    .expect("static credential fields")
});

static TOKEN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"(?ix)
        (?-u:\b)(?:sk[-_]|rk_live_|gh[pousr]_|github_pat_|glpat-|xox[a-z]-|xapp-|hf_|npm_
                   |ya29\.|AIza|AKIA|dop_v1_)
        [a-z0-9._~+/=-]{4,}
        | (?-i:ASIA[A-Z0-9]{16})
        | eyJ[a-z0-9_-]+\.[a-z0-9_-]+\.[a-z0-9_-]*
        | \bbasic\s+[a-z0-9+/]{12,}={0,2}
        "#,
    )
    .expect("static token recognizer")
});

static EMAIL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"[\w.!$%&'*+/=?^_{}|~-]+@[\w.-]+").expect("static email recognizer")
});

fn multiline(value: &str) -> bool {
    // Quoted JSON embedded in a log line has escaped outer quotes. Require
    // an unambiguous end of value before treating this as a one-line field.
    if let Some(escaped) = value.strip_prefix(r#"\""#) {
        return !escaped.match_indices(r#"\""#).any(|(i, _)| {
            let rest = escaped[i + 2..].trim_start();
            !escaped[..i].ends_with('\\') && (rest.is_empty() || rest.starts_with([',', '}', ']']))
        });
    }
    if value.is_empty()
        || value.starts_with(['|', '>', '{', '[', '\\'])
        || value.ends_with('\\')
        || value.eq_ignore_ascii_case("basic")
        || value.eq_ignore_ascii_case("bearer")
        || value.starts_with("\"\"\"")
        || value.starts_with("'''")
    {
        return true;
    }
    let Some(quote @ ('\'' | '"' | '`')) = value.chars().next() else {
        return false;
    };
    let mut chars = value[1..].chars();
    while let Some(c) = chars.next() {
        if c == quote {
            return false;
        }
        if c == '\\' {
            chars.next();
        }
    }
    true
}

pub(super) fn redact(input: &str) -> Result<String, Fault> {
    if input.len() > MAX_TEXT {
        return Err(Fault::Limit);
    }
    if input.trim().is_empty()
        || input
            .chars()
            .any(|c| c.is_control() && !matches!(c, '\t' | '\n' | '\r'))
        || INVISIBLE.is_match(input)
    {
        return Err(Fault::Invalid);
    }
    if UNSAFE.is_match(input) {
        return Err(Fault::Sensitive);
    }
    let mut out = String::with_capacity(input.len());
    let mut lines = input.split_inclusive('\n').peekable();
    while let Some(line) = lines.next() {
        let text = line
            .strip_suffix("\r\n")
            .or_else(|| line.strip_suffix('\n'))
            .unwrap_or(line);
        if text.contains('\r') {
            return Err(Fault::Invalid);
        }
        let mut fields = FIELD.find_iter(text);
        let field = fields.next();
        let prefix = if let Some(field) = field {
            // A field may contain whitespace, escaped quotes or additional
            // cookie pairs. Mask the whole remainder, not only the first word.
            if let Some(next) = lines.peek()
                && (next.starts_with([' ', '\t'])
                    || std::iter::once(field)
                        .chain(fields)
                        .any(|key| multiline(text[key.end()..].trim())))
            {
                return Err(Fault::Sensitive);
            }
            &text[..field.start()]
        } else {
            text
        };
        // An address can contain a token-like suffix in its local part.
        let masked = EMAIL.replace_all(prefix, MASK);
        out.push_str(&TOKEN.replace_all(&masked, MASK));
        if field.is_some() {
            out.push_str(MASK)
        }
        out.push_str(&line[text.len()..]);
    }
    if out.len() > MAX_TEXT {
        return Err(Fault::Limit);
    }
    Ok(out)
}
