//! One-time loopback password broker and client for OpenSSH `SSH_ASKPASS`.
//!
//! The parent process serves a single password over a loopback HTTP callback guarded by a
//! one-time 32-byte bearer token; the same executable is spawned by OpenSSH as `SSH_ASKPASS`
//! (`CODEXHOST_SHELL_ASKPASS_MODE=1`), forwards the prompt, and prints the reply.

use std::env;
use std::io::{Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::remote_ssh::{SshFailure, SshFailureKind};

const ASKPASS_MODE_ENV: &str = "CODEXHOST_SHELL_ASKPASS_MODE";
const ASKPASS_URL_ENV: &str = "CODEXHOST_SHELL_ASKPASS_URL";
const ASKPASS_TOKEN_ENV: &str = "CODEXHOST_SHELL_ASKPASS_TOKEN";
const ASKPASS_PATH: &str = "/askpass";
const MAX_ASKPASS_REQUEST_BYTES: usize = 16 * 1024;
const MAX_ASKPASS_BODY_BYTES: usize = 8 * 1024;
const ASKPASS_CLIENT_TIMEOUT: Duration = Duration::from_secs(120);

/// The one-time loopback password broker for OpenSSH `SSH_ASKPASS`.
pub(crate) struct AskpassSession {
    url: String,
    token: String,
    executable: String,
    stop: Arc<AtomicBool>,
    handle: Option<thread::JoinHandle<()>>,
}

impl AskpassSession {
    pub(crate) fn start(password: &str) -> Result<Self, SshFailure> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).map_err(|error| {
            SshFailure::new(
                SshFailureKind::Failed,
                format!("Could not start the SSH password helper: {error}"),
            )
        })?;
        listener.set_nonblocking(true).map_err(|error| {
            SshFailure::new(
                SshFailureKind::Failed,
                format!("Could not configure the SSH password helper: {error}"),
            )
        })?;
        let port = listener
            .local_addr()
            .map_err(|_| {
                SshFailure::new(
                    SshFailureKind::Failed,
                    "Could not read the password helper port",
                )
            })?
            .port();
        let executable = env::current_exe()
            .map(|path| path.to_string_lossy().into_owned())
            .map_err(|error| {
                SshFailure::new(
                    SshFailureKind::Failed,
                    format!("Could not locate the CodexHost shell executable: {error}"),
                )
            })?;
        let mut random = [0_u8; 32];
        getrandom::fill(&mut random).map_err(|error| {
            SshFailure::new(
                SshFailureKind::Failed,
                format!("Could not generate a one-time SSH helper token: {error}"),
            )
        })?;
        let token: String = random.iter().map(|byte| format!("{byte:02x}")).collect();
        let stop = Arc::new(AtomicBool::new(false));
        let password = Arc::new(Mutex::new(Some(password.as_bytes().to_vec())));
        let server_token = token.clone();
        let server_stop = Arc::clone(&stop);
        let handle =
            thread::spawn(move || serve_askpass(listener, server_token, password, server_stop));
        Ok(AskpassSession {
            url: format!("http://127.0.0.1:{port}{ASKPASS_PATH}"),
            token,
            executable,
            stop,
            handle: Some(handle),
        })
    }

    pub(crate) fn environment(&self) -> Vec<(&'static str, String)> {
        vec![
            (ASKPASS_MODE_ENV, "1".to_owned()),
            (ASKPASS_URL_ENV, self.url.clone()),
            (ASKPASS_TOKEN_ENV, self.token.clone()),
            ("SSH_ASKPASS", self.executable.clone()),
            ("SSH_ASKPASS_REQUIRE", "force".to_owned()),
            ("DISPLAY", "codexhost:0".to_owned()),
        ]
    }
}

impl Drop for AskpassSession {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

#[derive(Deserialize)]
struct AskpassPrompt {
    #[serde(default)]
    prompt: String,
}

#[derive(Serialize)]
struct AskpassReply<'a> {
    ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    response: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<&'a str>,
}

#[derive(Deserialize)]
struct AskpassClientReply {
    ok: bool,
    #[serde(default)]
    response: Option<String>,
}

struct AskpassHttpRequest {
    head: String,
    body: String,
}

fn serve_askpass(
    listener: TcpListener,
    token: String,
    password: Arc<Mutex<Option<Vec<u8>>>>,
    stop: Arc<AtomicBool>,
) {
    while !stop.load(Ordering::Relaxed) {
        match listener.accept() {
            Ok((mut stream, _)) => {
                let _ = stream.set_nonblocking(false);
                let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
                serve_askpass_connection(&mut stream, &token, &password);
            }
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(20));
            }
            Err(_) => break,
        }
    }
}

