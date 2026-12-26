//! Relay v2 access-link construction for read-only `remote-peers-v1.json` records.

use serde::Deserialize;
use url::Url;

use crate::remote_targets::encode_uri_component;

const OFFICIAL_RELAY_URL: &str = "https://ws.chost.dev";
const OFFICIAL_RELAY_ENTRY_URL: &str = "https://app.chost.dev";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RawRelayV2 {
    pub(crate) relay_url: String,
    pub(crate) host_id: String,
    #[serde(default)]
    pub(crate) pin: Option<String>,
}

pub(crate) fn build_relay_v2_target(
    relay: &RawRelayV2,
    token: &str,
    name: &str,
) -> Result<(Url, String), String> {
    let raw_relay =
        Url::parse(relay.relay_url.trim()).map_err(|_| "Invalid Relay v2 address".to_owned())?;
    if !matches!(raw_relay.scheme(), "http" | "https" | "ws" | "wss")
        || raw_relay.username() != ""
        || raw_relay.password().is_some()
        || raw_relay.host_str().is_none()
    {
        return Err("Invalid Relay v2 address".into());
    }
    let host_id = relay.host_id.trim();
    if host_id.len() != 26
        || !host_id
            .bytes()
            .all(|byte| matches!(byte, b'a'..=b'z' | b'2'..=b'7'))
    {
        return Err("Invalid Relay v2 host id".into());
    }
    if let Some(pin) = relay.pin.as_deref()
        && (pin.len() != 43
            || !pin
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_')))
    {
        return Err("Invalid Relay v2 certificate pin".into());
    }
    if token.is_empty() {
        return Err("Relay v2 token is missing".into());
    }
    let normalized_relay = normalize_relay_base(&raw_relay);
    let navigable_relay = navigable_relay_url(&raw_relay);
    let official = http_relay_url(&normalized_relay).eq_ignore_ascii_case(OFFICIAL_RELAY_URL);
    let web_entry = if official {
        let search = navigable_relay
            .query()
            .map(|query| format!("?{query}"))
            .unwrap_or_default();
        format!("{OFFICIAL_RELAY_ENTRY_URL}{search}")
    } else {
        navigable_relay.to_string()
    };
    let entry = Url::parse(&web_entry).map_err(|_| "Invalid Relay v2 entry address".to_owned())?;
    let origin = entry.origin().ascii_serialization();
    let base_path = entry.path().trim_end_matches('/');
    let search = entry
        .query()
        .map(|query| format!("?{query}"))
        .unwrap_or_default();
    let prefix = format!("{origin}{base_path}/");
    let fragment = if official
        && let Some(compact) = compact_relay_fragment(host_id, token, relay.pin.as_deref(), name)
    {
        compact
    } else {
        let mut serializer = url::form_urlencoded::Serializer::new(String::new());
        serializer
            .append_pair("v", "2")
            .append_pair("relay", &normalized_relay)
            .append_pair("host", host_id)
            .append_pair("key", token);
        if let Some(pin) = relay.pin.as_deref() {
            serializer.append_pair("pin", pin);
        }
        if !name.trim().is_empty() {
            serializer.append_pair("name", name.trim());
        }
        serializer.finish()
    };
    let url = Url::parse(&format!("{prefix}{search}#{fragment}"))
        .map_err(|_| "Invalid Relay v2 access URL".to_owned())?;
    Ok((url, origin))
}

fn normalize_relay_base(url: &Url) -> String {
    let mut normalized = url.clone();
    normalized.set_query(None);
    normalized.set_fragment(None);
    let path = normalized.path().trim_end_matches('/').to_owned();
    normalized.set_path(&path);
    normalized.as_str().trim_end_matches('/').to_owned()
}

fn http_relay_url(raw: &str) -> String {
    if let Some(rest) = raw.strip_prefix("wss://") {
        format!("https://{rest}")
    } else if let Some(rest) = raw.strip_prefix("ws://") {
        format!("http://{rest}")
    } else {
        raw.to_owned()
    }
}

fn navigable_relay_url(url: &Url) -> Url {
    let mut navigable = url.clone();
    let scheme = match navigable.scheme() {
        "wss" => "https",
        "ws" => "http",
        "https" => "https",
        _ => "http",
    };
    let _ = navigable.set_scheme(scheme);
    navigable.set_fragment(None);
    let path = navigable.path().trim_end_matches('/').to_owned();
    navigable.set_path(&path);
    navigable
}

fn compact_relay_fragment(
    host_id: &str,
    token: &str,
    pin: Option<&str>,
    name: &str,
) -> Option<String> {
    let host_bytes = decode_base32_host_id(host_id)?;
    let key_bytes = decode_base64url_key(token)?;
    let mut payload = Vec::with_capacity(48);
    payload.extend_from_slice(&host_bytes);
    payload.extend_from_slice(&key_bytes);
    let blob = encode_base64url(&payload);
    if blob.len() != 64 {
        return None;
    }
    let mut fragment = format!("2.{blob}");
    if let Some(pin) = pin {
        fragment.push_str("&p=");
        fragment.push_str(&encode_uri_component(pin));
    }
    if !name.trim().is_empty() {
        fragment.push_str("&n=");
        fragment.push_str(&encode_uri_component(name.trim()));
    }
    Some(fragment)
}

fn decode_base32_host_id(value: &str) -> Option<[u8; 16]> {
    if value.len() != 26 {
        return None;
    }
    const ALPHABET: &[u8] = b"abcdefghijklmnopqrstuvwxyz234567";
    let mut output = [0_u8; 16];
    let mut bits = 0_u32;
    let mut accumulator = 0_u32;
    let mut offset = 0;
    for byte in value.bytes() {
        let index = ALPHABET.iter().position(|candidate| *candidate == byte)? as u32;
        accumulator = (accumulator << 5) | index;
        bits += 5;
        while bits >= 8 {
            bits -= 8;
            if offset >= output.len() {
                return None;
            }
            output[offset] = ((accumulator >> bits) & 0xff) as u8;
            offset += 1;
        }
    }
    (offset == output.len() && bits == 2 && accumulator & 0x3 == 0).then_some(output)
}

fn decode_base64url_key(value: &str) -> Option<[u8; 32]> {
    if value.len() != 43 {
        return None;
    }
    let mut output = [0_u8; 32];
    let mut bits = 0_u32;
    let mut accumulator = 0_u32;
    let mut offset = 0;
    for byte in value.bytes() {
        let digit = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'-' => 62,
            b'_' => 63,
            _ => return None,
        } as u32;
        accumulator = (accumulator << 6) | digit;
        bits += 6;
        while bits >= 8 {
            bits -= 8;
            if offset >= output.len() {
                return None;
            }
            output[offset] = ((accumulator >> bits) & 0xff) as u8;
            offset += 1;
        }
    }
    if offset != output.len() || bits != 2 || accumulator & 0x3 != 0 {
        return None;
    }
    (encode_base64url(&output) == value).then_some(output)
}

