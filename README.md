<div align="center">
  <img src="src-tauri/icons/icon.png" alt="Clear Icon" width="84" height="84" />
  <h1>Clear</h1>
  <p><strong>Clear your tasks, clear to play.</strong></p>
  <p>一款极致轻量的 Windows 桌面自律门禁小组件 —— 先完成必做任务，再安心开黑。</p>
</div>

---

## 为什么做 Clear？

很多人（包括我自己）都有过这样的体验：明明安排好了今天要做的事，却顺手点开了英雄联盟，一局接一局，回头看计划表一行没动。

市面上大多数自律工具要么**太重**（复杂面板、十几个按钮，三天就不想打开），要么**太软**（冲动上来一秒就能随便打勾或直接删掉任务）。**Clear** 尝试走一条「**外极简，内硬核**」的路：

- **前台**：仿 Google Tasks 极简无边框桌面卡片，零多余按钮，体积约 **5 MB**、后台常驻内存仅几 MB。
- **后台**：原生 Win32 进程守护 + 分层防自欺验收 + 60 秒锁定防删 + `1× 赚取 / 5× 豁免` 积分经济学。

---

## 核心功能

- **精准游戏拦截（默认内置国服英雄联盟）**
  - 当列表存在**已生效且未完成**的「必做」任务时，启动游戏会自动终止目标进程并置顶弹出任务卡片。
  - 默认拦截 `LeagueClient.exe` / `LeagueClientUx.exe` / `LeagueClientUxRender.exe` / `League of Legends.exe`（保留 WeGame 不误杀），可在 `config.toml` 中任意扩展 Steam、Valorant 等其他游戏或娱乐进程。
- **任务定时生效**
  - 仿 Google Tasks 三行创建器：支持设置 `今天`、`明天` 或自定义具体日期与时间（如 `今晚 20:00`）。
  - **未到生效时间的任务不会提前阻断游戏**，到达设定时间后自动激活拦截，也支持提前完成拿分。
- **分层防自欺验收（Proof of Completion）**
  - **权重 `1–2`**：点击圆圈原地无缝展开，支持 `Ctrl+V` 贴图 / 一键调用系统区域截屏，或手打完成说明（**输入框硬性禁用文本粘贴**）。
  - **权重 `≥ 3`**：强制提交截图凭证 + 一句话成果说明。
  - 所有截图自动按月归档至 `%APPDATA%\FocusGate\proofs\YYYY-MM\`，可从托盘菜单随时回看成就记录。
- **60 秒防手误锁定 + 紧急安全阀**
  - 必做任务创建 60 秒内可自由修改/删除；超时自动锁定，禁止冲动免费删除或降级。
  - 遇真实不可抗力时，**右键锁定任务**可展开紧急作废通道（需填写 ≥ 4 字原因 + 连续长按 5 秒，无积分）。
- **1× 赚取 / 5× 临时豁免积分机制**
  - 每完成一项任务获得等于其权重的积分（`✦ W`）。
  - 消耗 `5 × W` 积分可点击悬停跳过图标（`▷|`）对该必做任务执行**今日临时豁免**（严禁透支），放行今日游戏，次日凌晨 `04:00` 日切后自动恢复为必做。
- **零冲突 AutoHotkey 联动 & 自由缩放**
  - 单实例架构，支持 `focusgate.exe --toggle` 毫秒级呼出/隐藏；四边及四角可自由拖拽调大小，关闭隐藏后再次打开自动复位默认尺寸。

---

## 交互速览

| 操作 | 效果 |
| :--- | :--- |
| 点击「添加任务」 | 平滑展开三行输入区（标题 / 必做与权重 / 生效时间） |
| 输入 `!完成报告 #3` 回车 | 快捷语法：自动设为「必做」+ 权重 `3` |
| 点击任务左侧圆圈 | 原地无缝展开内联验收区（支持直接 `Ctrl+V` 贴图或点击「截屏」） |
| 悬停任务行 | 右侧平滑浮现 `▷|`（今日豁免）或垃圾桶图标（可删状态下） |
| 右键已锁定的必做任务 | 展开高摩擦紧急作废安全阀（长按 5 秒 + 填写原因） |
| 按 `Esc` / 点击右上角 `×` | 收起抽屉或隐藏至系统托盘（后台继续守护） |
| 右键系统托盘图标 | 打开 `config.toml`、打开 `proofs` 证据目录、重载配置或退出 |

