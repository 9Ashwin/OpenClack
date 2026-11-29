<div align="right">
  <strong>简体中文</strong> · <a href="./README_EN.md">English</a>
</div>

<div align="center">
  <img src="./assets/app-icon.png" alt="OpenClack" width="96" height="96" />
  <h1>OpenClack</h1>
  <p><strong>轻量原生 macOS & Windows 键鼠同步桌面伙伴</strong><br/>
  纯 Rust 原生打造（macOS AppKit · Windows Win32 + Direct2D）· 实时键鼠同步 · 写实猫咪与 Codex Pets 全生态</p>
  <p>
    <img src="https://img.shields.io/badge/macOS-13%2B_Universal_(Apple_Silicon_%26_Intel)-18181B?style=flat-square&logo=apple&logoColor=white" alt="macOS 13+ Universal" />
    <img src="https://img.shields.io/badge/Windows-10%2F11_x64-0078D4?style=flat-square&logo=windows&logoColor=white" alt="Windows 10/11" />
    <img src="https://img.shields.io/badge/Rust-100%25_Native-DEA584?style=flat-square&logo=rust&logoColor=18181B" alt="Rust Native" />
    <img src="https://img.shields.io/badge/License-MIT-2563EB?style=flat-square" alt="MIT License" />
  </p>
  <p>
    <a href="https://github.com/9Ashwin/OpenClack/releases">下载 Release（macOS .dmg / Windows .exe）</a> · <a href="https://github.com/9Ashwin/homebrew-tap">Homebrew Tap</a> · <a href="https://codex-pets.net/">Codex Pets 素材库 ↗</a>
  </p>
</div>

<p align="center">
  <img src="./docs/images/demo-preview.gif" alt="OpenClack 灰白长毛猫实时键鼠同步演示" width="680" />
  <br/>
  <sub>▲ 灰白长毛猫 · 实时敲击与气泡 · 16 方向转头看鼠标 · 左右键反馈 · 拖动拎起动作</sub>
</p>

> **为什么做 OpenClack？** — 用零 Electron、零 WebView 的全原生 Rust 架构（macOS Universal AppKit · Windows Win32 + Direct2D），把可爱与克制做到一起：默认**人的视角**（正放键盘 + 右手鼠标，亦可在设置中一键翻转至伙伴视角），打字与点击动画自然播完再平滑切换、不因敲得快而抖动错乱，移动鼠标时用 16 方向视线跟随，切换伙伴时轻快退场并探头挥爪打招呼；当你停下手阅读思考时，它安安静静不乱晃，几乎零 CPU 占用。

---

## 核心体验一览

