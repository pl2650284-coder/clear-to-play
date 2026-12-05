use crate::config::AppConfig;
use crate::db::{current_day_start_timestamp, next_reset_timestamp, Database, TaskRecord};
use crate::proof::save_proof_image;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskView {
    pub id: i64,
    pub title: String,
    pub priority: String,
    pub weight: i64,
    pub status: String,
    pub created_at: i64,
    pub lock_at: i64,
    pub effective_at: Option<i64>,
    pub is_scheduled: bool,
    pub snoozed_until: Option<i64>,
    pub is_locked: bool,
    pub grace_remaining_secs: i64,
    pub skip_cost: i64,
    pub can_skip: bool,
    pub require_screenshot: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConfigSummary {
    pub disable_text_paste: bool,
    pub emergency_void_hold_seconds: u64,
    pub require_screenshot_min_weight: i64,
    pub skip_cost_multiplier: i64,
    pub min_text_length: usize,
    pub day_reset_hour: u32,
    pub hide_on_blur: bool,
    pub theme: String,
    pub always_on_top: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSnapshot {
    pub points: i64,
    pub tasks: Vec<TaskView>,
    pub blocking_count: usize,
    pub is_unlocked: bool,
    pub today_interceptions: i64,
    pub config: ConfigSummary,
}

pub fn build_snapshot(db: &Database, cfg: &AppConfig, now: i64) -> Result<AppSnapshot, String> {
    db.restore_expired_skips(now)
        .map_err(|e| format!("恢复到期豁免任务失败: {e}"))?;

    let points = db
        .current_balance()
        .map_err(|e| format!("读取积分失败: {e}"))?;
    let records = db
        .list_visible_tasks(now)
        .map_err(|e| format!("读取任务列表失败: {e}"))?;
    let day_start = current_day_start_timestamp(now, cfg.general.day_reset_hour);
    let today_interceptions = db.count_interceptions_since(day_start).unwrap_or(0);

    let mut blocking_count = 0usize;
    let tasks = records
        .into_iter()
        .map(|rec| {
            let is_effective = rec.effective_at.map(|ts| ts <= now).unwrap_or(true);
            if rec.status == "active" && rec.priority == "must" && is_effective {
                blocking_count += 1;
            }
            to_task_view(rec, points, cfg, now)
        })
        .collect();

    Ok(AppSnapshot {
        points,
        tasks,
        blocking_count,
        is_unlocked: blocking_count == 0,
        today_interceptions,
        config: ConfigSummary {
            disable_text_paste: cfg.verification.disable_text_paste,
            emergency_void_hold_seconds: cfg.verification.emergency_void_hold_seconds,
            require_screenshot_min_weight: cfg.verification.require_screenshot_min_weight,
            skip_cost_multiplier: cfg.economy.skip_cost_multiplier,
            min_text_length: cfg.verification.min_text_length,
            day_reset_hour: cfg.general.day_reset_hour,
            hide_on_blur: cfg.general.hide_on_blur,
            theme: cfg.general.theme.clone(),
            always_on_top: cfg.general.always_on_top,
        },
    })
}

fn to_task_view(rec: TaskRecord, points: i64, cfg: &AppConfig, now: i64) -> TaskView {
    let grace_remaining = (rec.lock_at - now).max(0);
    let is_scheduled = rec.status == "active" && rec.effective_at.map(|ts| ts > now).unwrap_or(false);
    let is_locked = rec.priority == "must" && rec.status == "active" && now >= rec.lock_at;
    let skip_cost = rec.weight * cfg.economy.skip_cost_multiplier;
    let can_skip = cfg.economy.allow_negative_balance || points >= skip_cost;
    let require_screenshot = rec.weight >= cfg.verification.require_screenshot_min_weight;

    TaskView {
        id: rec.id,
        title: rec.title,
        priority: rec.priority,
        weight: rec.weight,
        status: rec.status,
        created_at: rec.created_at,
        lock_at: rec.lock_at,
        effective_at: rec.effective_at,
        is_scheduled,
        snoozed_until: rec.snoozed_until,
        is_locked,
        grace_remaining_secs: grace_remaining,
        skip_cost,
        can_skip,
        require_screenshot,
    }
}

pub fn create_task(
    db: &Database,
    cfg: &AppConfig,
    title: &str,
    priority: &str,
    weight: i64,
    effective_at: Option<i64>,
    now: i64,
) -> Result<i64, String> {
    let clean_title = title.trim();
    if clean_title.is_empty() {
        return Err("任务标题不能为空".to_string());
    }
    if clean_title.chars().count() > 120 {
        return Err("任务标题请控制在 120 字以内".to_string());
    }
    let clean_priority = match priority {
        "must" => "must",
        "normal" => "normal",
        _ => return Err("无效的任务优先级".to_string()),
    };
    let clean_weight = weight.clamp(1, 5);
    let lock_at = now + cfg.general.grace_window_seconds.max(0);

    db.insert_task(
        clean_title,
        clean_priority,
        clean_weight,
        now,
        lock_at,
        effective_at,
    )
    .map_err(|e| format!("创建任务失败: {e}"))
}

pub fn delete_task(db: &Database, id: i64, now: i64) -> Result<(), String> {
    let rec = db
        .get_task(id)
        .map_err(|e| format!("查询任务失败: {e}"))?
        .ok_or_else(|| "任务不存在".to_string())?;

    if rec.status != "active" {
        return Err("该任务当前不可删除".to_string());
    }
    if rec.priority == "must" && now >= rec.lock_at {
        return Err(
            "已过宽限期，必做任务已锁定不可免费删除。请完成验收、消耗积分跳过，或右键长按紧急作废。"
                .to_string(),
        );
    }

    db.mark_deleted(id)
        .map_err(|e| format!("删除任务失败: {e}"))
}

pub fn update_task(
    db: &Database,
    id: i64,
    title: &str,
    priority: &str,
    weight: i64,
    now: i64,
) -> Result<(), String> {
    let rec = db
        .get_task(id)
        .map_err(|e| format!("查询任务失败: {e}"))?
        .ok_or_else(|| "任务不存在".to_string())?;

    if rec.status != "active" {
        return Err("该任务当前不可编辑".to_string());
    }
    if rec.priority == "must" && now >= rec.lock_at {
        return Err("已过宽限期，必做任务已锁定，禁止修改或降级".to_string());
    }
    let clean_title = title.trim();
    if clean_title.is_empty() {
        return Err("任务标题不能为空".to_string());
    }
    let clean_priority = match priority {
        "must" => "must",
        "normal" => "normal",
        _ => return Err("无效的任务优先级".to_string()),
    };
    let clean_weight = weight.clamp(1, 5);

    db.update_task(id, clean_title, clean_priority, clean_weight)
        .map_err(|e| format!("更新任务失败: {e}"))
}

pub fn complete_task(
    db: &mut Database,
    cfg: &AppConfig,
    data_dir: &Path,
    id: i64,
    text_note: Option<String>,
    image_base64: Option<String>,
    now: i64,
) -> Result<i64, String> {
    let rec = db
        .get_task(id)
        .map_err(|e| format!("查询任务失败: {e}"))?
        .ok_or_else(|| "任务不存在".to_string())?;

    if rec.status != "active" && rec.status != "skipped_today" {
        return Err("该任务已完成或已关闭".to_string());
    }

    let trimmed_text = text_note
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let has_image = image_base64
        .as_deref()
        .map(|s| !s.trim().is_empty())
        .unwrap_or(false);

    let require_screenshot = rec.weight >= cfg.verification.require_screenshot_min_weight;
    if require_screenshot {
        if !has_image {
            return Err(format!(
                "权重 ≥ {} 的任务必须提交截图凭证（Ctrl+V 贴图或点击截屏）",
                cfg.verification.require_screenshot_min_weight
            ));
        }
        if trimmed_text
            .as_deref()
            .map(|s| s.chars().count() < 2)
            .unwrap_or(true)
        {
            return Err("请附带一句简短的完成成果说明（至少 2 个字）".to_string());
        }
    } else if !has_image {
        let len = trimmed_text
            .as_deref()
            .map(|s| s.chars().count())
            .unwrap_or(0);
        if len < cfg.verification.min_text_length {
            return Err(format!(
                "请提交截图凭证，或手打至少 {} 字的完成说明",
                cfg.verification.min_text_length
            ));
        }
    }

    let saved_image_path = match image_base64.as_deref().filter(|s| !s.trim().is_empty()) {
        Some(b64) => Some(save_proof_image(data_dir, id, b64)?),
        None => None,
    };

    let proof_type = match (&saved_image_path, &trimmed_text) {
        (Some(_), Some(_)) => "hybrid",
        (Some(_), None) => "screenshot",
        (None, Some(_)) => "text",
        (None, None) => return Err("缺少有效验收凭证".to_string()),
    };

    db.complete_task_tx(
        id,
        proof_type,
        trimmed_text.as_deref(),
        saved_image_path.as_deref(),
        rec.weight,
        now,
    )
    .map_err(|e| format!("提交验收失败: {e}"))
}

pub fn skip_task(
    db: &mut Database,
    cfg: &AppConfig,
    id: i64,
    now: i64,
) -> Result<i64, String> {
    let rec = db
        .get_task(id)
        .map_err(|e| format!("查询任务失败: {e}"))?
        .ok_or_else(|| "任务不存在".to_string())?;

    if rec.status != "active" {
        return Err("只有进行中的任务才能跳过".to_string());
    }
    if rec.priority != "must" {
        return Err("普通任务不会阻断游戏，无需消耗积分跳过".to_string());
    }

    let cost = rec.weight * cfg.economy.skip_cost_multiplier;
    let balance = db
        .current_balance()
        .map_err(|e| format!("读取积分失败: {e}"))?;

    if !cfg.economy.allow_negative_balance && balance < cost {
        return Err(format!(
            "积分不足：跳过需 {} ✦，当前余额 {} ✦（还差 {} ✦）",
            cost,
            balance,
            cost - balance
        ));
    }

    let (new_status, snoozed_until) = if cfg.economy.skip_rollover_to_tomorrow {
        (
            "skipped_today",
            Some(next_reset_timestamp(now, cfg.general.day_reset_hour)),
        )
    } else {
        ("voided", None)
    };

    db.skip_task_tx(id, cost, new_status, snoozed_until, now)
        .map_err(|e| format!("积分跳过失败: {e}"))
}

pub fn emergency_void_task(
    db: &Database,
    id: i64,
    reason: &str,
    now: i64,
) -> Result<(), String> {
    let rec = db
        .get_task(id)
        .map_err(|e| format!("查询任务失败: {e}"))?
        .ok_or_else(|| "任务不存在".to_string())?;

    if rec.status != "active" && rec.status != "skipped_today" {
        return Err("该任务当前无需作废".to_string());
    }
    let clean_reason = reason.trim();
    if clean_reason.chars().count() < 4 {
        return Err("请填写至少 4 字的真实作废原因".to_string());
    }

    db.void_task(id, clean_reason, now)
        .map_err(|e| format!("紧急作废失败: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Database;
    use chrono::{Local, NaiveDate, TimeZone};

    fn test_temp_dir() -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "focusgate_test_{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn test_grace_window_and_lock() {
        let db = Database::open_in_memory().unwrap();
        let cfg = AppConfig::default(); // 60s grace
        let t0 = 1_700_000_000;

        let id1 = create_task(&db, &cfg, "完成报告", "must", 2, None, t0).unwrap();
        // Within grace window: delete succeeds
        assert!(delete_task(&db, id1, t0 + 30).is_ok());

        let id2 = create_task(&db, &cfg, "背 50 个单词", "must", 1, None, t0).unwrap();
        // Past grace window: delete & edit are rejected
        assert!(delete_task(&db, id2, t0 + 60).is_err());
        assert!(update_task(&db, id2, "降级", "normal", 1, t0 + 61).is_err());

        // Emergency void requires >= 4 chars reason
        assert!(emergency_void_task(&db, id2, "算了", t0 + 65).is_err());
        assert!(emergency_void_task(&db, id2, "今天临时出差取消计划", t0 + 65).is_ok());
    }

    #[test]
    fn test_points_economy_and_skip_rollover() {
        let mut db = Database::open_in_memory().unwrap();
        let cfg = AppConfig::default(); // 5x skip cost, rollover at 04:00
        let dir = test_temp_dir();

        // Pick 23:30 local time on a fixed date
        let dt_2330 = Local
            .from_local_datetime(
                &NaiveDate::from_ymd_opt(2026, 12, 5)
                    .unwrap()
                    .and_hms_opt(23, 30, 0)
                    .unwrap(),
            )
            .earliest()
            .unwrap()
            .timestamp();

        // Create and complete a weight-5 task (requires screenshot + note)
        let earn_id = create_task(&db, &cfg, "大项目重构", "must", 5, None, dt_2330).unwrap();
        // Fails without screenshot
        assert!(complete_task(
            &mut db,
            &cfg,
            &dir,
            earn_id,
            Some("写完了".to_string()),
            None,
            dt_2330 + 10
        )
        .is_err());

        // Valid 1x1 PNG base64
        let tiny_png = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=";
        let bal = complete_task(
            &mut db,
            &cfg,
            &dir,
            earn_id,
            Some("完成核心重构".to_string()),
            Some(tiny_png.to_string()),
            dt_2330 + 15,
        )
        .unwrap();
        assert_eq!(bal, 5);

        // Create a weight-2 must task -> skip cost = 10 -> insufficient balance
        let expensive_id = create_task(&db, &cfg, "写论文", "must", 2, None, dt_2330 + 20).unwrap();
        assert!(skip_task(&mut db, &cfg, expensive_id, dt_2330 + 30).is_err());

        // Create a weight-1 must task -> skip cost = 5 -> succeeds!
        let cheap_id = create_task(&db, &cfg, "整理桌面", "must", 1, None, dt_2330 + 25).unwrap();
        let bal_after_skip = skip_task(&mut db, &cfg, cheap_id, dt_2330 + 35).unwrap();
        assert_eq!(bal_after_skip, 0);

        // At 00:05 next calendar day, still snoozed (before 04:00 AM reset!)
        let dt_0005 = dt_2330 + 35 * 60;
        let snap_midnight = build_snapshot(&db, &cfg, dt_0005).unwrap();
        let skipped = snap_midnight
            .tasks
            .iter()
            .find(|t| t.id == cheap_id)
            .unwrap();
        assert_eq!(skipped.status, "skipped_today");

        // At 04:01 AM, automatically restores to active!
        let dt_0401 = dt_2330 + 4 * 3600 + 31 * 60;
        let snap_morning = build_snapshot(&db, &cfg, dt_0401).unwrap();
        let revived = snap_morning
            .tasks
            .iter()
            .find(|t| t.id == cheap_id)
            .unwrap();
        assert_eq!(revived.status, "active");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_light_task_verification_and_late_night_reset() {
        let mut db = Database::open_in_memory().unwrap();
        let cfg = AppConfig::default();
        let dir = test_temp_dir();

        // 01:30 AM local time -> next reset should be 04:00 AM the same morning
        let dt_0130 = Local
            .from_local_datetime(
                &NaiveDate::from_ymd_opt(2026, 12, 6)
                    .unwrap()
                    .and_hms_opt(1, 30, 0)
                    .unwrap(),
            )
            .earliest()
            .unwrap()
            .timestamp();

        let light_id = create_task(&db, &cfg, "整理笔记", "normal", 2, None, dt_0130).unwrap();
        // Normal task cannot be skipped
        assert!(skip_task(&mut db, &cfg, light_id, dt_0130 + 5).is_err());
        // Too-short text note (< 4 chars) without screenshot rejected
        assert!(complete_task(
            &mut db,
            &cfg,
            &dir,
            light_id,
            Some("好了".to_string()),
            None,
            dt_0130 + 10
        )
        .is_err());
        // Valid >= 4 chars text note accepted for weight 2 -> +2 points
        let bal = complete_task(
            &mut db,
            &cfg,
            &dir,
            light_id,
            Some("已整理完第三章重点".to_string()),
            None,
            dt_0130 + 12,
        )
        .unwrap();
        assert_eq!(bal, 2);

        // Verify 01:30 AM next_reset_timestamp is 04:00 AM same day (+2.5 hours)
        let reset_ts = next_reset_timestamp(dt_0130, 4);
        assert_eq!(reset_ts - dt_0130, 2 * 3600 + 30 * 60);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_scheduled_task_effective_time() {
        let mut db = Database::open_in_memory().unwrap();
        let cfg = AppConfig::default();
        let dir = test_temp_dir();
        let t0 = 1_700_000_000;
        let effective = t0 + 3600; // 1 hour later

        let id = create_task(&db, &cfg, "晚上背单词", "must", 2, Some(effective), t0).unwrap();

        // Before effective time: does NOT block games
        let snap_before = build_snapshot(&db, &cfg, t0 + 1800).unwrap();
        assert_eq!(snap_before.blocking_count, 0);
        assert!(snap_before.is_unlocked);
        assert_eq!(db.count_blocking_tasks(t0 + 1800).unwrap(), 0);
        let tv_before = snap_before.tasks.iter().find(|t| t.id == id).unwrap();
        assert!(tv_before.is_scheduled);

        // At/after effective time: automatically blocks games
        let snap_after = build_snapshot(&db, &cfg, effective).unwrap();
        assert_eq!(snap_after.blocking_count, 1);
        assert!(!snap_after.is_unlocked);
        assert_eq!(db.count_blocking_tasks(effective).unwrap(), 1);
        let tv_after = snap_after.tasks.iter().find(|t| t.id == id).unwrap();
        assert!(!tv_after.is_scheduled);

        // Early completion before effective_at is also allowed
        let id2 = create_task(&db, &cfg, "提前复习", "must", 1, Some(effective), t0).unwrap();
        let bal = complete_task(
            &mut db,
            &cfg,
            &dir,
            id2,
            Some("提前复习完成".to_string()),
            None,
            t0 + 100,
        )
        .unwrap();
        assert_eq!(bal, 1);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
