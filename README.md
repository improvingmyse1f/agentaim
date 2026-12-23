<p align="center">
  <img src="Design/agentaim-banner.svg" width="100%" alt="AgentAim · macOS 与 Windows 桌面瞄准训练">
</p>

<h3 align="center">AI 写代码，你练枪。</h3>

<p align="center">
  等 Codex、Claude Code 或 WorkBuddy 跑测试时，直接在桌面上练几枪。按 <kbd>Esc</kbd> 回到编辑器。
</p>

<p align="center">
  <strong><a href="https://github.com/improvingmyse1f/agentaim/releases/download/v0.1.0-preview.2/AgentAim-Windows-x64-0.1.0-preview.2.zip">↓ Windows x64</a></strong>　·　
  <strong><a href="https://github.com/improvingmyse1f/agentaim/releases/download/v0.1.0-preview.2/AgentAim-macOS-0.1.0-preview.2.zip">↓ macOS Apple Silicon</a></strong>　·　
  <a href="#安装">安装说明</a>　·　<a href="README.en.md">English</a>
</p>

https://github.com/user-attachments/assets/7b3f554b-2f36-4b62-973d-02acc9d5296e

<p align="center">
  <sub><strong>再来一枪</strong>　 /　 V2　 ·　 28.7 秒　 ·　 <a href="https://github.com/improvingmyse1f/agentaim/releases/download/v0.1.0-preview.2/AgentAim-V2-1080p.mp4">下载 1080p 原片</a>　 ·　 <a href="docs/trailer.md">实录来源与署名</a></sub>
</p>

## 开局与复盘

打开 AgentAim，启动圆环会在屏幕底部停留 10 秒。移入并悬停 **2 秒**，三枚红靶就出现在桌面上。也可以直接从菜单开局。

| 想练什么 | 怎么练 | macOS 应用菜单 | Windows 托盘右键 |
| --- | --- | --- | --- |
| **三靶切换** | 在三个靶之间连续切换，挑战最高连击 | 开始训练　`⌘1` | Start training |
| **定心微调** | 准星固定在中央，打中才换靶。看首枪命中率和平均用时 | 定心微调　`⌘3` | Micro flicks |
| **回看落点** | 翻看最近 20 局，每局显示最后 64 枪。选中一局可再练同一模式 | 训练记录　`⌘2` | Training history |

**训练期间应用会接管鼠标。** 按 <kbd>Esc</kbd>、<kbd>Q</kbd> 或右键立即退出。不限时，90 秒没移动鼠标也没开枪会自动结束。退出应用后清空训练记录。

### 调成你熟悉的手感

- 在设置中选择 **VALORANT** 或 **CS2**，填游戏内灵敏度。切换游戏时自动换算，DPI 只用于显示 `cm/360`。
- 导入头像当靶子，透明部分不计命中。也可以用默认圆靶，局内按 <kbd>C</kbd> 切准星、<kbd>T</kbd> 切圆靶颜色、<kbd>B</kbd> 切背景。

<p align="center">
  <img src="Design/agentaim-gameplay-assets-preview.png" width="640" alt="深浅背景上的悬停圆环、红靶、青靶、微调准星、薄荷色命中环和琥珀色脱靶叉">
</p>

### 让 Agent 提醒你开局

按[接入指南](docs/guide.md#接入-codex--claude-code-hooks)合并对应的 hooks，再打开「Agent 工作时显示圆环」（Windows 为 **Start when an agent works**）。Agent 开始工作时只亮圆环，悬停确认后才接管鼠标。收到需要你处理的事件时，训练自动结束。

自动联动和登录启动默认关闭。macOS 无需辅助功能、输入监控或屏幕录制权限。AgentAim 在本机运行，无遥测，不读取游戏画面。hooks 只转发生命周期信息，提示词、代码和对话内容不会传给 AgentAim。

## 安装

[当前预览版 v0.1.0-preview.2](https://github.com/improvingmyse1f/agentaim/releases/tag/v0.1.0-preview.2) 未做商业代码签名或 Apple 公证。安装前请核对发布页的 SHA-256。Windows 已通过自动测试，仍待真机体验验证。

- **Windows 10 22H2 / 11 x64**　解压后运行 `AgentAim.exe`，在通知区域右键点击图标。也可使用 [PowerShell 安装脚本](WINDOWS.md#安装)。
- **macOS 13+ · Apple Silicon**　解压后将 `AgentAim.app` 拖到「应用程序」。首次打开若被拦截，核对来源后到「系统设置 → 隐私与安全性」选择「仍要打开」。[详细步骤](docs/guide.md#安装)

<details>
<summary>一键安装与紧急退出</summary>

仅在用户明确接受未签名预览版后，按 [macOS 安装指南](AGENTS.md) 或 [Windows 安装指南](AGENTS-WINDOWS.md) 操作。安装应用不会自动安装 hooks。

**macOS 终端**

```bash
curl -fsSL https://raw.githubusercontent.com/improvingmyse1f/agentaim/main/scripts/install.sh | zsh
```

**Windows PowerShell**

```powershell
irm https://raw.githubusercontent.com/improvingmyse1f/agentaim/main/scripts/install-windows.ps1 | iex
```

鼠标未恢复时，macOS 在终端运行 `killall AgentAim`。Windows 在任务管理器结束 `AgentAim.exe`，或在 PowerShell 运行 `Stop-Process -Name AgentAim -Force`。

</details>

## 开发与反馈

macOS 使用 Swift、AppKit 和 Core Animation，Windows 使用 Rust、Win32 和 Raw Input。两端回放同一份[玩法向量](fixtures/gameplay-v1.json)和[投影向量](fixtures/projection-v1.json)，核对靶位、命中、计分和鼠标转角。

[构建与调参](docs/guide.md#运行) · [性能实测](docs/performance.md) · [更新日志](CHANGELOG.md) · [路线图](ROADMAP.md) · [贡献指南](CONTRIBUTING.md) · [反馈问题](https://github.com/improvingmyse1f/agentaim/issues/new/choose) · [安全报告](SECURITY.md)

项目由作者非商业维护，目前无收入。代码采用 [MIT 许可](LICENSE)，影片中的第三方实录见[素材说明](docs/trailer.md)。
