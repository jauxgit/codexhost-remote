//! Pure authorization decisions for Web commands that are available to the
//! registered active origin (a pure remote session as well as the local Web
//! UI), kept separate from the Tauri command plumbing so they can be tested.

use std::net::{Ipv4Addr, Ipv6Addr};

use url::{Host, Url};

use crate::Page;
use crate::navigation::is_live_web_document;

/// Whether `url` targets a loopback HTTP server (the local Host or an SSH tunnel).
pub(crate) fn is_loopback_http(url: &Url) -> bool {
    if url.scheme() != "http" {
        return false;
    }
    match url.host() {
        Some(Host::Ipv4(ip)) => ip == Ipv4Addr::LOCALHOST,
        Some(Host::Ipv6(ip)) => ip == Ipv6Addr::LOCALHOST,
        Some(Host::Domain(host)) => host.eq_ignore_ascii_case("localhost"),
        None => false,
    }
}

/// Resolves the loopback base URL for a native streaming download request.
///
/// The local home origin keeps its original behaviour. A pure remote session
/// (`home_login == None`) may stream only through a loopback entry URL — the
/// SSH tunnel — and never through a non-loopback HTTPS remote, where the
/// WebView's native download handles the request instead.
pub(crate) fn download_base_url(
    page: &Page,
    home_login: Option<&Url>,
    active_origin: Option<&Url>,
    remote_entry_url: Option<&Url>,
    current_url: &Url,
) -> Result<Url, String> {
    if !matches!(page, Page::Web) {
        return Err("Desktop shell commands are only available on the active Web UI page".into());
    }
    if !current_url.username().is_empty() || current_url.password().is_some() {
        return Err("Desktop shell commands are not permitted for URLs with userinfo".into());
    }
    if let Some(home) = home_login {
        return if is_live_web_document(current_url, home) {
            Ok(home.clone())
        } else {
            Err("Desktop shell commands are restricted to the local CodexHost Web origin".into())
        };
    }
    let registered = active_origin.ok_or("Downloads require an authenticated Web origin")?;
    if !is_live_web_document(current_url, registered) {
        return Err(
            "Desktop shell commands are restricted to the active CodexHost Web origin".into(),
        );
    }
    let entry = remote_entry_url.ok_or("Downloads require an authenticated Web origin")?;
    if !is_loopback_http(entry) {
        return Err(
            "Native streaming downloads are only available for local and SSH-tunnelled remotes"
                .into(),
        );
    }
    if !is_live_web_document(entry, registered) {
        return Err("Downloads must target the active remote origin".into());
    }
    Ok(entry.clone())
}

