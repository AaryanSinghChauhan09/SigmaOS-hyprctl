//! Hyprland IPC client — the real `hyprctl` job.
//!
//! hyprctl talks to the running compositor over a Unix socket:
//! `$XDG_RUNTIME_DIR/hypr/<instance>/.socket.sock`. One command per
//! connection: the client writes the request, the compositor replies and
//! closes. Requests starting with `j/` return JSON; `dispatch`/`keyword`/
//! `reload` mutate state and reply `ok`.
//!
//! Socket discovery order:
//!   1. `--socket PATH` / `HYPRCTL_SOCKET` env
//!   2. `$XDG_RUNTIME_DIR/hypr/$HYPRLAND_INSTANCE_SIGNATURE/.socket.sock`
//!   3. first `$XDG_RUNTIME_DIR/hypr/*/.socket.sock` (single instance)

use std::fmt;
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Errors for IPC operations. Fail-fast: no silent fallbacks.
#[derive(Debug)]
pub enum IpcError {
    /// No compositor socket found / connect failed.
    NoSocket(String),
    /// Socket I/O failure.
    Io(std::io::Error),
    /// Compositor returned an error reply.
    Compositor(String),
}

impl fmt::Display for IpcError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoSocket(m) => write!(f, "no hyprland socket: {m}"),
            Self::Io(e) => write!(f, "ipc i/o error: {e}"),
            Self::Compositor(m) => write!(f, "compositor error: {m}"),
        }
    }
}

impl std::error::Error for IpcError {}

impl From<std::io::Error> for IpcError {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e)
    }
}

const DEFAULT_TIMEOUT: Duration = Duration::from_secs(5);

/// Locate the command socket. `override_path`/`HYPRCTL_SOCKET` win.
pub fn socket_path(override_path: Option<&Path>) -> Result<PathBuf, IpcError> {
    if let Some(p) = override_path {
        if p.exists() {
            return Ok(p.to_path_buf());
        }
        return Err(IpcError::NoSocket(format!(
            "{} does not exist",
            p.display()
        )));
    }
    if let Ok(p) = std::env::var("HYPRCTL_SOCKET") {
        let p = PathBuf::from(p);
        if p.exists() {
            return Ok(p);
        }
    }
    let runtime = std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| "/tmp".into());
    let hypr_dir = Path::new(&runtime).join("hypr");

    // 1. Explicit instance signature.
    if let Ok(sig) = std::env::var("HYPRLAND_INSTANCE_SIGNATURE") {
        if !sig.is_empty() {
            let p = hypr_dir.join(&sig).join(".socket.sock");
            if p.exists() {
                return Ok(p);
            }
        }
    }

    // 2. Exactly one instance directory with a socket.
    if let Ok(rd) = std::fs::read_dir(&hypr_dir) {
        let mut found = Vec::new();
        for e in rd.flatten() {
            let p = e.path().join(".socket.sock");
            if p.exists() {
                found.push(p);
            }
        }
        match found.len() {
            1 => return Ok(found.remove(0)),
            0 => {}
            _ => {
                return Err(IpcError::NoSocket(format!(
                    "multiple hyprland instances under {}; set HYPRLAND_INSTANCE_SIGNATURE",
                    hypr_dir.display()
                )))
            }
        }
    }
    Err(IpcError::NoSocket(format!(
        "no .socket.sock under {} (is Hyprland running?)",
        hypr_dir.display()
    )))
}

/// Send one request to the compositor and return its reply.
///
/// `request` is the raw hyprctl argument string, e.g. `"clients"`,
/// `"j/monitors"`, or `"dispatch exec firefox"`.
pub fn request_at(sock: &Path, request: &str) -> Result<String, IpcError> {
    let mut stream = UnixStream::connect(sock)
        .map_err(|e| IpcError::NoSocket(format!("connect {}: {e}", sock.display())))?;
    stream.set_read_timeout(Some(DEFAULT_TIMEOUT))?;
    stream.set_write_timeout(Some(DEFAULT_TIMEOUT))?;

    stream.write_all(request.as_bytes())?;
    stream.write_all(b"\n")?;
    stream.shutdown(std::net::Shutdown::Write)?;

    let mut buf = String::new();
    stream.read_to_string(&mut buf)?;
    let reply = buf.trim_end().to_string();
    if reply == "invalid" || reply.starts_with("Invalid") {
        return Err(IpcError::Compositor(reply));
    }
    Ok(reply)
}

/// Convenience: resolve the socket and send `request`.
pub fn request(request: &str) -> Result<String, IpcError> {
    request_with_socket(None, request)
}

pub fn request_with_socket(sock: Option<&Path>, request: &str) -> Result<String, IpcError> {
    let path = socket_path(sock)?;
    request_at(&path, request)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::BufRead;

    /// Spin up a one-shot fake compositor that replies `ok`.
    fn fake_socket(dir: &Path) -> PathBuf {
        let p = dir.join("fake.sock");
        let _ = std::fs::remove_file(&p);
        let listener = std::os::unix::net::UnixListener::bind(&p).unwrap();
        std::thread::spawn(move || {
            if let Ok((mut s, _)) = listener.accept() {
                let mut line = String::new();
                std::io::BufReader::new(&mut s)
                    .read_line(&mut line)
                    .unwrap();
                s.write_all(b"ok\n").unwrap();
            }
        });
        p
    }

    #[test]
    fn test_request_roundtrip() {
        // Arrange
        let dir = std::env::temp_dir().join(format!("hyprctl-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let sock = fake_socket(&dir);

        // Act
        let reply = request_at(&sock, "reload").unwrap();

        // Assert
        assert_eq!(reply, "ok");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_socket_path_explicit() {
        // Arrange
        let dir = std::env::temp_dir().join(format!("hyprctl-path-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let sock = fake_socket(&dir);

        // Act + Assert
        assert_eq!(socket_path(Some(&sock)).unwrap(), sock);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_socket_path_missing_errors() {
        // Arrange + Act + Assert
        let res = socket_path(Some(Path::new("/nonexistent/hypr.sock")));
        assert!(matches!(res, Err(IpcError::NoSocket(_))));
    }
}
