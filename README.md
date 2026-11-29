<div align="right">
  <strong>简体中文</strong> · <a href="./README_EN.md">English</a>
</div>

<div align="center">
  <img src="./assets/app-icon.png" alt="OpenClack" width="96" height="96" />
  <h1>OpenClack</h1>
  <p><strong>轻量原生 macOS 键鼠同步桌面伙伴</strong><br/>
  纯 Rust + 原生 AppKit 打造 · 实时键盘/鼠标左右键同步 · 写实猫咪与 Codex Pets 全生态 · 换班对峙动画与多角色声效</p>
  <p>
    <img src="https://img.shields.io/badge/macOS-13%2B_Apple_Silicon-18181B?style=flat-square&logo=apple&logoColor=white" alt="macOS 13+" />
    <img src="https://img.shields.io/badge/Rust-Native_AppKit-DEA584?style=flat-square&logo=rust&logoColor=18181B" alt="Rust Native AppKit" />
    <img src="https://img.shields.io/badge/Binary-~895KB-16A34A?style=flat-square" alt="Binary Size" />
    <img src="https://img.shields.io/badge/License-MIT-2563EB?style=flat-square" alt="MIT License" />
  </p>
  <p>
    <a href="https://github.com/9Ashwin/OpenClack/releases">下载 Release (.dmg)</a> · <a href="https://github.com/9Ashwin/OpenClack/releases/latest/download/OpenClack-demo.mp4">1080p 有声演示视频</a> · <a href="https://codex-pets.net/">Codex Pets 素材库 ↗</a>
  </p>
</div>

<p align="center">
  <img src="./docs/images/demo-preview.gif" alt="OpenClack 键鼠同步、左右键反馈与换班对峙演示" width="760" />
  <br/>
  <sub>▲ <strong>实机引擎渲染演示</strong>：写实猫咪打字与按键气泡 · 16 方向视线跟随与鼠标左右键反馈 · 双角色换班对峙与键盘配色渐变 · 客制化 RGB 键盘（<a href="https://github.com/9Ashwin/OpenClack/releases/latest/download/OpenClack-demo.mp4">观看 1080p 有声完整版 MP4</a>）</sub>
</p>

> **为什么做 OpenClack？** — 用零 Electron、零 WebView 的原生 Rust + AppKit 架构，把可爱与克制做到一起：默认**人的视角**（正放键盘 + 右手鼠标，亦可在设置中一键翻转至伙伴视角），敲键盘时它在桌后陪你同步、移动鼠标时用 16 方向视线跟随、切换伙伴时轻快退场并探头挥爪打招呼；当你停下手阅读思考时，它安安静静不乱晃，几乎零 CPU 占用。

---

## 核心体验一览