/// Whether native download progress events may be delivered to the document
/// currently loaded in the main window. The caller passes the authorized
/// origin: the local home login, or the registered remote origin of a pure
/// remote session.
pub(crate) fn should_emit_download_event(
    page: &Page,
    authorized_origin: Option<&Url>,
    current_url: Option<&Url>,
) -> bool {
    if !matches!(page, Page::Web) {
        return false;
    }
    let (Some(origin), Some(current)) = (authorized_origin, current_url) else {
        return false;
    };
    is_live_web_document(current, origin)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn url(raw: &str) -> Url {
        Url::parse(raw).unwrap()
    }

    #[test]
    fn local_home_downloads_keep_the_home_login_origin() {
        let home = url("http://127.0.0.1:4400/?token=secret");
        let page = url("http://127.0.0.1:4400/session/1");
        assert_eq!(
            download_base_url(&Page::Web, Some(&home), None, None, &page).unwrap(),
            home
        );
        assert!(
            download_base_url(
                &Page::Web,
                Some(&home),
                Some(&url("https://peer.example/")),
                Some(&url("https://peer.example/")),
                &url("https://peer.example/"),
            )
            .is_err()
        );
    }

    #[test]
    fn pure_remote_streaming_downloads_require_a_loopback_tunnel_entry() {
        let tunnel = url("http://127.0.0.1:54321/#token=secret");
        let origin = url("http://127.0.0.1:54321/");
        let page = url("http://127.0.0.1:54321/session/1");
        assert_eq!(
            download_base_url(&Page::Web, None, Some(&origin), Some(&tunnel), &page).unwrap(),
            tunnel
        );

        let remote = url("https://peer.example/#token=secret");
        let remote_origin = url("https://peer.example/");
        let remote_page = url("https://peer.example/session/1");
        let error = download_base_url(
            &Page::Web,
            None,
            Some(&remote_origin),
            Some(&remote),
            &remote_page,
        )
        .unwrap_err();
        assert!(error.contains("loopback") || error.contains("SSH"));
    }

    #[test]
    fn pure_remote_downloads_reject_unregistered_origins_and_non_web_pages() {
        let tunnel = url("http://127.0.0.1:54321/#token=secret");
        let tunnel_origin = url("http://127.0.0.1:54321/");
        let other_port = url("http://127.0.0.1:54322/");
        assert!(
            download_base_url(
                &Page::Web,
                None,
                Some(&tunnel_origin),
                Some(&tunnel),
                &other_port
            )
            .is_err()
        );
        assert!(download_base_url(&Page::Web, None, None, Some(&tunnel), &tunnel_origin).is_err());
        assert!(
            download_base_url(
                &Page::Onboarding,
                None,
                Some(&tunnel_origin),
                Some(&tunnel),
                &tunnel_origin
            )
            .is_err()
        );
        let with_userinfo = url("http://user@127.0.0.1:54321/");
        assert!(
            download_base_url(
                &Page::Web,
                None,
                Some(&tunnel_origin),
                Some(&tunnel),
                &with_userinfo
            )
            .is_err()
        );
    }

    #[test]
    fn pure_remote_ssh_tunnel_entry_resolves_to_a_loopback_download_endpoint() {
        let tunnel = url("http://127.0.0.1:54321/#token=secret");
        let origin = url("http://127.0.0.1:54321/");
        let page = url("http://127.0.0.1:54321/session/1");
        let base =
            download_base_url(&Page::Web, None, Some(&origin), Some(&tunnel), &page).unwrap();
        let endpoint = crate::download::LoopbackEndpoint::from_login_url(&base).unwrap();
        assert_eq!(endpoint.token, "secret");

        assert!(
            crate::download::LoopbackEndpoint::from_login_url(&url("http://127.0.0.1:54321/"))
                .unwrap_err()
                .contains("Missing local authentication token")
        );
        assert!(
            crate::download::LoopbackEndpoint::from_login_url(&url(
                "https://peer.example/#token=secret"
            ))
            .is_err()
        );
        assert!(
            crate::download::LoopbackEndpoint::from_login_url(&url(
                "http://127.0.0.1:54321/#token="
            ))
            .is_err()
        );
    }

    #[test]
    fn loopback_http_accepts_only_plain_local_hosts() {
        assert!(is_loopback_http(&url("http://127.0.0.1:4400/")));
        assert!(is_loopback_http(&url("http://localhost:4400/")));
        assert!(is_loopback_http(&url("http://[::1]:4400/")));
        assert!(!is_loopback_http(&url("https://127.0.0.1:4400/")));
        assert!(!is_loopback_http(&url("http://127.0.0.2:4400/")));
        assert!(!is_loopback_http(&url("http://peer.example/")));
    }

    #[test]
    fn pure_remote_download_events_follow_the_active_origin_exactly() {
        let remote = url("https://peer.example/");
        assert!(should_emit_download_event(
            &Page::Web,
            Some(&remote),
            Some(&url("https://peer.example/session/1"))
        ));
        assert!(!should_emit_download_event(
            &Page::Web,
            Some(&remote),
            Some(&url("https://other.example/"))
        ));
        assert!(!should_emit_download_event(&Page::Web, None, Some(&remote)));
        assert!(!should_emit_download_event(
            &Page::Onboarding,
            Some(&remote),
            Some(&remote)
        ));
    }
}