fn encode_base64url(bytes: &[u8]) -> String {
    const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut output = String::with_capacity(bytes.len().div_ceil(3) * 4);
    let mut index = 0;
    while index < bytes.len() {
        let first = bytes[index];
        let second = bytes.get(index + 1).copied();
        let third = bytes.get(index + 2).copied();
        output.push(ALPHABET[(first >> 2) as usize] as char);
        output
            .push(ALPHABET[(((first & 0x03) << 4) | (second.unwrap_or(0) >> 4)) as usize] as char);
        if let Some(second) = second {
            output.push(
                ALPHABET[(((second & 0x0f) << 2) | (third.unwrap_or(0) >> 6)) as usize] as char,
            );
        }
        if let Some(third) = third {
            output.push(ALPHABET[(third & 0x3f) as usize] as char);
        }
        index += 3;
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn official_relay_v2_uses_the_compact_browser_fragment() {
        let relay = RawRelayV2 {
            relay_url: "https://ws.chost.dev".into(),
            host_id: "aaaaaaaaaaaaaaaaaaaaaaaaaa".into(),
            pin: None,
        };
        let token = "A".repeat(43);
        let (url, origin) = build_relay_v2_target(&relay, &token, "").unwrap();
        assert_eq!(origin, "https://app.chost.dev");
        assert_eq!(
            url.as_str(),
            format!("https://app.chost.dev/#2.{}", "A".repeat(64))
        );
    }
}