### 1. 精选写实猫咪 & Codex Pets 无限生态
- 内置 8 款精选写实猫咪模板（来自 [codex-pets.net](https://codex-pets.net/)）：**灰白长毛猫、黑猫小黑、金渐层、中华狸花猫、海双布偶猫、大橘猫、三花猫、银渐层**，首次点击自动后台下载并缓存到本机。
- 完整支持 **Codex Pets V1 / V2 多帧图集**（含 V2 16 方向平滑视线追踪）、静态透明图与本地 ZIP/文件夹导入；只需粘贴宠物链接、ID 或 `npx` 命令即可一键切换。

| 写实灰白长毛猫 · 实时敲击与气泡 | 轻快换班接力 · 探头挥爪打招呼（随时敲键可打断） |
| :---: | :---: |
| <img src="./docs/images/01-kesha-typing.png" alt="灰白长毛猫打字同步" width="100%" /> | <img src="./docs/images/04-handover-duel.png" alt="黑猫小黑探头挥爪接班" width="100%" /> |

### 2. 鼠标左右键精准高亮 & 键盘自适配配色
- 精准区分**鼠标左键、右键、中键**（同时兼容 Mac 触摸板双指右键与 `Control + 单击`），点击时对应按键干净亮起并弹出浮动提示。
- 内置 **3 款键盘款式**（经典 60% 机械键盘、Apple 妙控轻薄键盘、客制化 RGB 机械键盘）与 **7 套配色方案**，默认**自动提取当前伙伴主色调**动态配色，换班时平滑过渡。

| 鼠标左键点击（左侧按键亮起） | 鼠标右键点击（右侧按键亮起） |
| :---: | :---: |
| <img src="./docs/images/02a-xiaohei-left-click.png" alt="鼠标左键点击高亮" width="100%" /> | <img src="./docs/images/02b-xiaohei-right-click.png" alt="鼠标右键点击高亮" width="100%" /> |

| 金渐层 · 暖金自适配键盘 | 海双布偶 · 客制化 RGB 机械键盘 |
| :---: | :---: |
| <img src="./docs/images/03-golden-typing.png" alt="金渐层自适配键盘" width="100%" /> | <img src="./docs/images/05-ragdoll-rgb.png" alt="布偶猫 RGB 机械键盘" width="100%" /> |

### 3. 原生苹果毛玻璃设置 & 桌宠右键快捷菜单
- 采用 `NSVisualEffectView` 原生苹果毛玻璃侧边栏与卡片式 4 页布局：**伙伴与外观 · 键鼠与音效 · 窗口与隐私 · 偏好与关于**，输入框原生支持 `⌘V` 粘贴与回车导入。
- 支持**在桌宠上直接右键**或点击菜单栏图标快速切换伙伴、暂停同步、开启隐私模式、完全穿透或重置位置。

| 伙伴与外观（实时预览 + 一键切换） | 键鼠与音效（款式配色 + 机械轴体音效） |
| :---: | :---: |
| <img src="./docs/images/settings-companion.png" alt="伙伴与外观设置" width="100%" /> | <img src="./docs/images/settings-input.png" alt="键鼠与音效设置" width="100%" /> |

### 4. 真实猫咪换班音效 & 本地零延迟机械音效
- **键盘与鼠标音效**：纯 Rust 合成多款机械轴体（MX Clear 段落轴、红轴、青轴、静电容）与鼠标微动（清脆、静音、机械），并支持放入自定义 `.wav` 音效包。
- **趣味猫咪换班音效**：猫咪伙伴默认播放基于 CC0 真实猫咪录音剪辑的「猫咪拌嘴 · 真实双喵」与「呆萌喵叫」（导入非猫角色时自动平滑回退为轻快风铃），同时内置 macOS 琉璃清音、跃动和弦与街机对决并支持即时试听，也支持按角色 ID 放置专属 `sounds/voices/<pet-id>.wav`。

---

## 工程架构与隐私边界

| 维度 | 实现细节 |
| --- | --- |
| **原生轻量** | 纯 Rust + `objc2` AppKit，Release 二进制约 **895 KB**，`Contents/Frameworks` 为空，零 Electron / WebView 依赖 |
| **极致省电** | 静态键盘底座 2× Retina 位图缓存（单次 Blit，零 CoreText 重复排版）；无键鼠操作时保持安静静止与低帧率待机，不干扰阅读且极低 CPU |
| **严格隐私** | 只读 `CGEventTap`（`ListenOnly`），键鼠状态仅在内存中驱动动画，不记录、不落盘、不上传任何输入；系统密码框（`IsSecureEventInputEnabled`）自动隐藏按键反馈 |
| **全屏礼让** | 支持按应用列表在全屏观影/演示时自动隐藏；完全穿透模式重启后自动复位，防止无法拖回 |

---

## 快速安装与构建

### 方式一：直接下载 DMG（推荐）
前往 [GitHub Releases](https://github.com/9Ashwin/OpenClack/releases) 下载 `OpenClack-macOS-arm64.dmg`，拖入 `Applications` 后打开。首次使用按引导在 **系统设置 → 隐私与安全性 → 输入监控** 中授权 `OpenClack` 即可实时同步键鼠。

### 方式二：本地从源码构建并安装
```bash
# 运行格式、静态检查与单元测试
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test

# 打包签名后的 release/OpenClack.app 与 release/OpenClack-macOS-arm64.dmg
sh tools/bundle.sh
sh tools/dmg.sh

# 安装到 /Applications/OpenClack.app
sh tools/install.sh
```

### 命令行快捷导入
```bash
# 从 codex-pets.net 直接导入并触发换班切换
/Applications/OpenClack.app/Contents/MacOS/OpenClack --import-cat 'https://codex-pets.net/#/pets/lihua-cat'

# 导入本地 Codex Pets 文件夹、ZIP 或透明 PNG/WebP
/Applications/OpenClack.app/Contents/MacOS/OpenClack --import-cat '/path/to/pet-folder-or-zip'
```

### 自定义音效扩展目录
数据与扩展位于 `~/Library/Application Support/OpenClack/`：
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
请根据我上传的宠物/角色照片，生成一套用于 macOS 桌宠 OpenClack 的透明底素材（不画电脑、键盘或桌面背景）：
1. 若仅生成单图：输出 512x512 透明底 PNG，角色正面坐姿、视线略朝前，边缘干净无白边。
2. 若生成完整动画图集（Codex Pets V2）：输出 1536x2288 透明底 WebP/PNG（8 列 x 11 行，每格 192x208）：
   - Row 0：待机坐姿与眨眼；Row 1/2：向右/向左行走；Row 3：挥爪轻拍；Row 4：开心跳跃；
   - Row 5：蜷缩睡觉；Row 6：坐姿交替拍打（打字）；Row 7：歪头好奇；Row 8：对峙姿态；
   - Row 9-10：16 方向顺时针视线追踪。
保存后运行：/Applications/OpenClack.app/Contents/MacOS/OpenClack --import-cat "/路径/图片或图集目录"
```

</details>

---

## 灵感来源、第三方素材声明与致谢

- **创意灵感**：桌面键鼠陪伴交互的创意灵感来源于 **[Chingyim/Clack-Clack](https://github.com/Chingyim/Clack-Clack)**，感谢原作者带来的有趣创意；OpenClack 是基于纯 Rust + 原生 AppKit 从零独立编写的 MIT 开源实现。
- **软件源码许可**：OpenClack 本体源代码基于 [MIT License](./LICENSE) 开源。
- **第三方伙伴图集（codex-pets.net）**：
  - 预设列表及在线导入功能引用的写实猫咪与社区角色序列帧来自第三方社区站点 **[codex-pets.net](https://codex-pets.net/)**，其版权与许可协议归**各素材原作者及 codex-pets.net** 所有。
  - OpenClack 源代码仓库与发布安装包（`.app` / `.dmg`）**均不内置、不托管、不二次分发**任何第三方图集文件；图集仅在用户主动切换或导入时直接从源站按需下载至本机缓存目录（`~/Library/Application Support/OpenClack/cats/`）。
  - README 中的演示截图与视频仅用于展示兼容效果，不构成对第三方角色素材的再授权；若您是素材作者并希望移除预设快捷入口，欢迎通过 GitHub Issue 联系，我们将第一时间处理。
- **内置猫咪换班音频（CC0）**：
  - 内置的萌猫换班音效（`assets/cat-banter.wav`、`assets/cat-meow.wav`）基于 Freesound 上的 **CC0 1.0 公共领域**音频素材制作（Sound #448084、#813113），键盘与鼠标机械微动音效由本地程序实时合成。
