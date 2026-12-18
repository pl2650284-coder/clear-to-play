<div align="center">
  <img src="src-tauri/icons/icon.png" alt="Clear Icon" width="84" height="84" />
  <h1>Clear</h1>
  <p><strong>Clear your tasks, clear to play.</strong></p>
  <p>极致轻量的 Windows 桌面自律门禁小组件 —— 先完成必做任务，再安心开黑。</p>
</div>

---

## 项目简介

市面上大多数自律工具要么**太重**（复杂面板、高内存占用），要么**太软**（冲动时一秒勾选或直接删掉任务）。**Clear** 尝试走一条「**外极简，内硬核**」的路线：

- **极致轻量**：基于 **Tauri 2 + Rust + Vanilla TypeScript**，零重型前端框架，单文件 Release 产物约 **4.7 MB**、前端 gzip 约 **15 KB**、零外部 DLL 依赖。
- **硬核门禁**：Win32 原生进程守护 + 分层防自欺验收 + 60 秒防误删锁定 + `1× 赚取 / 5× 豁免` 积分机制。

---

## 核心功能

- **精准游戏拦截**：存在已生效且未完成的「必做」任务时，启动目标游戏会自动终止进程并置顶弹出任务卡片。默认拦截国服英雄联盟核心进程（不误杀 WeGame），可在 `config.toml` 中热重载扩展 Steam、Valorant 等任意进程。
- **定时生效与快捷语法**：支持设置 `今天`、`明天` 或具体时间（未到生效时间不提前阻断）；支持 `!完成报告 #3` 快捷创建“必做 + 权重 3”任务。
- **分层防自欺验收（Proof of Completion）**：
  - 权重 `1–2`：支持 `Ctrl+V` 贴图、调用系统区域截屏或手打完成说明（输入框硬性禁用文本粘贴）；
  - 权重 `≥ 3`：强制提交截图凭证 + 成果说明，截图自动按月归档至 `%APPDATA%\FocusGate\proofs\YYYY-MM\`。
- **防误删锁定与紧急安全阀**：必做任务创建 60 秒后自动锁定禁止免费删除；遇不可抗力可通过右键触发紧急作废（需填写原因并连续长按 5 秒，不记分）。
- **积分豁免机制**：完成任务获得等于权重的积分（`✦ W`），消耗 `5 × W` 积分可对该必做任务执行今日临时豁免（严禁透支），次日凌晨 `04:00` 日切自动恢复。
- **单实例热键联动**：支持 `--toggle` 毫秒级呼出/隐藏，无缝衔接 AutoHotkey v2 全局快捷键。

---

## 技术栈与目录结构

| 层级 | 技术 |
| :--- | :--- |
| 桌面框架 | Tauri 2（Rust 后台 + Windows WebView2） |
| 前端 | Vanilla TypeScript + Vite（无框极简样式，gzip ~15 KB） |
| 持久化与配置 | SQLite（`rusqlite` 静态内嵌编译）+ `config.toml` 热重载 |
| 系统集成 | `windows-sys`（`CreateToolhelp32Snapshot` / `TerminateProcess`）+ `ms-screenclip:` 截屏监听 |

```text
clear-to-play/
├── src/                  # Vanilla TypeScript 前端、快捷语法解析与极简样式
├── src-tauri/src/        # Rust 核心：policy 策略引擎、watcher 进程守护、db、proof、tray、config
└── scripts/              # AutoHotkey v2 热键脚本 & 无 UAC 高权限计划任务自启脚本
```

---

## 快速开始

需要已安装 **Node.js (≥ 20)** 与 **Rust (`x86_64-pc-windows-msvc`)**：

```powershell
# 安装依赖并启动开发预览
npm install
npm run tauri dev

# 运行 Rust 核心单元测试
cd src-tauri && cargo test

# 编译轻量单文件 Release 可执行文件（约 4.7 MB）
npm run tauri build -- --no-bundle
```

编译产物位于 `src-tauri\target\release\Clear.exe`。

### AutoHotkey v2 快捷键联动

将 [scripts/focusgate.ahk](scripts/focusgate.ahk) 加入本地 AHK 脚本（默认 `Ctrl + Win + Q` 呼出/隐藏）：

```ahk
^#q:: {
    Run('"你的路径\Clear.exe" --toggle', , "Hide")
}
```

### 高权限静默开机自启（适配提权游戏客户端）

以管理员身份打开 PowerShell 执行内置脚本，注册无 UAC 弹窗的计划任务：

```powershell
.\scripts\install_elevated_autostart.ps1

# 卸载自启
.\scripts\install_elevated_autostart.ps1 -Uninstall
```

---

## 高级配置 (`config.toml`)

低频配置统一收口于 `%APPDATA%\FocusGate\config.toml`（右键托盘打开，保存即热重载）：

```toml
[general]
grace_window_seconds = 60          # 必做任务防误删宽限秒数
day_reset_hour = 4                 # 日切小时（默认凌晨 04:00）
theme = "light"                    # "light" | "dark"

[economy]
skip_cost_multiplier = 5           # 临时豁免花费倍率
skip_rollover_to_tomorrow = true   # 次日自动恢复必做
allow_negative_balance = false     # 禁止积分透支

[verification]
require_screenshot_min_weight = 3  # 权重 >= 3 强制截图凭证
disable_text_paste = true          # 验收说明禁用粘贴
emergency_void_hold_seconds = 5    # 紧急作废长按秒数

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

## License

MIT
