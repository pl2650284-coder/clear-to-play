use crate::config::{resolve_data_dir, ConfigManager};
use crate::db::Database;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::Mutex;

pub struct AppState {
    pub data_dir: PathBuf,
    pub db: Mutex<Database>,
    pub config: Mutex<ConfigManager>,
    /// True while an inline verification drawer, emergency void, or screen snip is active.
    /// Prevents hide-on-blur from interrupting the user.
    pub busy_overlay: AtomicBool,
}

impl AppState {
    pub fn init() -> Result<Self, String> {
        let data_dir = resolve_data_dir();
        let config_mgr = ConfigManager::load_or_create(&data_dir);
        let db_path = data_dir.join("focusgate.db");
        let db = Database::open(&db_path).map_err(|e| format!("打开数据库失败: {e}"))?;
        Ok(Self {
            data_dir,
            db: Mutex::new(db),
            config: Mutex::new(config_mgr),
            busy_overlay: AtomicBool::new(false),
        })
    }
}
