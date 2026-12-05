use chrono::{Duration, Local, NaiveTime, TimeZone};
use rusqlite::{params, Connection, Result as SqlResult};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TaskRecord {
    pub id: i64,
    pub title: String,
    pub priority: String, // "must" | "normal"
    pub weight: i64,
    pub status: String, // "active" | "completed" | "skipped_today" | "voided" | "deleted"
    pub created_at: i64,
    pub lock_at: i64,
    pub effective_at: Option<i64>,
    pub snoozed_until: Option<i64>,
    pub completed_at: Option<i64>,
    pub void_reason: Option<String>,
}

pub struct Database {
    conn: Connection,
}

impl Database {
    pub fn open(path: &Path) -> SqlResult<Self> {
        let conn = Connection::open(path)?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        let db = Self { conn };
        db.init_schema()?;
        Ok(db)
    }

    #[cfg(test)]
    pub fn open_in_memory() -> SqlResult<Self> {
        let conn = Connection::open_in_memory()?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        let db = Self { conn };
        db.init_schema()?;
        Ok(db)
    }

    fn init_schema(&self) -> SqlResult<()> {
        self.conn.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS tasks (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                title TEXT NOT NULL,
                priority TEXT NOT NULL CHECK(priority IN ('must', 'normal')),
                weight INTEGER NOT NULL CHECK(weight >= 1 AND weight <= 10),
                status TEXT NOT NULL CHECK(status IN ('active', 'completed', 'skipped_today', 'voided', 'deleted')),
                created_at INTEGER NOT NULL,
                lock_at INTEGER NOT NULL,
                effective_at INTEGER,
                snoozed_until INTEGER,
                completed_at INTEGER,
                void_reason TEXT
            );

            CREATE INDEX IF NOT EXISTS idx_tasks_status_priority
                ON tasks(status, priority);

            CREATE TABLE IF NOT EXISTS verifications (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                task_id INTEGER NOT NULL REFERENCES tasks(id),
                proof_type TEXT NOT NULL CHECK(proof_type IN ('screenshot', 'text', 'hybrid')),
                text_note TEXT,
                image_path TEXT,
                verified_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS point_ledger (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                delta INTEGER NOT NULL,
                reason TEXT NOT NULL,
                task_id INTEGER,
                balance_after INTEGER NOT NULL,
                note TEXT,
                created_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS interception_logs (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                process_name TEXT NOT NULL,
                blocking_task_count INTEGER NOT NULL,
                access_denied INTEGER NOT NULL DEFAULT 0,
                intercepted_at INTEGER NOT NULL
            );
            "#,
        )?;
        self.migrate_schema()?;
        Ok(())
    }

    fn migrate_schema(&self) -> SqlResult<()> {
        let mut stmt = self.conn.prepare("PRAGMA table_info(tasks)")?;
        let cols: Vec<String> = stmt
            .query_map([], |row| row.get::<_, String>(1))?
            .filter_map(Result::ok)
            .collect();
        if !cols.iter().any(|c| c == "effective_at") {
            self.conn
                .execute("ALTER TABLE tasks ADD COLUMN effective_at INTEGER", [])?;
        }
        Ok(())
    }

    /// Restores any `skipped_today` tasks whose `snoozed_until` has elapsed.
    pub fn restore_expired_skips(&self, now: i64) -> SqlResult<usize> {
        self.conn.execute(
            "UPDATE tasks
             SET status = 'active', snoozed_until = NULL
             WHERE status = 'skipped_today'
               AND snoozed_until IS NOT NULL
               AND snoozed_until <= ?1",
            params![now],
        )
    }

    pub fn current_balance(&self) -> SqlResult<i64> {
        let mut stmt = self
            .conn
            .prepare("SELECT balance_after FROM point_ledger ORDER BY id DESC LIMIT 1")?;
        let mut rows = stmt.query([])?;
        if let Some(row) = rows.next()? {
            Ok(row.get(0)?)
        } else {
            Ok(0)
        }
    }

    pub fn list_visible_tasks(&self, now: i64) -> SqlResult<Vec<TaskRecord>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, title, priority, weight, status, created_at, lock_at, effective_at, snoozed_until, completed_at, void_reason
             FROM tasks
             WHERE status IN ('active', 'skipped_today')
             ORDER BY
               CASE status WHEN 'active' THEN 0 ELSE 1 END ASC,
               CASE WHEN effective_at IS NULL OR effective_at <= ?1 THEN 0 ELSE 1 END ASC,
               CASE priority WHEN 'must' THEN 0 ELSE 1 END ASC,
               COALESCE(effective_at, 0) ASC,
               weight DESC,
               created_at ASC",
        )?;
        let rows = stmt.query_map(params![now], |row| {
            Ok(TaskRecord {
                id: row.get(0)?,
                title: row.get(1)?,
                priority: row.get(2)?,
                weight: row.get(3)?,
                status: row.get(4)?,
                created_at: row.get(5)?,
                lock_at: row.get(6)?,
                effective_at: row.get(7)?,
                snoozed_until: row.get(8)?,
                completed_at: row.get(9)?,
                void_reason: row.get(10)?,
            })
        })?;
        rows.collect()
    }

    pub fn get_task(&self, id: i64) -> SqlResult<Option<TaskRecord>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, title, priority, weight, status, created_at, lock_at, effective_at, snoozed_until, completed_at, void_reason
             FROM tasks WHERE id = ?1",
        )?;
        let mut rows = stmt.query(params![id])?;
        if let Some(row) = rows.next()? {
            Ok(Some(TaskRecord {
                id: row.get(0)?,
                title: row.get(1)?,
                priority: row.get(2)?,
                weight: row.get(3)?,
                status: row.get(4)?,
                created_at: row.get(5)?,
                lock_at: row.get(6)?,
                effective_at: row.get(7)?,
                snoozed_until: row.get(8)?,
                completed_at: row.get(9)?,
                void_reason: row.get(10)?,
            }))
        } else {
            Ok(None)
        }
    }

    pub fn count_blocking_tasks(&self, now: i64) -> SqlResult<usize> {
        let count: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM tasks
             WHERE status = 'active'
               AND priority = 'must'
               AND (effective_at IS NULL OR effective_at <= ?1)",
            params![now],
            |row| row.get(0),
        )?;
        Ok(count.max(0) as usize)
    }

    pub fn insert_task(
        &self,
        title: &str,
        priority: &str,
        weight: i64,
        created_at: i64,
        lock_at: i64,
        effective_at: Option<i64>,
    ) -> SqlResult<i64> {
        self.conn.execute(
            "INSERT INTO tasks (title, priority, weight, status, created_at, lock_at, effective_at)
             VALUES (?1, ?2, ?3, 'active', ?4, ?5, ?6)",
            params![title, priority, weight, created_at, lock_at, effective_at],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn update_task(
        &self,
        id: i64,
        title: &str,
        priority: &str,
        weight: i64,
    ) -> SqlResult<()> {
        self.conn.execute(
            "UPDATE tasks SET title = ?1, priority = ?2, weight = ?3 WHERE id = ?4",
            params![title, priority, weight, id],
        )?;
        Ok(())
    }

    pub fn mark_deleted(&self, id: i64) -> SqlResult<()> {
        self.conn.execute(
            "UPDATE tasks SET status = 'deleted' WHERE id = ?1",
            params![id],
        )?;
        Ok(())
    }

    pub fn complete_task_tx(
        &mut self,
        task_id: i64,
        proof_type: &str,
        text_note: Option<&str>,
        image_path: Option<&str>,
        earned_points: i64,
        now: i64,
    ) -> SqlResult<i64> {
        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT INTO verifications (task_id, proof_type, text_note, image_path, verified_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![task_id, proof_type, text_note, image_path, now],
        )?;
        tx.execute(
            "UPDATE tasks SET status = 'completed', completed_at = ?1, snoozed_until = NULL WHERE id = ?2",
            params![now, task_id],
        )?;
        let current: i64 = tx
            .query_row(
                "SELECT balance_after FROM point_ledger ORDER BY id DESC LIMIT 1",
                [],
                |row| row.get(0),
            )
            .unwrap_or(0);
        let new_balance = current + earned_points;
        tx.execute(
            "INSERT INTO point_ledger (delta, reason, task_id, balance_after, note, created_at)
             VALUES (?1, 'complete', ?2, ?3, ?4, ?5)",
            params![earned_points, task_id, new_balance, text_note, now],
        )?;
        tx.commit()?;
        Ok(new_balance)
    }

    pub fn skip_task_tx(
        &mut self,
        task_id: i64,
        cost_points: i64,
        new_status: &str,
        snoozed_until: Option<i64>,
        now: i64,
    ) -> SqlResult<i64> {
        let tx = self.conn.transaction()?;
        tx.execute(
            "UPDATE tasks SET status = ?1, snoozed_until = ?2 WHERE id = ?3",
            params![new_status, snoozed_until, task_id],
        )?;
        let current: i64 = tx
            .query_row(
                "SELECT balance_after FROM point_ledger ORDER BY id DESC LIMIT 1",
                [],
                |row| row.get(0),
            )
            .unwrap_or(0);
        let new_balance = current - cost_points;
        tx.execute(
            "INSERT INTO point_ledger (delta, reason, task_id, balance_after, note, created_at)
             VALUES (?1, 'skip', ?2, ?3, '临时豁免跳过', ?4)",
            params![-cost_points, task_id, new_balance, now],
        )?;
        tx.commit()?;
        Ok(new_balance)
    }

    pub fn void_task(&self, id: i64, reason: &str, now: i64) -> SqlResult<()> {
        self.conn.execute(
            "UPDATE tasks SET status = 'voided', void_reason = ?1, completed_at = ?2 WHERE id = ?3",
            params![reason, now, id],
        )?;
        Ok(())
    }

    pub fn log_interception(
        &self,
        process_name: &str,
        blocking_task_count: usize,
        access_denied: bool,
        now: i64,
    ) -> SqlResult<()> {
        self.conn.execute(
            "INSERT INTO interception_logs (process_name, blocking_task_count, access_denied, intercepted_at)
             VALUES (?1, ?2, ?3, ?4)",
            params![
                process_name,
                blocking_task_count as i64,
                if access_denied { 1 } else { 0 },
                now
            ],
        )?;
        Ok(())
    }

    pub fn count_interceptions_since(&self, since_ts: i64) -> SqlResult<i64> {
        self.conn.query_row(
            "SELECT COUNT(*) FROM interception_logs WHERE intercepted_at >= ?1",
            params![since_ts],
            |row| row.get(0),
        )
    }
}

/// Computes the next day-reset unix timestamp for a given local unix timestamp and reset hour (0..=23).
/// Example with reset_hour = 4:
/// - At 23:30 on Day D -> returns 04:00 on Day D+1.
/// - At 01:30 on Day D -> returns 04:00 on Day D.
pub fn next_reset_timestamp(now_ts: i64, reset_hour: u32) -> i64 {
    let local_now = Local
        .timestamp_opt(now_ts, 0)
        .single()
        .unwrap_or_else(Local::now);
    let reset_time =
        NaiveTime::from_hms_opt(reset_hour.min(23), 0, 0).expect("valid hour");
    let today_reset_naive = local_now.date_naive().and_time(reset_time);
    let today_reset = Local
        .from_local_datetime(&today_reset_naive)
        .earliest()
        .unwrap_or(local_now);
    if local_now < today_reset {
        today_reset.timestamp()
    } else {
        let tomorrow_naive = (local_now.date_naive() + Duration::days(1)).and_time(reset_time);
        Local
            .from_local_datetime(&tomorrow_naive)
            .earliest()
            .map(|dt| dt.timestamp())
            .unwrap_or(now_ts + 86400)
    }
}

/// Computes the start of the current logical day (most recent reset boundary <= now).
pub fn current_day_start_timestamp(now_ts: i64, reset_hour: u32) -> i64 {
    let local_now = Local
        .timestamp_opt(now_ts, 0)
        .single()
        .unwrap_or_else(Local::now);
    let reset_time =
        NaiveTime::from_hms_opt(reset_hour.min(23), 0, 0).expect("valid hour");
    let today_reset_naive = local_now.date_naive().and_time(reset_time);
    let today_reset = Local
        .from_local_datetime(&today_reset_naive)
        .earliest()
        .unwrap_or(local_now);
    if local_now >= today_reset {
        today_reset.timestamp()
    } else {
        let yesterday_naive = (local_now.date_naive() - Duration::days(1)).and_time(reset_time);
        Local
            .from_local_datetime(&yesterday_naive)
            .earliest()
            .map(|dt| dt.timestamp())
            .unwrap_or(now_ts - 86400)
    }
}