fn serve_askpass_connection(
    stream: &mut TcpStream,
    token: &str,
    password: &Mutex<Option<Vec<u8>>>,
) {
    let Some(request) = read_askpass_request(stream) else {
        return;
    };
    let request_line = request.head.lines().next().unwrap_or_default();
    if !request_line.starts_with(&format!("POST {ASKPASS_PATH} ")) {
        let body = serde_json::to_string(&AskpassReply {
            ok: false,
            response: None,
            error: Some("not found"),
        })
        .unwrap_or_default();
        let _ = write_askpass_response(stream, "404 Not Found", &body);
        return;
    }
    if !bearer_matches(&request.head, token) {
        let body = serde_json::to_string(&AskpassReply {
            ok: false,
            response: None,
            error: Some("unauthorized"),
        })
        .unwrap_or_default();
        let _ = write_askpass_response(stream, "401 Unauthorized", &body);
        return;
    }
    let prompt = serde_json::from_str::<AskpassPrompt>(&request.body)
        .map(|value| value.prompt)
        .unwrap_or_default();
    let body = if is_host_key_confirmation(&prompt) {
        serde_json::to_string(&AskpassReply {
            ok: false,
            response: None,
            error: Some("host key confirmation is not supported"),
        })
    } else if let Some(secret) = take_password(password) {
        serde_json::to_string(&AskpassReply {
            ok: true,
            response: Some(&secret),
            error: None,
        })
    } else {
        serde_json::to_string(&AskpassReply {
            ok: false,
            response: None,
            error: Some("no password available"),
        })
    };
    let _ = write_askpass_response(stream, "200 OK", &body.unwrap_or_default());
}

fn take_password(password: &Mutex<Option<Vec<u8>>>) -> Option<String> {
    let mut guard = password.lock().ok()?;
    let mut secret = guard.take()?;
    let answer = String::from_utf8_lossy(&secret).into_owned();
    secret.fill(0);
    Some(answer)
}

fn is_host_key_confirmation(prompt: &str) -> bool {
    let text = prompt.trim().to_ascii_lowercase();
    text.contains("continue connecting")
        || text.contains("authenticity of host")
        || text.contains("fingerprint is")
        || (text.contains("host key") && text.contains("yes/no"))
}

fn bearer_matches(head: &str, token: &str) -> bool {
    let expected = format!("bearer {token}");
    head.lines()
        .filter_map(|line| line.split_once(':'))
        .filter(|(name, _)| name.trim().eq_ignore_ascii_case("authorization"))
        .any(|(_, value)| {
            constant_time_eq(
                value.trim().to_ascii_lowercase().as_bytes(),
                expected.as_bytes(),
            )
        })
}

fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    let mut diff = 0_u8;
    for (left_byte, right_byte) in left.iter().zip(right) {
        diff |= left_byte ^ right_byte;
    }
    diff == 0
}

fn read_askpass_request(stream: &mut TcpStream) -> Option<AskpassHttpRequest> {
    let mut buffer = Vec::new();
    let mut chunk = [0_u8; 1024];
    loop {
        if let Some(head_end) = find_bytes(&buffer, b"\r\n\r\n") {
            let head = String::from_utf8_lossy(&buffer[..head_end]).into_owned();
            let length = header_content_length(&head).min(MAX_ASKPASS_BODY_BYTES);
            let body_start = head_end + 4;
            while buffer.len() < body_start + length {
                let count = stream.read(&mut chunk).ok()?;
                if count == 0 {
                    break;
                }
                buffer.extend_from_slice(&chunk[..count]);
                if buffer.len() > MAX_ASKPASS_REQUEST_BYTES {
                    break;
                }
            }
            let end = buffer.len().min(body_start + length);
            let body = String::from_utf8_lossy(&buffer[body_start..end]).into_owned();
            return Some(AskpassHttpRequest { head, body });
        }
        if buffer.len() > MAX_ASKPASS_REQUEST_BYTES {
            return None;
        }
        let count = stream.read(&mut chunk).ok()?;
        if count == 0 {
            return None;
        }
        buffer.extend_from_slice(&chunk[..count]);
    }
}

