# SigmaOS-hyprctl

Hyprland IPC client for SigmaOS — send requests to the Hyprland socket and render replies (optionally as JSON).

- **Category:** Desktop/UI
- **Engine:** desktop
- **Language:** Rust

## Usage

```sh
hyprctl [--socket PATH] [--json] <request...>
```

Speaks the Hyprland IPC protocol over `$XDG_RUNTIME_DIR/hypr/` sockets; `--json` selects structured output.

## Build & Test

```sh
cargo build
cargo test
```

Tests follow AAA pattern (`tests/integration_test.rs`).

Part of the SigmaOS multi-repository component ecosystem.

## See Also

- [SigmaOS](https://github.com/AaryanSinghChauhan09/SigmaOS) — fleet connector and registry
