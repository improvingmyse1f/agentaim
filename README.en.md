<p align="center">
  <img src="Design/agentaim-app-icon-v2.png" width="128" alt="AgentAim icon">
</p>

<h1 align="center">AgentAim</h1>

<p align="center"><strong>Turn AI coding wait time into aim practice.</strong></p>

<p align="center">
  <a href="README.md">简体中文</a> · English
</p>

<p align="center">
  <a href="https://github.com/improvingmyse1f/agentaim/actions/workflows/ci.yml"><img src="https://github.com/improvingmyse1f/agentaim/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-black" alt="MIT License"></a>
</p>

<p align="center">
  <a href="https://github.com/improvingmyse1f/agentaim/releases">Download preview</a> ·
  <a href="https://github.com/improvingmyse1f/agentaim/issues/new/choose">Report an issue</a> ·
  <a href="ROADMAP.md">Roadmap</a>
</p>

<p align="center">
  <img src="Design/agentaim-social-preview.png" width="960" alt="AgentAim turns AI coding wait time into aim practice">
</p>

AgentAim is an open-source, native desktop aim trainer for the moments when Codex, Claude Code,
WorkBuddy, or another coding agent is working. It does not inspect game windows, control a game,
or provide aim assistance.

> [!NOTE]
> This is a public preview. The macOS release currently supports Apple Silicon only. The Windows
> release supports Windows 10 22H2 and Windows 11 x64. Release binaries are not commercially
> code-signed, so macOS Gatekeeper or Windows SmartScreen may show a warning.

## See it in 30 seconds

`Agent starts working` → `confirmation ring appears` → `hover for 2 seconds` → `practice over your desktop` → `Esc exits immediately`

<p align="center">
  <img src="Design/agentaim-gameplay-assets-preview.png" width="680" alt="AgentAim production-rendered targets and crosshair">
</p>

<p align="center"><sub>Source build preview on light and dark backgrounds. From left to right, hover ring, two target colors, micro flick, hit and miss.</sub></p>

## Why AgentAim

- Starts from the app menu, or shows a small confirmation ring when an agent begins working.
- Requires a two-second hover before an automatic trigger can take over the screen.
- Exits immediately with `Esc`, `Q`, or right-click; 90 seconds of inactivity is the final fallback.
- Matches VALORANT and Counter-Strike 2 sensitivity; DPI is optional and only used for `cm/360`.
- Requests no Accessibility, Input Monitoring, or Screen Recording permissions on macOS.
- Keeps automatic training and launch-at-login disabled by default.

## Practice in the source build

On macOS, use `⌘1` for three targets or `⌘3` for micro flicks. On Windows, choose **Start training** or **Micro flicks** in the tray. Micro flicks keep the sight centered. A miss leaves the target in place until you hit it. Review first-shot accuracy and mean time per hit, including corrections.

Press `C` to switch between an open cross and a dot, `T` for coral or cyan and `B` for a transparent or dark background. A broken mint ring marks hits and an amber X marks misses.

## Reviewing a round

With AgentAim active on macOS, press `⌘1` to start or `⌘2` to review your last 20 nonempty rounds.
The plot shows up to 64 shots per round relative to the target center. A miss uses the nearest
center. Distant misses are pinned to the outer ring. Totals cover the full round. In the Windows
source build, choose **Training history…** in the tray to review the same history and **Replay**
to repeat the selected mode. Empty rounds are excluded. Results stay in memory and disappear when you quit.

The Windows source build also lets you preview and save the sight, target color and background in
**Settings…**. Choose **Import image…** to use a local avatar target or **Restore default** to use the
circular target again. Transparent images use alpha ≥ 128 for hit detection; opaque images are cropped
to a circle. The processed image is stored in local settings. **Save** applies changes from the next
round. In-round appearance changes last for that round, and `T` is disabled for avatar targets.

## Install on macOS

### For people

1. Download `AgentAim-macOS-<version>.zip` from
   [GitHub Releases](https://github.com/improvingmyse1f/agentaim/releases).
2. Extract it and move `AgentAim.app` to Applications.
3. Try to open it once. If Gatekeeper blocks it, open **System Settings → Privacy & Security**,
   scroll to Security, choose **Open Anyway**, and confirm with your login password.

The current macOS interface is primarily Simplified Chinese. English UI localization is tracked in
the [roadmap](ROADMAP.md).

### For an agent

Run this only after the user explicitly agrees to install an unsigned and unnotarized build:

```bash
curl -fsSL https://raw.githubusercontent.com/improvingmyse1f/agentaim/main/scripts/install.sh | zsh
```

The installer downloads the latest GitHub Release, verifies its SHA-256, installs it to
`~/Applications/AgentAim.app`, removes quarantine from that app, and opens it. It does not use
`sudo` or install agent hooks. During an update it keeps the previous app until the new copy has
been installed and a launch request succeeds, and restores the previous version on failure.

The default channel is `preview`. An agent can also pin an exact version:

```bash
./scripts/install.sh v0.1.0-preview.1
```

After installation, tell the user that `Esc` exits training. If pointer input ever appears stuck,
run `killall AgentAim` in Terminal.

## Install on Windows

Run in PowerShell:

```powershell
irm https://raw.githubusercontent.com/improvingmyse1f/agentaim/main/scripts/install-windows.ps1 | iex
```

The installer places AgentAim in `%LOCALAPPDATA%\AgentAim`, creates a Start Menu shortcut, and
launches it without administrator privileges. See [WINDOWS.md](WINDOWS.md) for details.

## Optional agent integration

AgentAim includes hook templates for Codex, Claude Code, and WorkBuddy. Hooks are never installed
silently. They forward only allowlisted lifecycle metadata over a private local socket and exclude
prompts, transcripts, tool inputs, tool outputs, working directories, and error text.

See the Chinese [README](README.md) and [AGENTS.md](AGENTS.md) for the full integration and safety
contract.

## Build and test

macOS:

```bash
swift test
./scripts/package.sh
```

Portable Rust core and Windows shell:

```bash
cd port
cargo test --workspace
```

Gameplay changes must update and verify the shared fixture in `fixtures/gameplay-v1.json`.

## Project documents

- [Contributing](CONTRIBUTING.md)
- [Security](SECURITY.md)
- [Roadmap](ROADMAP.md)
- [Changelog](CHANGELOG.md)

## License

[MIT](LICENSE)
