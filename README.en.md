# TouchMouse Agent

**English** | [中文](README.md)

The **desktop side** of TouchMouse: turn your iPhone / iPad into a trackpad and mouse for your computer over a Wi-Fi LAN. This repository contains the Rust Agent (input injection on macOS / Linux), the macOS menu bar app, the Linux tray, the wire protocol specification and test vectors.

> The phone app (Flutter) lives in a separate repository and is not part of this one; it discovers this Agent on the LAN or pairs via a QR code. See [docs/protocol.md](docs/protocol.md) for the protocol and flow.

## Platform support

| Platform | Desktop form | Injection | Status |
|---|---|---|---|
| macOS (Apple Silicon / Intel) | Menu bar app (embedded Agent) | `CGEvent` | ✅ Verified |
| Linux X11 | Tray + panel + CLI | `XTest` (mouse / keyboard) | ✅ Verified on hardware |
| Linux Wayland | Tray + panel + CLI | `uinput` virtual mouse / keyboard | ✅ Verified on hardware |
| Windows | — | `SendInput` | ⬜ Planned |

## Repository layout

```
agent/        Rust desktop Agent: tm-agent (server), tm-sim (mock client), gen_vectors
menubar/      macOS menu bar app (SwiftUI, bundles the Agent binary)
linux/        Linux tray (tm-tray.py) and .desktop files
protocol/     Wire protocol spec and byte-level test vectors (vectors/)
docs/         Architecture, protocol, Linux support, permissions and capability onboarding
scripts/      Build / install / verify scripts
.github/      CI: cargo test and release builds on macOS / Linux / Windows
```

## Installation

### One-line installer (macOS / Linux)

```bash
curl -fsSL https://raw.githubusercontent.com/DuRunzhe/touchmouse-agent/main/scripts/install.sh | sh
```

Optional `VERSION=0.0.1` pins a version and `PREFIX=/usr/local/bin` changes the install directory.
On macOS (both Apple Silicon and Intel) this installs the notarized `TouchMouse.app` alongside the CLI binaries; on Linux it installs `tm-agent`, `tm-sim`, the tray script and desktop entries.

### Homebrew (macOS / Linux)

This repository is also the Homebrew tap; the formula and cask live in `Formula/` and `Casks/`:

```bash
brew tap DuRunzhe/touchmouse-agent https://github.com/DuRunzhe/touchmouse-agent
brew trust DuRunzhe/touchmouse-agent

brew install DuRunzhe/touchmouse-agent/touchmouse-agent   # CLI Agent
brew install --cask DuRunzhe/touchmouse-agent/touchmouse  # macOS menu bar app
```

> Since Homebrew 7, third-party taps need `brew trust` first. The Linux formula installs only the binaries and tray script; the macOS cask supports both arm64 and x86_64 (both are Developer ID signed and notarized).

### GitHub Release

Every `v*` tag is built and published by `.github/workflows/release.yml`:

- `touchmouse-agent-aarch64-apple-darwin.tar.gz` / `touchmouse-agent-x86_64-apple-darwin.tar.gz`
- `touchmouse-agent-aarch64-unknown-linux-gnu.tar.gz` / `touchmouse-agent-x86_64-unknown-linux-gnu.tar.gz`
- `touchmouse-agent-aarch64-apple-darwin.app.tar.gz` / `touchmouse-agent-x86_64-apple-darwin.app.tar.gz` (Developer ID signed and notarized `TouchMouse.app`, one per architecture)
- A `.sha256` sidecar next to every asset

Windows currently only takes part in CI build and tests; no Release artifacts are published yet (the injection backend is not implemented).
See [docs/release.md](docs/release.md) for the GitHub secrets and variables required for Apple signing / notarization.

## Quick start

### Command-line Agent (macOS / Linux)

```bash
cd agent
cargo build --release

./target/release/tm-agent --dry-run   # just print incoming events, no real injection
./target/release/tm-agent             # real injection (macOS needs Accessibility permission)
```

