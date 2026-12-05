export type Priority = "must" | "normal";

export type TaskStatus = "active" | "completed" | "skipped_today" | "voided" | "deleted";

export type ThemeMode = "dark" | "light";

export interface TaskView {
  id: number;
  title: string;
  priority: Priority;
  weight: number;
  status: TaskStatus;
  created_at: number;
  lock_at: number;
  effective_at: number | null;
  is_scheduled: boolean;
  snoozed_until: number | null;
  is_locked: boolean;
  grace_remaining_secs: number;
  skip_cost: number;
  can_skip: boolean;
  require_screenshot: boolean;
}

export interface ConfigSummary {
  disable_text_paste: boolean;
  emergency_void_hold_seconds: number;
  require_screenshot_min_weight: number;
  skip_cost_multiplier: number;
  min_text_length: number;
  day_reset_hour: number;
  hide_on_blur: boolean;
  theme: ThemeMode;
  always_on_top: boolean;
}

export interface AppSnapshot {
  points: number;
  tasks: TaskView[];
  blocking_count: number;
  is_unlocked: boolean;
  today_interceptions: number;
  config: ConfigSummary;
}

export interface InterceptionPayload {
  process_name: string;
  blocking_count: number;
  access_denied: boolean;
  intercepted_at: number;
}
