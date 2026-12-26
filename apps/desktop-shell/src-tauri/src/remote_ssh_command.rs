//! POSIX remote command used by [`crate::remote_ssh`] to run `codexhost web ssh-handshake --json`
//! over OpenSSH.
//!
//! Mirrors `packages/web-server/src/peer-ssh-remote-commands.ts`
//! (`buildRemoteHandshakeCommand` + `REMOTE_NODE_HELPERS`): locate a compatible Node.js binary
//! and the user-level `codexhost` install without relying on the remote login shell `PATH`.
//! Keep both implementations in sync.

const REMOTE_HANDSHAKE_SCRIPT: &str = r##"_ch_max_seen_score=0
_ch_max_seen_ver=""
_ch_has_compat_node=0
_ch_nvm=${NVM_DIR:-"$HOME/.nvm"}
_ch_check_node() {
  [ -n "$1" ] && [ -x "$1" ] || return 1
  _ch_raw=$("$1" -v 2>/dev/null | head -n 1)
  _ch_ver=${_ch_raw#v}
  case "$_ch_ver" in *.*) ;; *) return 1 ;; esac
  _ch_maj=${_ch_ver%%.*}
  _ch_rest=${_ch_ver#*.}
  _ch_min=${_ch_rest%%.*}
  case "$_ch_rest" in *.*) _ch_pat=${_ch_rest#*.} ;; *) _ch_pat=0 ;; esac
  _ch_pat=${_ch_pat%%-*}
  _ch_pat=${_ch_pat%%+*}
  case "$_ch_maj" in ""|*[!0-9]*) return 1 ;; esac
  case "$_ch_min" in ""|*[!0-9]*) return 1 ;; esac
  case "$_ch_pat" in ""|*[!0-9]*) _ch_pat=0 ;; esac
  _ch_score=$((_ch_maj * 1000000 + _ch_min * 1000 + _ch_pat))
  if [ "$_ch_score" -gt "$_ch_max_seen_score" ]; then
    _ch_max_seen_score=$_ch_score
    _ch_max_seen_ver="$_ch_maj.$_ch_min.$_ch_pat"
  fi
  if [ "$_ch_maj" -ge 24 ] || { [ "$_ch_maj" -eq 22 ] && [ "$_ch_min" -ge 19 ]; }; then
    _ch_has_compat_node=1
    return 0
  fi
  return 1
}
_ch_npm_for_node() {
  _ch_ndir=$(dirname "$1")
  if [ -x "$_ch_ndir/npm" ]; then
    _ch_npm="$_ch_ndir/npm"
    return 0
  fi
  if [ "$2" = "1" ]; then
    _ch_npm=$(command -v npm 2>/dev/null || true)
    if [ -n "$_ch_npm" ] && [ -x "$_ch_npm" ]; then
      return 0
    fi
  fi
  _ch_npm=""
  return 1
}
_ch_select_node() {
  _ch_node=""
  _ch_npm=""
  _ch_cur=$(command -v node 2>/dev/null || true)
  if [ -n "$_ch_cur" ] && _ch_check_node "$_ch_cur"; then
    if [ "$1" != "1" ] || _ch_npm_for_node "$_ch_cur" 1; then
      _ch_node="$_ch_cur"
      return 0
    fi
  fi
  if [ -r "$_ch_nvm/alias/default" ]; then
    _ch_def=$(head -n 1 "$_ch_nvm/alias/default" 2>/dev/null | tr -d " \t\r\n")
    _ch_hops=0
    while [ -n "$_ch_def" ] && [ "$_ch_hops" -lt 4 ] && [ -r "$_ch_nvm/alias/$_ch_def" ]; do
      _ch_def=$(head -n 1 "$_ch_nvm/alias/$_ch_def" 2>/dev/null | tr -d " \t\r\n")
      _ch_hops=$((_ch_hops + 1))
    done
    case "$_ch_def" in
      [0-9]*|v[0-9]*)
        _ch_pref="v${_ch_def#v}"
        _ch_best=""
        _ch_best_score=0
        _ch_best_npm=""
        for _ch_c in "$_ch_nvm/versions/node/$_ch_pref"/bin/node "$_ch_nvm/versions/node/$_ch_pref".*/bin/node; do
          if _ch_check_node "$_ch_c"; then
            if [ "$1" != "1" ] || _ch_npm_for_node "$_ch_c" 0; then
              if [ "$_ch_score" -gt "$_ch_best_score" ]; then
                _ch_best="$_ch_c"
                _ch_best_score=$_ch_score
                _ch_best_npm="$_ch_npm"
              fi
            fi
          fi
        done
        if [ -n "$_ch_best" ]; then
          _ch_node="$_ch_best"
          _ch_npm="$_ch_best_npm"
          return 0
        fi
        ;;
    esac
  fi
  for _ch_c in \
    "$HOME/.fnm/current/bin/node" \
    "$HOME/.fnm/aliases/default/bin/node" \
    "$HOME/.local/share/fnm/aliases/default/bin/node" \
    "$HOME/Library/Application Support/fnm/aliases/default/bin/node" \
    "$HOME/.volta/bin/node" \
    "$HOME/.local/share/mise/shims/node" \
    "$HOME/.asdf/shims/node" \
    "$HOME/.local/bin/node" \
    "$HOME/.npm-global/bin/node"; do
    if _ch_check_node "$_ch_c"; then
      if [ "$1" != "1" ] || _ch_npm_for_node "$_ch_c" 0; then
        _ch_node="$_ch_c"
        return 0
      fi
    fi
  done
  _ch_best=""
  _ch_best_score=0
  _ch_best_npm=""
  for _ch_c in \
    "$_ch_nvm"/versions/node/*/bin/node \
    "$HOME"/.fnm/node-versions/*/installation/bin/node \
    "$HOME"/.local/share/fnm/node-versions/*/installation/bin/node \
    "$HOME/Library/Application Support/fnm"/node-versions/*/installation/bin/node \
    "$HOME"/.local/share/mise/installs/node/*/bin/node \
    "$HOME"/.asdf/installs/nodejs/*/bin/node \
    "$HOME"/.local/toolchains/node-*/bin/node; do
    if _ch_check_node "$_ch_c"; then
      if [ "$1" != "1" ] || _ch_npm_for_node "$_ch_c" 0; then
        if [ "$_ch_score" -gt "$_ch_best_score" ]; then
          _ch_best="$_ch_c"
          _ch_best_score=$_ch_score
          _ch_best_npm="$_ch_npm"
        fi
      fi
    fi
  done
  if [ -n "$_ch_best" ]; then
    _ch_node="$_ch_best"
    _ch_npm="$_ch_best_npm"
    return 0
  fi
  for _ch_c in \
    "/opt/homebrew/bin/node" \
    "/usr/local/bin/node" \
    "/opt/homebrew/opt/node@24/bin/node" \
    "/opt/homebrew/opt/node@22/bin/node" \
    "/usr/local/opt/node@24/bin/node" \
    "/usr/local/opt/node@22/bin/node"; do
    if _ch_check_node "$_ch_c"; then
      if [ "$1" != "1" ] || _ch_npm_for_node "$_ch_c" 0; then
        _ch_node="$_ch_c"
        return 0
      fi
    fi
  done
  _ch_best=""
  _ch_best_score=0
  _ch_best_npm=""
  for _ch_c in "/usr/local/n/versions/node"/*/bin/node; do
    if _ch_check_node "$_ch_c"; then
      if [ "$1" != "1" ] || _ch_npm_for_node "$_ch_c" 0; then
        if [ "$_ch_score" -gt "$_ch_best_score" ]; then
          _ch_best="$_ch_c"
          _ch_best_score=$_ch_score
          _ch_best_npm="$_ch_npm"
        fi
      fi
    fi
  done
  if [ -n "$_ch_best" ]; then
    _ch_node="$_ch_best"
    _ch_npm="$_ch_best_npm"
    return 0
  fi
  return 1
}
_ch_is_node_script() {
  _ch_hdr=$(dd if="$1" bs=128 count=1 2>/dev/null | tr -d "\000" | head -n 1)
  case "$_ch_hdr" in
    "#!"*node*) return 0 ;;
    *) return 1 ;;
  esac
}
_ch_select_node 0 || true
_ch_bin=""
if [ -n "$_ch_node" ]; then
  _ch_ndir=$(dirname "$_ch_node")
  if [ -x "$_ch_ndir/codexhost" ]; then
    _ch_bin="$_ch_ndir/codexhost"
  elif [ -x "$_ch_ndir/npm" ]; then
    _ch_prefix=$(PATH="$_ch_ndir:$PATH" "$_ch_ndir/npm" prefix -g 2>/dev/null || true)
    if [ -n "$_ch_prefix" ] && [ -x "$_ch_prefix/bin/codexhost" ]; then
      _ch_bin="$_ch_prefix/bin/codexhost"
    fi
  fi
fi
if [ -z "$_ch_bin" ]; then
  _ch_bin=$(command -v codexhost 2>/dev/null || true)
fi
if [ -z "$_ch_bin" ]; then
  for _ch_b in \
    "$HOME/.local/bin/codexhost" \
    "$HOME/.npm-global/bin/codexhost" \
    "/usr/local/bin/codexhost" \
    "/opt/homebrew/bin/codexhost" \
    "$HOME/.volta/bin/codexhost" \
    "$HOME/.local/share/mise/shims/codexhost" \
    "$HOME/.asdf/shims/codexhost" \
    "$HOME/.fnm/current/bin/codexhost" \
    "$HOME/.fnm/aliases/default/bin/codexhost" \
    "$HOME/.local/share/fnm/aliases/default/bin/codexhost" \
    "$HOME/Library/Application Support/fnm/aliases/default/bin/codexhost"; do
    if [ -x "$_ch_b" ]; then
      _ch_bin="$_ch_b"
      break
    fi
  done
fi
if [ -z "$_ch_bin" ]; then
  _ch_best_b=""
  _ch_best_b_node=""
  _ch_best_b_score=0
  _ch_fallback_b=""
  for _ch_b in \
    "$_ch_nvm"/versions/node/*/bin/codexhost \
    "$HOME"/.fnm/node-versions/*/installation/bin/codexhost \
    "$HOME"/.local/share/fnm/node-versions/*/installation/bin/codexhost \
    "$HOME/Library/Application Support/fnm"/node-versions/*/installation/bin/codexhost \
    "$HOME"/.local/share/mise/installs/node/*/bin/codexhost \
    "$HOME"/.asdf/installs/nodejs/*/bin/codexhost \
    "/usr/local/n/versions/node"/*/bin/codexhost; do
    if [ -x "$_ch_b" ]; then
      _ch_bdir=$(dirname "$_ch_b")
      if _ch_check_node "$_ch_bdir/node"; then
        if [ "$_ch_score" -gt "$_ch_best_b_score" ]; then
          _ch_best_b="$_ch_b"
          _ch_best_b_node="$_ch_bdir/node"
          _ch_best_b_score=$_ch_score
        fi
      elif [ -z "$_ch_fallback_b" ]; then
        _ch_fallback_b="$_ch_b"
      fi
    fi
  done
  if [ -n "$_ch_best_b" ]; then
    _ch_bin="$_ch_best_b"
    _ch_node="$_ch_best_b_node"
  elif [ -n "$_ch_fallback_b" ]; then
    _ch_bin="$_ch_fallback_b"
  fi