fn find_bytes(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

fn header_content_length(head: &str) -> usize {
    head.lines()
        .filter_map(|line| line.split_once(':'))
        .find(|(name, _)| name.trim().eq_ignore_ascii_case("content-length"))
        .and_then(|(_, value)| value.trim().parse::<usize>().ok())
        .unwrap_or(0)
}

fn write_askpass_response(stream: &mut TcpStream, status: &str, body: &str) -> std::io::Result<()> {
    let response = format!(
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(response.as_bytes())
}

/// Entry used by `main.rs` before Tauri starts: handle `SSH_ASKPASS` prompts.
pub fn run_askpass_entry() -> Option<ExitCode> {
    if env::var(ASKPASS_MODE_ENV).ok().as_deref() != Some("1") {
        return None;
    }
    Some(match run_askpass_client() {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => ExitCode::FAILURE,
    })
}

fn run_askpass_client() -> Result<(), String> {
    let url = env::var(ASKPASS_URL_ENV).map_err(|_| "Missing SSH askpass URL".to_owned())?;
    let token = env::var(ASKPASS_TOKEN_ENV).map_err(|_| "Missing SSH askpass token".to_owned())?;
    let port = parse_askpass_url(&url)?;
    let prompt = env::args().skip(1).collect::<Vec<_>>().join(" ");
    let body = serde_json::json!({ "prompt": prompt }).to_string();
    let address = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), port);
    let mut stream = TcpStream::connect_timeout(&address, Duration::from_secs(30))
        .map_err(|_| "Could not reach the SSH askpass helper".to_owned())?;
    let _ = stream.set_read_timeout(Some(ASKPASS_CLIENT_TIMEOUT));
    let request = format!(
        "POST {ASKPASS_PATH} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nAuthorization: Bearer {token}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    stream
        .write_all(request.as_bytes())
        .map_err(|_| "Could not send the SSH askpass request".to_owned())?;
    let mut response = String::new();
    stream
        .read_to_string(&mut response)
        .map_err(|_| "Could not read the SSH askpass response".to_owned())?;
    let (head, body) = response
        .split_once("\r\n\r\n")
        .ok_or_else(|| "Invalid SSH askpass response".to_owned())?;
    if !head.starts_with("HTTP/1.1 200") {
        return Err("SSH askpass helper rejected the request".to_owned());
    }
    let reply: AskpassClientReply =
        serde_json::from_str(body).map_err(|_| "Invalid SSH askpass payload".to_owned())?;
    if !reply.ok {
        return Err("SSH askpass request was rejected".to_owned());
    }
    let answer = reply
        .response
        .ok_or_else(|| "SSH askpass helper omitted the response".to_owned())?;
    let mut stdout = std::io::stdout().lock();
    stdout
        .write_all(answer.as_bytes())
        .and_then(|()| stdout.write_all(b"\n"))
        .and_then(|()| stdout.flush())
        .map_err(|_| "Could not write the SSH askpass response".to_owned())
}

fn parse_askpass_url(url: &str) -> Result<u16, String> {
    let rest = url
        .strip_prefix("http://127.0.0.1:")
        .ok_or_else(|| "SSH askpass URL must be loopback HTTP".to_owned())?;
    let (port, path) = rest
        .split_once('/')
        .ok_or_else(|| "SSH askpass URL is missing its path".to_owned())?;
    if format!("/{path}") != ASKPASS_PATH {
        return Err("SSH askpass URL has an unexpected path".to_owned());
    }
    port.parse::<u16>()
        .ok()
        .filter(|port| *port > 0)
        .ok_or_else(|| "SSH askpass URL has an invalid port".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn askpass_broker_consumes_the_password_once_and_refuses_host_keys() {
        let session = AskpassSession::start("s3cr3t-pass").unwrap();
        let password_body = serde_json::json!({ "prompt": "alice@gpu's password: " }).to_string();
        let first = post_askpass(&session.url, &session.token, &password_body);
        assert!(first.contains("\"ok\":true"), "{first}");
        assert!(first.contains("s3cr3t-pass"), "{first}");
        let second = post_askpass(&session.url, &session.token, &password_body);
        assert!(second.contains("\"ok\":false"), "{second}");
        let unauthorized = post_askpass(&session.url, "wrong-token", &password_body);
        assert!(unauthorized.contains("401"), "{unauthorized}");

        let host_key_session = AskpassSession::start("s3cr3t-pass").unwrap();
        let host_key_body = serde_json::json!({
            "prompt": "The authenticity of host 'gpu' can't be established. Continue connecting (yes/no)?"
        })
        .to_string();
        let reply = post_askpass(
            &host_key_session.url,
            &host_key_session.token,
            &host_key_body,
        );
        assert!(reply.contains("\"ok\":false"), "{reply}");
    }

    #[test]
    fn parses_strict_loopback_askpass_urls() {
        assert_eq!(
            parse_askpass_url("http://127.0.0.1:4400/askpass").unwrap(),
            4400
        );
        for url in [
            "http://localhost:4400/askpass",
            "https://127.0.0.1:4400/askpass",
            "http://127.0.0.2:4400/askpass",
            "http://127.0.0.1:4400/other",
            "http://127.0.0.1:0/askpass",
        ] {
            assert!(parse_askpass_url(url).is_err(), "{url}");
        }
    }

    fn post_askpass(url: &str, token: &str, body: &str) -> String {
        let port = parse_askpass_url(url).unwrap();
        let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
        let request = format!(
            "POST {ASKPASS_PATH} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nAuthorization: Bearer {token}\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        );
        stream.write_all(request.as_bytes()).unwrap();
        let mut response = String::new();
        stream.read_to_string(&mut response).unwrap();
        response
    }
}
