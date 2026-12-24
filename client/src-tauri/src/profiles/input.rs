use super::{CONFLICT, INVALID_JUMP, Profile};
use std::net::IpAddr;

pub(super) const MAX_SAFE_INTEGER: i64 = (1 << 53) - 1;
const INVALID_FIELDS: &str = "请检查连接名称、分组和标签";
const INVALID_HOST: &str = "请填写有效的主机地址";
const INVALID_USER: &str = "请填写有效的用户名";
const INVALID_PORT: &str = "端口须为 1 到 65535 的整数";
const INVALID_AUTH: &str = "暂不支持此认证方式";

fn valid_id(id: &str) -> bool {
    id.len() == 32
        && id
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())
}

fn valid_text(input: &str, limit: usize) -> bool {
    input.len() <= limit * 4
        && input.chars().count() <= limit
        && !input.chars().any(|ch| {
            ch.is_control() || matches!(ch, '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        })
}

pub(super) fn valid_address(value: &str) -> bool {
    if value.parse::<IpAddr>().is_ok() {
        return true;
    }
    let dns = value.strip_suffix('.').unwrap_or(value);
    !dns.is_empty()
        && dns.len() <= 253
        && !dns.bytes().all(|b| b == b'.' || b.is_ascii_digit())
        && dns.split('.').all(|label| {
            (1..=63).contains(&label.len())
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
}

impl Profile {
    pub(crate) fn validate(&mut self) -> Result<u16, String> {
        let new = self.id.is_empty();
        if (new && self.version != 0)
            || (!new && (!valid_id(&self.id) || !(1..=MAX_SAFE_INTEGER).contains(&self.version)))
        {
            return Err(CONFLICT.into());
        }
        if !self.jump.is_empty() && (!valid_id(&self.jump) || self.jump == self.id) {
            return Err(INVALID_JUMP.into());
        }
        if !matches!(self.auth.as_str(), "password" | "agent" | "key" | "cert")
            || !self.key.is_empty()
            || !self.cert.is_empty()
        {
            return Err(INVALID_AUTH.into());
        }
        if !matches!(self.group.as_str(), "生产环境" | "测试环境" | "个人项目")
            || !valid_text(&self.name, 128)
            || self.name.trim().is_empty()
            || !valid_text(&self.tags, 512)
        {
            return Err(INVALID_FIELDS.into());
        }
        if !valid_text(&self.user, 128)
            || self.user.trim().is_empty()
            || self.user.trim().contains(['@', ':'])
            || self.user.trim().chars().any(char::is_whitespace)
        {
            return Err(INVALID_USER.into());
        }
        if !valid_text(&self.host, 254) || !valid_address(self.host.trim()) {
            return Err(INVALID_HOST.into());
        }
        if !valid_text(&self.port, 32) {
            return Err(INVALID_PORT.into());
        }
        let port = self.port.trim();
        let port = if port.is_empty() { "22" } else { port };
        if !port.bytes().all(|b| b.is_ascii_digit()) {
            return Err(INVALID_PORT.into());
        }
        let port = port
            .parse::<u16>()
            .ok()
            .filter(|n| *n > 0)
            .ok_or(INVALID_PORT)?;
        self.name = self.name.trim().to_owned();
        self.tags = self.tags.trim().to_owned();
        self.user = self.user.trim().to_owned();
        self.host = self.host.trim().to_ascii_lowercase();
        self.port = port.to_string();
        // A profile edit cannot manufacture a successful connection.
        self.used.clear();
        self.order = 0;
        Ok(port)
    }
}
