//! hyprctl — Hyprland IPC client for SigmaOS.
//!
//! Usage:
//!   hyprctl [--socket PATH] [--json] <request words...>
//!
//! Examples:
//!   hyprctl clients
//!   hyprctl -j monitors
//!   hyprctl dispatch exec firefox
//!   hyprctl keyword monitor HDMI-A-1,preferred,auto,1
//!   hyprctl reload
//!
//! The request is forwarded verbatim to the compositor socket; `-j`/`--json`
//! prefixes `j/` for a JSON reply. Socket resolution: --socket,
//! $HYPRCTL_SOCKET, $XDG_RUNTIME_DIR/hypr/$HYPRLAND_INSTANCE_SIGNATURE,
//! or the sole instance under $XDG_RUNTIME_DIR/hypr/.

use sigmaos_hyprctl::ipc;
use std::path::PathBuf;
use std::process::ExitCode;

const USAGE: &str = "usage: hyprctl [--socket PATH] [--json] <request...>";

fn usage() -> ! {
    eprintln!("{USAGE}");
    std::process::exit(2);
}

fn help() -> ! {
    println!("{USAGE}");
    std::process::exit(0);
}

fn main() -> ExitCode {
    let mut socket: Option<PathBuf> = None;
    let mut json = false;
    let mut words: Vec<String> = Vec::new();

    let mut it = std::env::args().skip(1);
    while let Some(a) = it.next() {
        match a.as_str() {
            "--socket" => socket = it.next().map(PathBuf::from),
            "-j" | "--json" => json = true,
            "-h" | "--help" => help(),
            _ => words.push(a),
        }
    }
    if words.is_empty() {
        usage();
    }

    let mut request = words.join(" ");
    if json && !request.starts_with("j/") {
        request = format!("j/{request}");
    }

    match ipc::request_with_socket(socket.as_deref(), &request) {
        Ok(reply) => {
            println!("{reply}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("hyprctl: {e}");
            ExitCode::FAILURE
        }
    }
}