---

## 快速开始

### 1. 本地开发预览

需要已安装 **Node.js (≥ 20)** 与 **Rust (`x86_64-pc-windows-msvc`)**：

```powershell
npm install
npm run tauri dev
```

或直接双击根目录的 `启动开发预览.bat`。

### 2. 编译独立 Release 可执行文件

```powershell
# 运行 Rust 核心单元测试
cd src-tauri && cargo test

# 编译轻量单文件 Release 程序（约 4.7 MB）
npm run tauri build -- --no-bundle
```

编译产物位于 `src-tauri\target\release\focusgate.exe`。

### 3. AutoHotkey v2 全局快捷键联动

将 [scripts/focusgate.ahk](scripts/focusgate.ahk) 中的热键片段加入您现有的 AHK 脚本（默认 `Alt + Q` 切换显示/隐藏）：

```ahk
!q:: {
    Run('"你的路径\focusgate.exe" --toggle', , "Hide")
}
```

### 4. 国服 WeGame 高权限静默开机自启（推荐）

部分游戏客户端可能以管理员权限拉起，右键以**管理员身份**打开 PowerShell 运行内置脚本，即可注册无 UAC 弹窗的高权限开机计划任务：

```powershell
.\scripts\install_elevated_autostart.ps1

# 如需卸载自启
.\scripts\install_elevated_autostart.ps1 -Uninstall
```

---

## 高级配置 (`config.toml`)

所有低频设置均收口于本地 `%APPDATA%\FocusGate\config.toml`（右键托盘即可打开，保存后自动热重载，不污染主界面）：

```toml
[general]
grace_window_seconds = 60          # 必做任务创建后的防手误宽限秒数
day_reset_hour = 4                 # 日切小时（默认凌晨 04:00）
hotkey = ""                        # 留空交给 AutoHotkey；也可填如 "Alt+Q"
hide_on_blur = false               # 默认常驻桌面；true 则失焦自动隐藏
theme = "light"                    # "light" | "dark"
always_on_top = false              # 是否窗口常驻置顶

[economy]
skip_cost_multiplier = 5           # 跳过花费倍率（5 倍权重）
skip_rollover_to_tomorrow = true   # 跳过后次日自动恢复为必做
allow_negative_balance = false     # 禁止积分透支

[verification]
require_screenshot_min_weight = 3  # 权重 >= 3 强制截图凭证
disable_text_paste = true          # 验收文字框强制禁用粘贴
emergency_void_hold_seconds = 5    # 紧急作废长按秒数
min_text_length = 4                # 轻权重纯文字验收最少字数

[blocker]
poll_interval_ms = 1000            # 进程扫描间隔（毫秒）
target_processes = [
  "LeagueClient.exe",
  "LeagueClientUx.exe",
  "LeagueClientUxRender.exe",
  "League of Legends.exe"
]
```

---

## 技术栈与架构

- **框架**：[Tauri v2](https://v2.tauri.app/)（Rust 原生后台 + Windows WebView2）
- **前端**：Vanilla TypeScript + Vite + Material Design 3 极简无框样式（零重型前端框架，生产产物 gzip 约 15 KB）
- **存储**：SQLite（`rusqlite` 内置静态编译，零外部 DLL 依赖）+ `config.toml` 热重载
- **系统层**：`windows-sys` 原生 `CreateToolhelp32Snapshot` / `TerminateProcess` 进程门禁 + Windows 系统级区域截屏 (`ms-screenclip:`) 自动回传

---

## License

MIT