### 1. 内置 8 款写实猫咪（离线开箱即用）& Codex Pets 无限生态
- 直接内置 8 款精选写实猫咪（素材源自 [codex-pets.net](https://codex-pets.net/) 社区作者）：**灰白长毛猫、黑猫小黑、金渐层、中华狸花猫、海双布偶猫、大橘猫、三花猫、银渐层**，**无需代理、无需联网下载，双击即可离线秒切**。
- 同时支持导入更多 **Codex Pets V1 / V2 多帧图集**（含 V2 16 方向平滑视线追踪）、静态透明图与本地 ZIP/文件夹导入；只需粘贴宠物链接、ID 或本地文件即可一键切换。

| 写实灰白长毛猫 · 实时敲击与气泡 | 轻快换班接力 · 探头挥爪打招呼（随时敲键可打断） |
| :---: | :---: |
| <img src="./docs/images/01-kesha-typing.png" alt="灰白长毛猫打字同步" width="100%" /> | <img src="./docs/images/04-handover-duel.png" alt="黑猫小黑探头挥爪接班" width="100%" /> |

### 2. 鼠标左右键精准高亮 & 键盘自适配配色
- 精准区分**鼠标左键、右键、中键**（同时兼容 Mac 触摸板双指右键与 `Control + 单击`），点击时对应按键干净亮起并弹出浮动提示。
- 内置 **3 款键盘款式**（经典 60% 机械键盘、Apple 妙控轻薄键盘、客制化 RGB 机械键盘）与 **7 套配色方案**，默认**自动提取当前伙伴主色调**动态配色，换班时平滑过渡；亦支持一键切换 **纯桌宠模式（隐藏键鼠）**，适合自带书桌的社区角色或在角落安静养宠。

| 鼠标左键点击（左侧按键亮起） | 鼠标右键点击（右侧按键亮起） |
| :---: | :---: |
| <img src="./docs/images/02a-xiaohei-left-click.png" alt="鼠标左键点击高亮" width="100%" /> | <img src="./docs/images/02b-xiaohei-right-click.png" alt="鼠标右键点击高亮" width="100%" /> |

| 金渐层 · 暖金自适配键盘 | 海双布偶 · 客制化 RGB 机械键盘 |
| :---: | :---: |
| <img src="./docs/images/03-golden-typing.png" alt="金渐层自适配键盘" width="100%" /> | <img src="./docs/images/05-ragdoll-rgb.png" alt="布偶猫 RGB 机械键盘" width="100%" /> |

### 3. 双端原生设置界面 & 桌宠右键快捷菜单
- **macOS**：采用 `NSVisualEffectView` 原生苹果毛玻璃侧边栏与卡片式 4 页布局；**Windows**：采用原生 Direct2D + DirectWrite Fluent 卡片界面与 Windows 11 圆角标题栏，内置伙伴实时预览、丝滑胶囊开关与滑块。
- 支持**在桌宠上直接右键**或点击菜单栏 / 右下角系统托盘图标快速切换伙伴、暂停同步、开启隐私模式、完全穿透或重置位置。

| macOS 原生毛玻璃设置（伙伴与外观） | Windows 原生 Direct2D Fluent 设置（伙伴与外观） |
| :---: | :---: |
| <img src="./docs/images/settings-companion.png" alt="macOS 伙伴与外观设置" width="100%" /> | <img src="./docs/images/win-settings-companion.png" alt="Windows Direct2D Fluent 伙伴与外观设置" width="100%" /> |

| macOS 键鼠与音效设置 | Windows 键鼠与音效设置 |
| :---: | :---: |
| <img src="./docs/images/settings-input.png" alt="macOS 键鼠与音效设置" width="100%" /> | <img src="./docs/images/win-settings-input.png" alt="Windows Direct2D Fluent 键鼠与音效设置" width="100%" /> |

### 4. 呆萌猫咪换班音效 & 本地零延迟机械音效
- **键盘与鼠标音效**：纯 Rust 合成多款机械轴体（MX Clear 段落轴、红轴、青轴、静电容）与鼠标微动（清脆、静音、机械），并支持放入自定义 `.wav` 音效包。
- **趣味猫咪换班音效**：猫咪伙伴默认播放「呆萌喵叫」（导入非猫角色时自动平滑回退为轻快风铃），同时内置风铃、系统清音与街机和弦并支持即时试听，也支持按角色 ID 放置专属 `sounds/voices/<pet-id>.wav`。

---

## 工程架构与隐私边界

| 维度 | 实现细节 |
| --- | --- |
| **双端全原生** | 共享纯 Rust 核心（状态机 / 键位 / 音频合成 / 图集解析）；macOS 用 `objc2` AppKit，Windows 用 `windows-rs` Win32 + Direct2D + DirectWrite + WinMM，**零 Electron / 零 WebView** |
| **极致省电** | 静态键盘底座缓存 + 无键鼠操作时安静静止与低帧率待机，不干扰阅读且极低 CPU |
| **严格隐私** | macOS 只读 `CGEventTap`（`ListenOnly`）/ Windows 只读 `Raw Input`（`RIDEV_INPUTSINK`），键鼠状态仅在内存中驱动动画，不记录、不落盘、不上传任何输入；macOS 系统密码框自动隐藏按键反馈 |
| **全屏礼让** | 双端均支持按应用列表在全屏观影/演示时自动隐藏；完全穿透模式重启后自动复位，防止无法拖回 |
| **自动更新** | 双端原生支持启动静默检查 GitHub Releases、手动检查及一键下载校验、原子替换并自动重启（macOS `.dmg` 挂载替换 + 回滚，Windows `.exe` 自动替换） |

---

## 快速安装与构建

### 方式一：一行命令安装（推荐）

**macOS（Homebrew，原生支持 Apple Silicon & Intel，自动清理隔离属性）**
```bash
brew install --cask 9Ashwin/tap/openclack
```

**Windows 10 / 11（PowerShell，自动下载最新版 + SHA-256 校验 + 清除拦截标记 + 创建开始菜单快捷方式）**
```powershell
irm https://raw.githubusercontent.com/9Ashwin/OpenClack/main/install.ps1 | iex
```

> 再次运行同一条命令即可直接覆盖升级；安装完成后应用内置自动检查更新与一键重启。

### 方式二：手动下载 Release
前往 [GitHub Releases](https://github.com/9Ashwin/OpenClack/releases) 下载对应平台安装包：
- **macOS (Universal · Apple Silicon & Intel, macOS 13+)**：下载 `OpenClack-macOS-Universal.dmg`，拖入 `Applications` 后打开；首次使用按引导在 **系统设置 → 隐私与安全性 → 输入监控** 授权即可。
- **Windows (Windows 10/11 x64)**：下载单文件绿色版 `OpenClack-Windows-x64.exe`（或 `.zip`），双击即用、无需安装与管理员权限（首次运行若弹出 Windows SmartScreen 提示，点「更多信息 → 仍要运行」即可），右键桌宠或右下角托盘图标即可打开设置。

### 方式三：本地从源码构建
```bash
# 运行格式、静态检查与单元测试
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test

# macOS：打包签名后的 release/OpenClack.app 与 DMG 并安装
sh tools/bundle.sh && sh tools/dmg.sh && sh tools/install.sh

# Windows (MSVC)：编译单文件原生 release exe（内嵌图标与 PerMonitorV2 DPI 清单）
cargo build --release
```

### 命令行快捷导入
```bash
# macOS
/Applications/OpenClack.app/Contents/MacOS/OpenClack --import-cat 'https://codex-pets.net/#/pets/lihua-cat'

# Windows (PowerShell)
.\OpenClack-Windows-x64.exe --import-cat 'https://codex-pets.net/#/pets/lihua-cat'
```

### 自定义音效扩展目录
- **macOS**：`~/Library/Application Support/OpenClack/`
- **Windows**：`%APPDATA%\OpenClack\`
- `cats/` — 已缓存或导入的伙伴图集与配色元数据
- `sounds/keyboard/*.wav` — 自定义键盘轴体音效
- `sounds/mouse/*.wav` — 自定义鼠标点击音效
- `sounds/voices/<pet-id>.wav` — 指定角色的换班专属配音（或 `sounds/duel.wav` 全局覆盖）

### 用 AI + 自家照片生成专属桌面伙伴
想把自己养的猫、宠物或二次元角色做成桌宠？无需编写代码：
1. **单图快速版**：把宠物照片发给任意支持生图的 AI，生成一张**正面坐姿、纯透明背景 PNG**，直接在设置页点击 **本地导入…** 即可（OpenClack 会自动提取主色调适配键盘）。
2. **完整 16 方向动画版（Codex Pets V2）**：在 [codex-pets.net](https://codex-pets.net/) 上传照片一键生成，或展开下方提示词配合 AI 工具生成 `pet.json` + `spritesheet.webp` 后用 `--import-cat` 导入：

<details>
<summary>点击展开：用宠物照片生成 OpenClack 专属图集的精简提示词</summary>

```text
请根据我上传的宠物/角色照片，生成一套用于桌面伙伴 OpenClack（支持 macOS & Windows）的透明底素材（不画电脑、键盘或桌面背景）：
1. 若仅生成单图：输出 512x512 透明底 PNG，角色正面坐姿、视线略朝前，边缘干净无白边。
2. 若生成完整动画图集（Codex Pets V2）：输出 1536x2288 透明底 WebP/PNG（8 列 x 11 行，每格 192x208）：
   - Row 0：待机坐姿与眨眼；Row 1/2：向右/向左行走；Row 3：挥爪轻拍（左键）；Row 4：悬空拎起/跳跃（拖动）；
   - Row 5：蜷缩睡觉；Row 6：坐姿交替拍打（打字）；Row 7：歪头/舔爪互动（右键）；Row 8：警觉互动（中键）；
   - Row 9-10：16 方向顺时针视线追踪。
保存后直接在设置页点击「本地导入…」，或命令行导入：
- macOS：/Applications/OpenClack.app/Contents/MacOS/OpenClack --import-cat "/路径/图片或图集目录"
- Windows：.\OpenClack-Windows-x64.exe --import-cat "C:\路径\图片或图集目录"
```

</details>

---

## 灵感来源、第三方素材声明与致谢

- **创意灵感**：桌面键鼠陪伴交互的创意灵感来源于 **[Chingyim/Clack-Clack](https://github.com/Chingyim/Clack-Clack)**，感谢原作者带来的有趣创意；OpenClack 是基于纯 Rust（原生 macOS AppKit & Windows Win32/Direct2D）从零独立编写的 MIT 开源实现。
- **软件源码许可**：OpenClack 本体源代码基于 [MIT License](./LICENSE) 开源。
- **第三方伙伴图集（codex-pets.net）**：
  - 8 款内置写实猫咪与在线导入功能均源自第三方社区站点 **[codex-pets.net](https://codex-pets.net/)**，其版权与许可协议归**各素材原作者及 codex-pets.net** 所有。
  - 若您是素材作者并希望移除内置图集或预设入口，欢迎通过 GitHub Issue 联系，我们将第一时间处理。
