# AgentAim 性能与体验验证 · 2026-12-20

AgentAim 为等待 AI 编程助手时的短训练服务。重点是随时开局、即时反馈、及时交还桌面，以及大部分时间安静待机。

## 第二轮训练设计

- 定心微调练习小角度静态点射，先转向，再微调开枪。打偏保留原靶，逐靶记录首枪和补枪。训练设计参考 [Voltaic 静态点射](https://voltaic.gg/resources/static-clicking?level=balanced)和 [Aimlabs 小目标精度训练](https://aimlabs.com/articles/aimlabs-academy/fine-tune-your-precision-in-valorant-to-hit-more-headshots/)。平均命中用时包含补枪和两次命中间的停顿，不能据此推断反应时间或实战表现。
- 开放准星、靶色和背景的局内切换。参考 [KovaaK’s 准星和视场角设置](https://kovaaks.com/kovaaks/faq)。取消新靶出生缩放，固定判定大小。准星中心留空，命中和脱靶同时用颜色和形状区分。深浅背景均使用原生绘制代码[导出预览](../Design/agentaim-gameplay-assets-preview.png)。
- 两端回放同一份玩法数据，原有用例不变，增加 8 组微调向量。首枪命中率按已开枪的目标计数，平均命中用时按已击中的目标计数。

## 性能基线

同一台 Apple Silicon Mac，Swift 6.4.2，旧版为 `785ef9b`。以下数据只代表本机。

| 测量范围 | 原版 | 本次构建 | 条件 |
|---|---:|---:|---|
| 首局前待机内存中位数 | 13.8 MiB | 11.4 MiB | Release，3 次独立启动，较原版降低约 17.4% |
| 第一轮三靶角度更新与透视投影中位数 | 58.40 ns | 14.02 ns | 7 轮，每轮 100 万次，约 4.16 倍吞吐 |

内存取 `phys_footprint`。两版均把圆环超时设为 1 秒，预热 2 秒后每秒采样，取第 3 个样本。三次原版读数为 13.8、13.8、13.8 MiB，第一轮为 11.1、11.2、11.1 MiB，第二轮为 11.5、11.4、11.3 MiB。首局后会复用训练窗口，此组数据不涵盖训练中、训练后以及打开记录窗口的内存。

投影测试以 1470 × 956、VALORANT 0.327、18 点边距作往返移动。独立模块以 `swiftc -O` 编译，先预热一轮。两版坐标校验和均为 1354732679.642051。该结果不包括输入设备、系统事件队列、窗口合成和显示器延迟。不能据此推断整机帧率或整体体验提升倍数。

## 架构取舍

- **macOS** 继续使用 Swift、AppKit 和 Core Animation。首局才创建覆盖层。已持有输入时跳过重复的窗口置前操作。靶子和准星独立更新。缓存按显示比例生成的纹理。三靶循环使用三个反馈图层，定心微调只用一个。系统选择减少动态效果时将命中与脱靶淡出缩短至 80 毫秒。退出后可主动回看记录，无需关闭结算弹窗。设计参考 [WWDC26 的 AppKit 现代化建议](https://developer.apple.com/videos/play/wwdc2026/289/)和 [Apple 的反馈指引](https://developer.apple.com/design/human-interface-guidelines/feedback/)。
- **Windows** 继续使用 Rust、Win32、Raw Input 和 GDI。只在训练时注册鼠标，固定大小的鼠标包使用栈缓冲。未显示圆环且未训练时取消定时器，训练时由 1 Hz 心跳更新时钟和检查空闲。删除原先丢弃 8 毫秒内尾部移动的节流逻辑。三靶准星移动最多请求两个 20 × 20 像素区域，微调移动只请求小靶的新旧区域。头像靶首次绘制时生成 256 × 256 的位图，复盘与训练共用同一份缓存。射击标记由短时定时器清除。系统可合并多次请求。这个面积上限只描述应用向 GDI 提交的区域。参考 [Microsoft Raw Input 注册标志](https://learn.microsoft.com/en-us/windows/win32/api/winuser/ns-winuser-rawinputdevice)和[更新区域合并机制](https://learn.microsoft.com/en-us/windows/win32/gdi/invalidating-and-validating-the-update-region)。
- **跨端一致性** 两端按局或布局缓存投影参数，单次约束同时输出角度和坐标。新增 `fixtures/projection-v1.json`，两端逐步验证 103°、106.26°、90° 下的正常移动、撞边与反向移动。Rust 的投影参数改为私有，重新配置请使用 `PerspectiveProjection::new`，避免参数和缓存失配。
- **何时再考虑重写** 若新增第三个平台或两份规则的维护发生明显分歧，可对同一组输入试验 Rust 静态库，通过小型 C 接口接入 Swift。比较构建时间、包体、端到端延迟和调试成本，再决定是否迁移。保留原生窗口和指针生命周期。

## 复验

在仓库根目录运行。输入基准需要本地 Git 包含原版提交。

```sh
export CLANG_MODULE_CACHE_PATH="$PWD/.swift-module-cache"
export SWIFT_MODULECACHE_PATH="$PWD/.swift-module-cache"
swift test --disable-sandbox
./scripts/package.sh
codesign --verify --deep --strict dist/AgentAim.app
./scripts/benchmark-input.sh
(cd port && cargo fmt --all --check && cargo test --workspace)
(cd port && cargo clippy --release --target x86_64-pc-windows-gnu --workspace -- -D warnings)
```

本机 Command Line Tools 的 Swift Build 偶发找不到 TestingMacros。仅在遇到此错误且对应插件确实存在时可显式加载。

```sh
swift test --disable-sandbox -Xswiftc -load-plugin-library \
  -Xswiftc "$(xcode-select -p)/usr/lib/swift/host/plugins/testing/libTestingMacros.dylib"
```

在可交互的 Mac 上运行 `python3 scripts/verify-training.py`。测试会短暂接管鼠标，按 Esc 可随时退出。探针走菜单开局、30 枪模拟射击、应用内 Esc 事件、窗口隐藏与点击释放、记录显示、灵敏度双向切换，再验证定心微调的脱靶保留、补枪、首枪统计和外观切换。单独的悬停轨迹回放使用穿透窗口，避免真实鼠标活动干扰计时。回放的空闲阈值临时设为 2 秒，正常使用为 90 秒。面板导出到 `dist/preview`，图中记录来自模拟输入。

## 验证边界与下一步

- 12 月 23 日在 Mac 复测通过 79 项 Swift 测试、32 项 Rust 测试、macOS 本地签名校验及 Windows x64 目标检查。Mac 真实圆环在第 1、8 秒可见且点击穿透，第 12 秒收起。系统光标移动探针未能把光标移入圆环，悬停开局使用应用内坐标回放验证。
- 首先在 Windows 10/11 实机检查透明层点击、快速移动后停顿的最后一帧、Esc 和右键释放、设置窗口点击及混合缩放多屏。Windows 当前源码版还需验证最近 20 局记录、最近 64 枪落点图、按所选模式再练，以及外观预览保存、本地头像靶导入、透明区域命中、恢复圆靶与重启后的设置持久化。
- 再在 60/120/240 Hz 屏幕和不同回报率鼠标上对比按键到首帧、移动到显示、Esc 到可点击的中位数与第 95 百分位。用实机录制和系统跟踪区分排队与合成耗时，定位瓶颈后再评估 DirectComposition 或 Metal。