fi
if [ -z "$_ch_bin" ] && command -v npm >/dev/null 2>&1; then
  _ch_prefix=$(npm prefix -g 2>/dev/null || true)
  if [ -n "$_ch_prefix" ] && [ -x "$_ch_prefix/bin/codexhost" ]; then
    _ch_bin="$_ch_prefix/bin/codexhost"
  fi
fi
if [ -z "$_ch_bin" ]; then
  printf "__CODEXHOST_SSH_MISSING__\n"
  exit 127
fi
if _ch_is_node_script "$_ch_bin"; then
  if [ -n "$_ch_node" ]; then
    if [ -n "${1:-}" ]; then
      exec "$_ch_node" "$_ch_bin" web ssh-handshake --json --data "$1"
    else
      exec "$_ch_node" "$_ch_bin" web ssh-handshake --json
    fi
  elif [ -n "$_ch_max_seen_ver" ]; then
    printf "__CODEXHOST_SSH_NODE_UNSUPPORTED__=%s\n" "$_ch_max_seen_ver"
    exit 1
  fi
fi
if [ -n "${1:-}" ]; then
  exec "$_ch_bin" web ssh-handshake --json --data "$1"
else
  exec "$_ch_bin" web ssh-handshake --json
fi"##;

/// POSIX single-quote a value so `sh -c` receives it verbatim.
pub(crate) fn posix_shell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

/// Wrap the remote handshake script in `sh -c`, passing the optional data dir as `$1`.
pub(crate) fn build_remote_handshake_command(remote_data_dir: Option<&str>) -> String {
    let mut command = format!("sh -c {}", posix_shell_quote(REMOTE_HANDSHAKE_SCRIPT));
    if let Some(data_dir) = remote_data_dir {
        command.push_str(" _ ");
        command.push_str(&posix_shell_quote(data_dir));
    }
    command
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wraps_the_remote_handshake_script_with_an_optional_data_dir() {
        let plain = build_remote_handshake_command(None);
        assert!(plain.starts_with("sh -c '"));
        assert!(plain.ends_with("web ssh-handshake --json\nfi'"));
        assert!(!plain.contains(" _ "));
        let with_data = build_remote_handshake_command(Some("/srv/codex host's data"));
        assert!(
            with_data.ends_with("web ssh-handshake --json\nfi' _ '/srv/codex host'\\''s data'")
        );
    }

    #[test]
    fn quotes_embedded_single_quotes() {
        assert_eq!(posix_shell_quote("it's"), "'it'\\''s'");
        assert_eq!(posix_shell_quote("plain"), "'plain'");
    }
}