Common options:

```
--local           listen on 127.0.0.1 only (default: LAN)
--port <PORT>     control port, default 47653 (discovery port 47654)
--token <T>       pairing code; if omitted, read/generate ~/.touchmouse/token
--name <NAME>     device display name, defaults to the host name
--dry-run         print events without controlling the mouse
--help            show all options
```

After startup it prints the **pairing QR code** and a 6-digit pairing code, and listens on the LAN.
On macOS, if Accessibility is not granted yet, it only prints the onboarding guide and no QR code; run it again after granting access.

### macOS menu bar app (recommended)

```bash
./scripts/build-menubar.sh --open
```

A mouse icon appears in the menu bar. Clicking it shows one of three onboarding states: without Accessibility only a guide card is shown; with Accessibility but without Automation it shows the QR code / pairing code and capability table, with enhanced gestures greyed out and an "Enable enhanced gestures" button; once everything is granted all capabilities light up. The icon becomes solid while a client is connected. The app bundles the Agent binary and stops it on quit.

The **Settings** menu lets you choose among 15 UI languages (Follow System, 简体中文, 繁體中文, English, 日本語, 한국어, Bahasa Indonesia, Bahasa Melayu, Tiếng Việt, Español, Français, Italiano, Deutsch, Русский, Türkçe) and enable **Launch at login**. **About** shows the version and project links, and lets you check for updates and install a newer notarized app for the current architecture in one click (it verifies the sha256, replaces the bundle and relaunches). The build script compiles for the host architecture by default; use `MENUBAR_ARCH=x86_64 ./scripts/build-menubar.sh` to cross-compile the Intel version. See [docs/onboarding.md](docs/onboarding.md).

### Linux

```bash
./scripts/install-linux.sh   # build the Agent, install to ~/.local/bin, register desktop entries
./scripts/verify-linux.sh    # one-shot verify: build -> tests -> start Agent -> send test input
```

X11 and Wayland injection, `/dev/uinput` permissions and udev rules are covered in [docs/linux.md](docs/linux.md).

### Mock client (no phone required)

```bash
cd agent
cargo run --bin tm-sim -- --host 127.0.0.1 --port 47653 --token 123456
```

The pointer draws a circle, then left-clicks once.

### Tests

```bash
cd agent
cargo test
```

Protocol vectors live in `protocol/vectors/` and are checked by `agent/tests/vectors.rs`; see [protocol/README.md](protocol/README.md) for the format.

## Protocol

- Wire protocol v0.1: [docs/protocol.md](docs/protocol.md)
- Control plane: TCP `47653` (handshake, buttons, scroll, keyboard, text, gestures, zoom, heartbeat)
- Data plane: UDP `47653` (17-byte relative pointer datagrams)
- LAN discovery: UDP `47654` (`TM?1` → `TM!1 | port | proto | flags | name`)

## Permissions

| Platform | Permission | Notes |
|---|---|---|
| macOS | Accessibility | System Settings → Privacy & Security → Accessibility; tick TouchMouse / the terminal running the Agent |
| macOS | Automation | Optional: allow controlling System Events (App Exposé / Switch Desktop / Show Desktop) |
| Linux X11 | `DISPLAY` | A valid X11 display is required |
| Linux Wayland | `/dev/uinput` | Needs write access (udev rules in docs/linux.md) |

## Security

- The Agent listens on the LAN and requires a pairing code (token); do not disable token checks on untrusted networks.
- Please do not disclose security issues in public issues; see [SECURITY.md](SECURITY.md).

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md).

## License and trademark

Code is released under [MIT](LICENSE). The "TouchMouse" name, logo, app icon and related brand marks are not licensed under MIT; redistributions must rename and replace the icon. See [TRADEMARK.md](TRADEMARK.md).

---

**English** | [中文](README.md)
