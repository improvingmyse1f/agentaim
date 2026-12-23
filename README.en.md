<p align="center">
  <img src="Design/agentaim-banner.svg" width="100%" alt="AgentAim · Desktop aim training for macOS and Windows">
</p>

<h3 align="center">Your AI codes. You aim.</h3>

<p align="center">
  Practice a few shots right on your desktop while Codex, Claude Code, or WorkBuddy runs tests. Press <kbd>Esc</kbd> to get back to your editor.
</p>

<p align="center">
  <strong><a href="https://github.com/improvingmyse1f/agentaim/releases/download/v0.1.0-preview.2/AgentAim-Windows-x64-0.1.0-preview.2.zip">↓ Windows x64</a></strong> ·
  <strong><a href="https://github.com/improvingmyse1f/agentaim/releases/download/v0.1.0-preview.2/AgentAim-macOS-0.1.0-preview.2.zip">↓ macOS Apple Silicon</a></strong> ·
  <a href="#installation">Installation</a> · <a href="README.md">简体中文</a>
</p>

https://github.com/user-attachments/assets/7b3f554b-2f36-4b62-973d-02acc9d5296e

<p align="center">
  <sub><strong>One More Shot</strong> / V2 · 28.7 seconds · <a href="https://github.com/improvingmyse1f/agentaim/releases/download/v0.1.0-preview.2/AgentAim-V2-1080p.mp4">Download in 1080p</a> · <a href="docs/trailer.md">Footage and credits</a></sub>
</p>

## Practice and review

When AgentAim opens, a small ring appears at the bottom of your screen for 10 seconds. Move your cursor into the ring and hover for **2 seconds** to begin training with three red targets. You can also start from the menu.

| Mode | How it works | macOS app menu | Windows tray menu |
| --- | --- | --- | --- |
| **Three targets** | Switch between three targets and challenge your best streak | 开始训练 `⌘1` | Start training |
| **Micro flicks** | Keep your sight centered and hit each target before moving on. Track first-shot accuracy and mean time per hit | 定心微调 `⌘3` | Micro flicks |
| **Review your shots** | Browse your last 20 rounds, see up to 64 shots per round, and replay a selected mode | 训练记录 `⌘2` | Training history… |

**AgentAim captures the mouse during training.** Press <kbd>Esc</kbd>, <kbd>Q</kbd>, or right-click to exit immediately. There is no round time limit. Training ends automatically after 90 seconds without mouse movement or shots. Training history stays in memory until you quit.

### Match your usual aim settings

- Select **VALORANT** or **CS2** in Settings and enter your in-game sensitivity. Switching games converts the value automatically. DPI is optional and only used to display `cm/360`.
- Import a local image as your target with transparent areas excluded from hit detection. You can also use the default circular target. Press <kbd>C</kbd> to change the crosshair, <kbd>T</kbd> to change the circular target color, or <kbd>B</kbd> to change the background during a round.

<p align="center">
  <img src="Design/agentaim-gameplay-assets-preview.png" width="640" alt="Hover ring, red and cyan targets, micro flick, mint hit ring, and amber miss marker on light and dark backgrounds">
</p>

### Let your coding agent invite you to practice

Follow the [hook integration guide](docs/guide.md#接入-codex--claude-code-hooks) to merge the relevant hooks, then enable **Start when an agent works** in the AgentAim tray settings on Windows or 「Agent 工作时显示圆环」 in the app on macOS. AgentAim shows the confirmation ring when your agent begins working. Hovering confirms training, which ends automatically when the agent needs your attention.

Automatic training and launch at login are off by default. AgentAim runs locally without telemetry, game-window inspection, or game control. Hooks forward lifecycle metadata and exclude prompts, code, and conversation content. macOS requires no Accessibility, Input Monitoring, or Screen Recording permissions.

## Installation

[Public preview v0.1.0-preview.2](https://github.com/improvingmyse1f/agentaim/releases/tag/v0.1.0-preview.2) has no commercial code signature or Apple notarization. Verify the release SHA-256 before installing. Windows automated tests have passed, and hands-on testing on Windows remains pending.

- **Windows 10 22H2 / 11 x64.** Extract the archive and run `AgentAim.exe`. Right-click its icon in the notification area. You may also use the [PowerShell installer](WINDOWS.md#安装).
- **macOS 13+ · Apple Silicon.** Extract the archive and move `AgentAim.app` to Applications. If Gatekeeper blocks the first launch, verify the source, open **System Settings → Privacy & Security**, and choose **Open Anyway**. The current macOS interface is primarily Simplified Chinese. [Detailed instructions](docs/guide.md#安装)

<details>
<summary>One-command installation and emergency exit</summary>

Run the installer only after the user explicitly agrees to install an unsigned preview (also unnotarized on macOS).

**macOS Terminal**

```bash
curl -fsSL https://raw.githubusercontent.com/improvingmyse1f/agentaim/main/scripts/install.sh | zsh
```

**Windows PowerShell**

```powershell
irm https://raw.githubusercontent.com/improvingmyse1f/agentaim/main/scripts/install-windows.ps1 | iex
```

Both installers verify the downloaded release and install without administrator privileges. The macOS app is installed in `~/Applications/AgentAim.app` and Windows in `%LOCALAPPDATA%\AgentAim`. Installing the app does not install hooks. See the [macOS agent guide](AGENTS.md) and [Windows agent guide](AGENTS-WINDOWS.md) for details.

If mouse input is ever stuck, run `killall AgentAim` in macOS Terminal. On Windows, end `AgentAim.exe` in Task Manager or run `Stop-Process -Name AgentAim -Force` in PowerShell.

</details>

## Development and feedback

The macOS app uses Swift, AppKit, and Core Animation. The Windows app uses Rust, Win32, and Raw Input. Both replay shared [gameplay vectors](fixtures/gameplay-v1.json) and [projection vectors](fixtures/projection-v1.json) to verify target positions, hits, scoring, and mouse angles.

[Build and configuration](docs/guide.md#运行) · [Performance measurements](docs/performance.md) · [Changelog](CHANGELOG.md) · [Roadmap](ROADMAP.md) · [Contributing](CONTRIBUTING.md) · [Report an issue](https://github.com/improvingmyse1f/agentaim/issues/new/choose) · [Security](SECURITY.md)

AgentAim is a noncommercial project with no current revenue. Code is released under the [MIT License](LICENSE). See [trailer credits](docs/trailer.md) for third-party footage.
