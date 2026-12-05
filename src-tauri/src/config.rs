use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub general: GeneralConfig,
    pub economy: EconomyConfig,
    pub verification: VerificationConfig,
    pub blocker: BlockerConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct GeneralConfig {
    pub auto_start: bool,
    pub grace_window_seconds: i64,
    pub day_reset_hour: u32,
    pub hotkey: String,
    pub hide_on_blur: bool,
    pub theme: String,        // "dark" | "light"
    pub always_on_top: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct EconomyConfig {
    pub skip_cost_multiplier: i64,
    pub skip_rollover_to_tomorrow: bool,
    pub allow_negative_balance: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct VerificationConfig {
    pub require_screenshot_min_weight: i64,
    pub disable_text_paste: bool,
    pub emergency_void_hold_seconds: u64,
    pub min_text_length: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct BlockerConfig {
    pub poll_interval_ms: u64,
    pub target_processes: Vec<String>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            general: GeneralConfig::default(),
            economy: EconomyConfig::default(),
            verification: VerificationConfig::default(),
            blocker: BlockerConfig::default(),
        }
    }
}

impl Default for GeneralConfig {
    fn default() -> Self {
        Self {
            auto_start: false,
            grace_window_seconds: 60,
            day_reset_hour: 4,
            hotkey: String::new(),
            hide_on_blur: false,
            theme: "light".to_string(),
            always_on_top: false,
        }
    }
}

impl Default for EconomyConfig {
    fn default() -> Self {
        Self {
            skip_cost_multiplier: 5,
            skip_rollover_to_tomorrow: true,
            allow_negative_balance: false,
        }
    }
}

impl Default for VerificationConfig {
    fn default() -> Self {
        Self {
            require_screenshot_min_weight: 3,
            disable_text_paste: true,
            emergency_void_hold_seconds: 5,
            min_text_length: 4,
        }
    }
}

impl Default for BlockerConfig {
    fn default() -> Self {
        Self {
            poll_interval_ms: 1000,
            target_processes: vec![
                "LeagueClient.exe".to_string(),
                "LeagueClientUx.exe".to_string(),
                "LeagueClientUxRender.exe".to_string(),
                "League of Legends.exe".to_string(),
            ],
        }
    }
}

pub const DEFAULT_CONFIG_TOML: &str = r#"# Clear 配置文件
# 修改保存后会自动热重载，也可在托盘右键菜单点击「重新加载配置」

[general]
auto_start = false
grace_window_seconds = 60          # 创建必做任务后的防手误宽限秒数（超时自动锁定）
day_reset_hour = 4                 # 日切时间（默认凌晨 04:00，避免 23:50 豁免后 00:01 被拦）
hotkey = ""                        # 留空交给 AutoHotkey 接管；也可填如 "Alt+Q" 或 "Alt+Space"
hide_on_blur = false               # 默认桌面常驻；设为 true 则失焦自动隐藏
theme = "light"                    # 主题："light" | "dark"
always_on_top = false              # 是否窗口常驻置顶

[economy]
skip_cost_multiplier = 5           # 跳过花费倍率（5 倍权重积分）
skip_rollover_to_tomorrow = true   # 今日临时豁免，次日日切后自动恢复为必做任务
allow_negative_balance = false     # 严格禁止积分透支

[verification]
require_screenshot_min_weight = 3  # 权重 >= 3 时强制要求截图凭证
disable_text_paste = true          # 验收文字框强制禁用粘贴
emergency_void_hold_seconds = 5    # 紧急安全阀需连续长按秒数
min_text_length = 4                # 轻权重任务纯文字验收最少字数

[blocker]
poll_interval_ms = 1000            # 后台进程检测间隔（毫秒，CPU 占用 < 0.1%）
# 精准匹配国服英雄联盟客户端进程（保留 WeGame 不误杀）
target_processes = [
  "LeagueClient.exe",
  "LeagueClientUx.exe",
  "LeagueClientUxRender.exe",
  "League of Legends.exe"
]
"#;

pub fn resolve_data_dir() -> PathBuf {
    if let Ok(appdata) = std::env::var("APPDATA") {
        let dir = PathBuf::from(appdata).join("FocusGate");
        let _ = fs::create_dir_all(&dir);
        return dir;
    }
    let fallback = std::env::current_dir()
        .unwrap_or_else(|_| PathBuf::from("."))
        .join("focusgate_data");
    let _ = fs::create_dir_all(&fallback);
    fallback
}

pub struct ConfigManager {
    pub path: PathBuf,
    pub config: AppConfig,
    last_modified: Option<SystemTime>,
}

impl ConfigManager {
    pub fn load_or_create(data_dir: &Path) -> Self {
        let _ = fs::create_dir_all(data_dir);
        let path = data_dir.join("config.toml");
        if !path.exists() {
            let _ = fs::write(&path, DEFAULT_CONFIG_TOML);
        }
        let (config, last_modified) = Self::read_file(&path);
        Self {
            path,
            config,
            last_modified,
        }
    }

    fn read_file(path: &Path) -> (AppConfig, Option<SystemTime>) {
        let modified = fs::metadata(path).ok().and_then(|m| m.modified().ok());
        let parsed = fs::read_to_string(path)
            .ok()
            .and_then(|raw| toml::from_str::<AppConfig>(raw.trim_start_matches('\u{feff}')).ok())
            .unwrap_or_default();
        (Self::sanitize(parsed), modified)
    }

    fn sanitize(mut cfg: AppConfig) -> AppConfig {
        if cfg.general.grace_window_seconds < 0 {
            cfg.general.grace_window_seconds = 0;
        }
        if cfg.general.day_reset_hour > 23 {
            cfg.general.day_reset_hour = 4;
        }
        if cfg.economy.skip_cost_multiplier < 1 {
            cfg.economy.skip_cost_multiplier = 5;
        }
        if cfg.blocker.poll_interval_ms < 300 {
            cfg.blocker.poll_interval_ms = 300;
        }
        if cfg.verification.emergency_void_hold_seconds < 1 {
            cfg.verification.emergency_void_hold_seconds = 5;
        }
        if cfg.verification.min_text_length < 2 {
            cfg.verification.min_text_length = 2;
        }
        if cfg.general.theme != "light" && cfg.general.theme != "dark" {
            cfg.general.theme = "dark".to_string();
        }
        cfg
    }

    pub fn save(&mut self) -> Result<(), String> {
        let serialized = toml::to_string_pretty(&self.config)
            .map_err(|e| format!("序列化配置失败: {e}"))?;
        fs::write(&self.path, serialized).map_err(|e| format!("写入配置失败: {e}"))?;
        self.last_modified = fs::metadata(&self.path).ok().and_then(|m| m.modified().ok());
        Ok(())
    }

    /// Hot-reloads config.toml if modified on disk. Returns true if reloaded.
    pub fn reload_if_changed(&mut self) -> bool {
        let current_mod = fs::metadata(&self.path).ok().and_then(|m| m.modified().ok());
        if current_mod != self.last_modified {
            let (cfg, modified) = Self::read_file(&self.path);
            self.config = cfg;
            self.last_modified = modified;
            return true;
        }
        false
    }

    pub fn force_reload(&mut self) {
        let (cfg, modified) = Self::read_file(&self.path);
        self.config = cfg;
        self.last_modified = modified;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_config_creation_and_sanitization() {
        let dir = std::env::temp_dir().join(format!(
            "focusgate_cfg_test_{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let mut mgr = ConfigManager::load_or_create(&dir);
        assert!(mgr.path.exists());
        assert_eq!(mgr.config.economy.skip_cost_multiplier, 5);
        assert_eq!(mgr.config.general.day_reset_hour, 4);
        assert!(mgr
            .config
            .blocker
            .target_processes
            .iter()
            .any(|p| p == "LeagueClientUx.exe"));

        // Write invalid values and verify sanitization on reload
        fs::write(
            &mgr.path,
            "[general]\nday_reset_hour = 99\n[economy]\nskip_cost_multiplier = 0\n[blocker]\npoll_interval_ms = 10\n",
        )
        .unwrap();
        mgr.force_reload();
        assert_eq!(mgr.config.general.day_reset_hour, 4);
        assert_eq!(mgr.config.economy.skip_cost_multiplier, 5);
        assert_eq!(mgr.config.blocker.poll_interval_ms, 300);

        let _ = fs::remove_dir_all(&dir);
    }
}
