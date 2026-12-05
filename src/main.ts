import "./styles/minimal.css";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { api } from "./api";
import { parseQuickTaskInput } from "./parser";
import type { AppSnapshot, InterceptionPayload, Priority, TaskView } from "./types";

type ResizeDir =
  | "North"
  | "South"
  | "East"
  | "West"
  | "NorthEast"
  | "NorthWest"
  | "SouthEast"
  | "SouthWest";

type SchedulePreset = "none" | "today" | "tomorrow" | "custom";

interface UiState {
  snapshot: AppSnapshot | null;
  composerOpen: boolean;
  draftText: string;
  draftPriority: Priority;
  draftWeight: number;
  schedulePreset: SchedulePreset;
  customEffectiveAt: number | null; // unix seconds
  customPickerOpen: boolean;

  verifyingTaskId: number | null;
  verifyNote: string;
  verifyImage: string | null;
  verifyError: string | null;
  isSnipping: boolean;
  isSubmitting: boolean;

  voidingTaskId: number | null;
  voidReason: string;
  voidError: string | null;

  interception: InterceptionPayload | null;
  globalError: string | null;
}

const state: UiState = {
  snapshot: null,
  composerOpen: false,
  draftText: "",
  draftPriority: "must",
  draftWeight: 1,
  schedulePreset: "none",
  customEffectiveAt: null,
  customPickerOpen: false,

  verifyingTaskId: null,
  verifyNote: "",
  verifyImage: null,
  verifyError: null,
  isSnipping: false,
  isSubmitting: false,

  voidingTaskId: null,
  voidReason: "",
  voidError: null,

  interception: null,
  globalError: null,
};

let holdTimer: number | null = null;
let holdStartAt = 0;
let ticker: number | null = null;
let drawerAnimFresh = false;
let drawerCloseTimer: number | null = null;

// Persistent DOM refs (mounted once — zero flickering!)
let addTriggerEl: HTMLButtonElement;
let composerShellEl: HTMLDivElement;
let taskInputEl: HTMLInputElement;
let pointsBadgeEl: HTMLDivElement;
let priorityToggleEl: HTMLButtonElement;
let priorityLabelEl: HTMLSpanElement;
let weightBtns: HTMLButtonElement[] = [];
let chipTodayEl: HTMLButtonElement;
let chipTomorrowEl: HTMLButtonElement;
let chipClockEl: HTMLButtonElement;
let customTimeShellEl: HTMLDivElement;
let customTimePanelEl: HTMLDivElement;
let dtDateInputEl: HTMLInputElement;
let dtTimeInputEl: HTMLInputElement;
let bannerEl: HTMLDivElement;
let taskListEl: HTMLDivElement;
let pinBtnEl: HTMLButtonElement;

const CLOCK_SVG = `<svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="9"></circle><polyline points="12 7 12 12 15.5 14"></polyline></svg>`;

const TRASH_SVG = `<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><polyline points="3 6 5 6 21 6"></polyline><path d="M8 6V4a1 1 0 0 1 1-1h6a1 1 0 0 1 1 1v2"></path><path d="M19 6l-1 14a2 2 0 0 1-2 2H8a2 2 0 0 1-2-2L5 6"></path><line x1="10" y1="11" x2="10" y2="17"></line><line x1="14" y1="11" x2="14" y2="17"></line></svg>`;

const SKIP_SVG = `<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><polygon points="5 5 15 12 5 19 5 5"></polygon><line x1="19" y1="5" x2="19" y2="19"></line></svg>`;

const PIN_SVG = `<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M12 17v5"></path><path d="M9 10.76a2 2 0 0 1-1.11 1.79l-1.78.9A2 2 0 0 0 5 15.24V16a1 1 0 0 0 1 1h12a1 1 0 0 0 1-1v-.76a2 2 0 0 0-1.11-1.79l-1.78-.9A2 2 0 0 1 15 10.76V7a1 1 0 0 1 1-1 2 2 0 0 0 0-4H8a2 2 0 0 0 0 4 1 1 0 0 1 1 1z"></path></svg>`;

const NOTES_SVG = `<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round"><line x1="4" y1="7" x2="20" y2="7"></line><line x1="4" y1="12" x2="20" y2="12"></line><line x1="4" y1="17" x2="14" y2="17"></line></svg>`;

const CAMERA_SVG = `<svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="5" width="18" height="14" rx="2"></rect><circle cx="12" cy="12" r="3"></circle></svg>`;

function escapeHtml(text: string): string {
  return text
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;");
}

function pad2(n: number): string {
  return String(n).padStart(2, "0");
}

function applyTheme(theme: "dark" | "light"): void {
  document.documentElement.setAttribute("data-theme", theme);
}

function syncBusyOverlay(): void {
  const busy =
    state.verifyingTaskId !== null || state.voidingTaskId !== null || state.isSnipping;
  void api.setBusyOverlay(busy);
}

function toDateInputValue(d: Date): string {
  return `${d.getFullYear()}-${pad2(d.getMonth() + 1)}-${pad2(d.getDate())}`;
}

function toTimeInputValue(d: Date): string {
  return `${pad2(d.getHours())}:${pad2(d.getMinutes())}`;
}

function computeTomorrowResetTs(): number {
  const resetHour = state.snapshot?.config.day_reset_hour ?? 4;
  const now = new Date();
  const target = new Date(now.getFullYear(), now.getMonth(), now.getDate() + 1, resetHour, 0, 0);
  return Math.floor(target.getTime() / 1000);
}

function resolveDraftEffectiveAt(): number | null {
  if (state.schedulePreset === "none") return null;
  if (state.schedulePreset === "today") return Math.floor(Date.now() / 1000);
  if (state.schedulePreset === "tomorrow") return computeTomorrowResetTs();
  return state.customEffectiveAt;
}

function formatEffectiveLabel(ts: number, isScheduled: boolean): string {
  const d = new Date(ts * 1000);
  const now = new Date();
  const sameDay = (a: Date, b: Date) =>
    a.getFullYear() === b.getFullYear() &&
    a.getMonth() === b.getMonth() &&
    a.getDate() === b.getDate();

  const tomorrow = new Date(now.getFullYear(), now.getMonth(), now.getDate() + 1);
  const resetHour = state.snapshot?.config.day_reset_hour ?? 4;
  const isDefaultMorning = d.getHours() === resetHour && d.getMinutes() === 0;
  const timeStr = `${pad2(d.getHours())}:${pad2(d.getMinutes())}`;

  let base: string;
  if (sameDay(d, now)) {
    base = isScheduled ? `今天 ${timeStr}` : "今天";
  } else if (sameDay(d, tomorrow)) {
    base = isDefaultMorning ? "明天" : `明天 ${timeStr}`;
  } else {
    base = `${d.getMonth() + 1}月${d.getDate()}日 ${timeStr}`;
  }

  return isScheduled ? `${base} 生效` : base;
}

function mountShell(): void {
  const appEl = document.getElementById("app") as HTMLDivElement;
  appEl.innerHTML = `
    <div class="card">
      <div class="window-bar">
        <div class="drag-area" data-tauri-drag-region>
          <div id="points-badge" class="points-badge" data-tauri-drag-region title="当前自律积分">✦ 0</div>
        </div>
        <div class="win-controls">
          <button id="btn-pin" class="win-btn win-btn-pin" type="button" title="窗口置顶" aria-label="窗口置顶">${PIN_SVG}</button>
          <button id="btn-minimize" class="win-btn" type="button" title="最小化" aria-label="最小化">
            <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round">
              <line x1="5" y1="12" x2="19" y2="12"></line>
            </svg>
          </button>
          <button id="btn-close" class="win-btn close" type="button" title="隐藏到托盘" aria-label="关闭">
            <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round">
              <line x1="6" y1="6" x2="18" y2="18"></line>
              <line x1="18" y1="6" x2="6" y2="18"></line>
            </svg>
          </button>
        </div>
      </div>

      <div class="add-trigger-wrap">
        <button id="add-trigger" class="add-trigger" type="button">
          <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round">
            <path d="M21 11.5A9 9 0 1 0 11.5 21"></path>
            <polyline points="8.5 12 11 14.5 16.5 9"></polyline>
            <line x1="18" y1="15" x2="18" y2="21"></line>
            <line x1="15" y1="18" x2="21" y2="18"></line>
          </svg>
          <span>添加任务</span>
        </button>
      </div>

      <div id="composer-shell" class="composer-shell">
        <div class="composer-inner">
          <div id="composer" class="composer">
            <div class="composer-circle"></div>
            <div class="composer-body">
              <input
                id="task-input"
                class="task-input"
                type="text"
                placeholder="标题"
                autocomplete="off"
              />
              <div class="composer-meta-row">
                <button id="priority-toggle" class="priority-toggle is-must" type="button">
                  <span class="priority-dot"></span>
                  <span id="priority-label">必做</span>
                </button>
                <div class="weight-group">
                  <span class="weight-label">权重</span>
                  <button class="weight-pill active" data-weight="1" type="button">1</button>
                  <button class="weight-pill" data-weight="2" type="button">2</button>
                  <button class="weight-pill" data-weight="3" type="button">3</button>
                  <button class="weight-pill" data-weight="5" type="button">5</button>
                </div>
              </div>
              <div class="composer-time-row">
                <button id="chip-today" class="time-chip" type="button">今天</button>
                <button id="chip-tomorrow" class="time-chip" type="button">明天</button>
                <button id="chip-clock" class="time-chip icon-only" type="button" title="指定生效时间">${CLOCK_SVG}</button>
              </div>
              <div id="custom-time-shell" class="custom-time-shell">
                <div class="custom-time-inner">
                  <div id="custom-time-panel" class="custom-time-panel">
                    <div class="dt-inputs">
                      <input id="dt-date" class="dt-input" type="date" />
                      <input id="dt-time" class="dt-input" type="time" />
                    </div>
                    <div class="dt-presets">
                      <div class="dt-preset-group">
                        <button class="dt-preset" data-preset="1h" type="button">1小时后</button>
                        <button class="dt-preset" data-preset="20:00" type="button">今晚 20:00</button>
                        <button class="dt-preset" data-preset="09:00" type="button">明早 09:00</button>
                      </div>
                      <button id="dt-apply" class="dt-apply" type="button">确定</button>
                    </div>
                  </div>
                </div>
              </div>
            </div>
          </div>
        </div>
      </div>

      <div id="banner" class="banner hidden"></div>
      <div id="task-list" class="task-list"></div>
    </div>
    <div class="resize-handle resize-n" data-resize="North"></div>
    <div class="resize-handle resize-s" data-resize="South"></div>
    <div class="resize-handle resize-w" data-resize="West"></div>
    <div class="resize-handle resize-e" data-resize="East"></div>
    <div class="resize-handle resize-nw" data-resize="NorthWest"></div>
    <div class="resize-handle resize-ne" data-resize="NorthEast"></div>
    <div class="resize-handle resize-sw" data-resize="SouthWest"></div>
    <div class="resize-handle resize-se" data-resize="SouthEast"></div>
  `;

  addTriggerEl = document.getElementById("add-trigger") as HTMLButtonElement;
  composerShellEl = document.getElementById("composer-shell") as HTMLDivElement;
  taskInputEl = document.getElementById("task-input") as HTMLInputElement;
  pointsBadgeEl = document.getElementById("points-badge") as HTMLDivElement;
  priorityToggleEl = document.getElementById("priority-toggle") as HTMLButtonElement;
  priorityLabelEl = document.getElementById("priority-label") as HTMLSpanElement;
  weightBtns = Array.from(document.querySelectorAll<HTMLButtonElement>(".weight-pill"));
  chipTodayEl = document.getElementById("chip-today") as HTMLButtonElement;
  chipTomorrowEl = document.getElementById("chip-tomorrow") as HTMLButtonElement;
  chipClockEl = document.getElementById("chip-clock") as HTMLButtonElement;
  customTimeShellEl = document.getElementById("custom-time-shell") as HTMLDivElement;
  customTimePanelEl = document.getElementById("custom-time-panel") as HTMLDivElement;
  dtDateInputEl = document.getElementById("dt-date") as HTMLInputElement;
  dtTimeInputEl = document.getElementById("dt-time") as HTMLInputElement;
  bannerEl = document.getElementById("banner") as HTMLDivElement;
  taskListEl = document.getElementById("task-list") as HTMLDivElement;
  pinBtnEl = document.getElementById("btn-pin") as HTMLButtonElement;

  bindShellEvents();
}

function updateComposerUI(): void {
  composerShellEl.classList.toggle("open", state.composerOpen);

  const parsed = parseQuickTaskInput(
    state.draftText,
    state.draftPriority,
    state.draftWeight
  );
  priorityToggleEl.classList.toggle("is-must", parsed.priority === "must");
  priorityLabelEl.textContent = parsed.priority === "must" ? "必做" : "普通";

  for (const btn of weightBtns) {
    btn.classList.toggle("active", Number(btn.dataset.weight) === parsed.weight);
  }

  chipTodayEl.classList.toggle("active", state.schedulePreset === "today");
  chipTomorrowEl.classList.toggle("active", state.schedulePreset === "tomorrow");

  if (state.schedulePreset === "custom" && state.customEffectiveAt !== null) {
    chipClockEl.classList.remove("icon-only");
    chipClockEl.classList.add("active");
    const label = formatEffectiveLabel(state.customEffectiveAt, true).replace(/ 生效$/, "");
    chipClockEl.innerHTML = `${CLOCK_SVG}<span>${escapeHtml(label)}</span><span class="chip-clear" data-clear-custom="1">×</span>`;
  } else {
    chipClockEl.classList.add("icon-only");
    chipClockEl.classList.toggle("active", state.customPickerOpen);
    chipClockEl.innerHTML = CLOCK_SVG;
  }

  customTimeShellEl.classList.toggle("open", state.customPickerOpen);
}

function openComposer(): void {
  state.composerOpen = true;
  updateComposerUI();
  taskInputEl.focus({ preventScroll: true });
}

function closeComposer(): void {
  state.composerOpen = false;
  state.customPickerOpen = false;
  state.draftText = "";
  taskInputEl.value = "";
  state.schedulePreset = "none";
  state.customEffectiveAt = null;
  updateComposerUI();
}

function openCustomTimePicker(): void {
  const base = state.customEffectiveAt
    ? new Date(state.customEffectiveAt * 1000)
    : new Date(Date.now() + 3600 * 1000);
  if (!state.customEffectiveAt) {
    base.setMinutes(0, 0, 0);
  }
  dtDateInputEl.value = toDateInputValue(base);
  dtTimeInputEl.value = toTimeInputValue(base);
  state.customPickerOpen = !state.customPickerOpen;
  updateComposerUI();
}

function applyCustomDateTime(): void {
  if (!dtDateInputEl.value || !dtTimeInputEl.value) return;
  const combined = new Date(`${dtDateInputEl.value}T${dtTimeInputEl.value}:00`);
  if (Number.isNaN(combined.getTime())) return;
  state.customEffectiveAt = Math.floor(combined.getTime() / 1000);
  state.schedulePreset = "custom";
  state.customPickerOpen = false;
  updateComposerUI();
  taskInputEl.focus({ preventScroll: true });
}

function updateToolbarUI(): void {
  const theme = state.snapshot?.config.theme ?? "light";
  const pinned = state.snapshot?.config.always_on_top ?? false;
  applyTheme(theme);

  pinBtnEl.classList.toggle("active", pinned);
  pinBtnEl.title = pinned ? "取消置顶" : "窗口置顶";
}

function updateBannerUI(): void {
  if (state.globalError) {
    bannerEl.className = "banner error";
    bannerEl.textContent = state.globalError;
    return;
  }
  if (state.interception && state.snapshot && !state.snapshot.is_unlocked) {
    bannerEl.className = "banner intercept";
    bannerEl.textContent = state.interception.access_denied
      ? `拦截 ${state.interception.process_name} 权限不足 · 请运行提权自启脚本`
      : `已拦截 ${state.interception.process_name} · 剩余 ${state.snapshot.blocking_count} 项必做`;
    return;
  }
  bannerEl.className = "banner hidden";
  bannerEl.textContent = "";
}

function renderVerifyDrawer(task: TaskView): string {
  const reqShot = task.require_screenshot;
  const placeholder = reqShot
    ? "成果说明（需附截图）"
    : "完成说明（或 Ctrl+V 贴图）";

  const proofChip = state.verifyImage
    ? `<span class="inline-chip attached">
         <img class="chip-thumb" src="${state.verifyImage}" alt="凭证" />
         <span>已附截图</span>
         <button class="chip-x" data-action="clear-img" type="button" aria-label="清除截图">×</button>
       </span>`
    : `<button class="inline-chip" data-action="snip" type="button" ${state.isSnipping ? "disabled" : ""}>
         ${CAMERA_SVG}
         <span>${state.isSnipping ? "截屏中..." : "截屏"}</span>
       </button>`;

  const openClass = drawerAnimFresh ? "" : "open";

  return `
    <div class="expand-shell ${openClass}" data-expand-shell="1">
      <div class="expand-inner">
        <div class="inline-expand" data-drawer="verify">
          <div class="inline-note-row">
            <span class="inline-note-icon">${NOTES_SVG}</span>
            <input
              id="verify-note-input"
              class="inline-note-input"
              type="text"
              placeholder="${placeholder}"
              value="${escapeHtml(state.verifyNote)}"
              autocomplete="off"
            />
          </div>
          <div class="inline-action-row">
            <div class="inline-chip-slot">${proofChip}</div>
            <div class="drawer-btns">
              <button class="btn-ghost" data-action="cancel-drawer" type="button">取消</button>
              <button class="btn-confirm" data-action="submit-verify" data-id="${task.id}" type="button" ${state.isSubmitting ? "disabled" : ""}>完成 +${task.weight}✦</button>
            </div>
          </div>
          ${state.verifyError ? `<div class="inline-err">${escapeHtml(state.verifyError)}</div>` : `<div class="inline-err empty"></div>`}
        </div>
      </div>
    </div>
  `;
}

function renderVoidDrawer(task: TaskView): string {
  const holdSecs = state.snapshot?.config.emergency_void_hold_seconds ?? 5;
  const openClass = drawerAnimFresh ? "" : "open";
  return `
    <div class="expand-shell ${openClass}" data-expand-shell="1">
      <div class="expand-inner">
        <div class="inline-expand danger" data-drawer="void">
          <div class="inline-note-row">
            <span class="inline-note-icon">${NOTES_SVG}</span>
            <input
              id="void-reason-input"
              class="inline-note-input"
              type="text"
              placeholder="紧急作废原因（至少 4 字，无积分）"
              value="${escapeHtml(state.voidReason)}"
              autocomplete="off"
            />
          </div>
          <div class="inline-action-row">
            <span class="inline-err-inline">${state.voidError ? escapeHtml(state.voidError) : ""}</span>
            <div class="drawer-btns">
              <button class="btn-ghost" data-action="cancel-drawer" type="button">取消</button>
              <button class="btn-hold-void" id="hold-void-btn" data-id="${task.id}" type="button">
                <div class="hold-fill" id="hold-void-fill"></div>
                <span>长按 ${holdSecs}s</span>
              </button>
            </div>
          </div>
        </div>
      </div>
    </div>
  `;
}

function renderTaskRow(task: TaskView): string {
  const isMust = task.priority === "must";
  const isSkipped = task.status === "skipped_today";
  const isScheduled = task.is_scheduled;
  const isVerifying = state.verifyingTaskId === task.id;
  const isVoiding = state.voidingTaskId === task.id;
  const canFreeDelete = !isSkipped && (!isMust || !task.is_locked);

  const subParts: string[] = [];
  if (isSkipped) {
    const resetHour = pad2(state.snapshot?.config.day_reset_hour ?? 4);
    subParts.push(
      `<span class="schedule-chip muted">${CLOCK_SVG}<span>今日豁免 · ${resetHour}:00 恢复</span></span>`
    );
  } else if (task.effective_at !== null) {
    const label = formatEffectiveLabel(task.effective_at, isScheduled);
    subParts.push(
      `<span class="schedule-chip">${CLOCK_SVG}<span>${escapeHtml(label)}</span></span>`
    );
  }

  if (!isSkipped && isMust && !task.is_locked && task.grace_remaining_secs > 0) {
    subParts.push(
      `<span class="task-meta" data-grace-id="${task.id}">${task.grace_remaining_secs}s 后锁定</span>`
    );
  }

  let hoverActions = "";
  if (!isSkipped && isMust && !isScheduled) {
    const skipTitle = task.can_skip
      ? `今日豁免（-${task.skip_cost}✦）`
      : `积分不足 · 今日豁免需 ${task.skip_cost}✦`;
    hoverActions += `<button class="hover-action skip-btn" data-action="skip" data-id="${task.id}" type="button" title="${skipTitle}" aria-label="跳过任务" ${task.can_skip ? "" : "disabled"}>${SKIP_SVG}</button>`;
  }
  if (canFreeDelete) {
    hoverActions += `<button class="hover-action del-btn" data-action="delete" data-id="${task.id}" type="button" title="删除" aria-label="删除">${TRASH_SVG}</button>`;
  }

  const isExpanded = isVerifying || isVoiding;

  const rowClass = [
    "task-row",
    isMust ? "must" : "normal",
    isSkipped ? "skipped" : "",
    isScheduled ? "scheduled" : "",
  ]
    .filter(Boolean)
    .join(" ");

  return `
    <div class="task-wrap ${isExpanded ? "expanded" : ""}" data-task-id="${task.id}">
      <div class="${rowClass}" data-row-id="${task.id}" title="${isMust && task.is_locked && !isSkipped ? "已锁定 · 右键可紧急作废" : ""}">
        <button class="check-btn ${isVerifying ? "open" : ""}" data-action="toggle-verify" data-id="${task.id}" type="button" aria-label="验收完成"></button>
        <div class="task-main">
          <div class="task-title">${escapeHtml(task.title)}</div>
          ${!isExpanded && subParts.length > 0 ? `<div class="task-subrow">${subParts.join("")}</div>` : ""}
        </div>
        <div class="task-actions ${hoverActions && !isExpanded ? "has-hover" : ""}">
          <div class="task-badges">
            <span class="weight-tag">✦ ${task.weight}</span>
          </div>
          ${hoverActions && !isExpanded ? `<div class="hover-actions-group">${hoverActions}</div>` : ""}
        </div>
      </div>
      ${isVerifying ? renderVerifyDrawer(task) : ""}
      ${isVoiding ? renderVoidDrawer(task) : ""}
    </div>
  `;
}

function renderTaskList(): void {
  const snap = state.snapshot;
  const activeEl = document.activeElement as HTMLInputElement | null;
  const preserveDrawerInput =
    activeEl?.id === "verify-note-input" || activeEl?.id === "void-reason-input";
  const activeId = preserveDrawerInput ? activeEl.id : null;
  const selStart = preserveDrawerInput ? activeEl.selectionStart : null;
  const selEnd = preserveDrawerInput ? activeEl.selectionEnd : null;

  if (!snap || snap.tasks.length === 0) {
    taskListEl.innerHTML = `<div class="empty-state">暂无任务</div>`;
    return;
  }

  taskListEl.innerHTML = snap.tasks.map(renderTaskRow).join("");
  bindTaskListEvents();

  if (drawerAnimFresh) {
    drawerAnimFresh = false;
    const shell = taskListEl.querySelector<HTMLElement>("[data-expand-shell='1']");
    if (shell) {
      // Force initial 0fr layout frame, then transition smoothly to 1fr
      void shell.offsetHeight;
      requestAnimationFrame(() => {
        shell.classList.add("open");
      });
    }
  }

  if (activeId) {
    const restored = document.getElementById(activeId) as HTMLInputElement | null;
    if (restored) {
      restored.focus({ preventScroll: true });
      if (selStart !== null && selEnd !== null) {
        restored.setSelectionRange(selStart, selEnd);
      }
    }
  }
}

function applySnapshot(next: AppSnapshot): void {
  const prevPoints = state.snapshot?.points;
  state.snapshot = next;

  pointsBadgeEl.textContent = `✦ ${next.points}`;
  if (prevPoints !== undefined && next.points !== prevPoints) {
    const cls = next.points > prevPoints ? "pulse-gain" : "pulse-spend";
    pointsBadgeEl.classList.remove("pulse-gain", "pulse-spend");
    pointsBadgeEl.classList.add(cls);
    window.setTimeout(() => pointsBadgeEl.classList.remove(cls), 500);
  }

  if (next.is_unlocked) {
    state.interception = null;
  }

  updateToolbarUI();
  updateBannerUI();
  renderTaskList();
}

function showGlobalError(msg: string): void {
  state.globalError = msg;
  updateBannerUI();
  window.setTimeout(() => {
    if (state.globalError === msg) {
      state.globalError = null;
      updateBannerUI();
    }
  }, 4000);
}

function animateCloseTaskDrawer(onDone?: () => void): void {
  if (drawerCloseTimer !== null) {
    clearTimeout(drawerCloseTimer);
    drawerCloseTimer = null;
  }
  const shell = taskListEl.querySelector<HTMLElement>("[data-expand-shell='1']");
  const wrap = shell?.closest<HTMLElement>(".task-wrap");

  const finalize = () => {
    stopHoldVoid();
    state.verifyingTaskId = null;
    state.verifyNote = "";
    state.verifyImage = null;
    state.verifyError = null;
    state.voidingTaskId = null;
    state.voidReason = "";
    state.voidError = null;
    syncBusyOverlay();
    renderTaskList();
    onDone?.();
  };

  if (shell) {
    shell.classList.remove("open");
    wrap?.classList.remove("expanded");
    drawerCloseTimer = window.setTimeout(() => {
      drawerCloseTimer = null;
      finalize();
    }, 190);
  } else {
    finalize();
  }
}

function openVerifyDrawer(taskId: number): void {
  if (drawerCloseTimer !== null) {
    clearTimeout(drawerCloseTimer);
    drawerCloseTimer = null;
  }
  stopHoldVoid();

  if (state.verifyingTaskId === taskId) {
    animateCloseTaskDrawer();
    return;
  }

  state.voidingTaskId = null;
  state.voidReason = "";
  state.voidError = null;
  state.verifyingTaskId = taskId;
  state.verifyNote = "";
  state.verifyImage = null;
  state.verifyError = null;
  drawerAnimFresh = true;
  syncBusyOverlay();
  renderTaskList();

  const el = document.getElementById("verify-note-input") as HTMLInputElement | null;
  el?.focus({ preventScroll: true });
}

function openVoidDrawer(taskId: number): void {
  if (drawerCloseTimer !== null) {
    clearTimeout(drawerCloseTimer);
    drawerCloseTimer = null;
  }

  if (state.voidingTaskId === taskId) {
    animateCloseTaskDrawer();
    return;
  }

  state.verifyingTaskId = null;
  state.verifyNote = "";
  state.verifyImage = null;
  state.verifyError = null;
  state.voidingTaskId = taskId;
  state.voidReason = "";
  state.voidError = null;
  drawerAnimFresh = true;
  syncBusyOverlay();
  renderTaskList();

  const el = document.getElementById("void-reason-input") as HTMLInputElement | null;
  el?.focus({ preventScroll: true });
}

function closeAllDrawers(): boolean {
  if (state.customPickerOpen) {
    state.customPickerOpen = false;
    updateComposerUI();
    return true;
  }
  if (state.composerOpen) {
    closeComposer();
    return true;
  }
  if (state.verifyingTaskId !== null || state.voidingTaskId !== null) {
    animateCloseTaskDrawer();
    return true;
  }
  return false;
}

async function handleCreateTask(): Promise<void> {
  const parsed = parseQuickTaskInput(
    state.draftText,
    state.draftPriority,
    state.draftWeight
  );
  if (!parsed.title) return;

  const effectiveAt = resolveDraftEffectiveAt();

  try {
    const snap = await api.createTask(
      parsed.title,
      parsed.priority,
      parsed.weight,
      effectiveAt
    );
    state.draftText = "";
    taskInputEl.value = "";
    state.schedulePreset = "none";
    state.customEffectiveAt = null;
    state.customPickerOpen = false;
    state.globalError = null;
    updateComposerUI();
    applySnapshot(snap);
    taskInputEl.focus();
  } catch (err) {
    showGlobalError(String(err));
  }
}

async function handleSubmitVerification(task: TaskView): Promise<void> {
  if (state.isSubmitting) return;
  state.isSubmitting = true;
  state.verifyError = null;
  renderTaskList();

  try {
    const snap = await api.completeTask(
      task.id,
      state.verifyNote.trim() || null,
      state.verifyImage
    );
    state.verifyingTaskId = null;
    state.verifyNote = "";
    state.verifyImage = null;
    state.verifyError = null;
    state.isSubmitting = false;
    syncBusyOverlay();
    applySnapshot(snap);
  } catch (err) {
    state.isSubmitting = false;
    state.verifyError = String(err);
    renderTaskList();
  }
}

async function handleSkipTask(task: TaskView): Promise<void> {
  try {
    const snap = await api.skipTask(task.id);
    applySnapshot(snap);
  } catch (err) {
    showGlobalError(String(err));
  }
}

async function handleDeleteTask(task: TaskView): Promise<void> {
  try {
    const snap = await api.deleteTask(task.id);
    applySnapshot(snap);
  } catch (err) {
    showGlobalError(String(err));
  }
}

async function handleSnip(): Promise<void> {
  if (state.isSnipping) return;
  state.isSnipping = true;
  state.verifyError = null;
  syncBusyOverlay();
  renderTaskList();

  try {
    const dataUrl = await api.triggerScreenSnip();
    if (dataUrl) {
      state.verifyImage = dataUrl;
    } else {
      state.verifyError = "未检测到新截图，也可截图后 Ctrl+V 粘贴";
    }
  } catch (err) {
    state.verifyError = String(err);
  } finally {
    state.isSnipping = false;
    syncBusyOverlay();
    renderTaskList();
  }
}

function startHoldVoid(taskId: number): void {
  const holdSecs = state.snapshot?.config.emergency_void_hold_seconds ?? 5;
  if (state.voidReason.trim().length < 4) {
    state.voidError = "请先填写至少 4 字的原因";
    renderTaskList();
    return;
  }
  stopHoldVoid();
  holdStartAt = performance.now();
  const durationMs = holdSecs * 1000;

  holdTimer = window.setInterval(() => {
    const elapsed = performance.now() - holdStartAt;
    const pct = Math.min(100, (elapsed / durationMs) * 100);
    const fill = document.getElementById("hold-void-fill");
    if (fill) fill.style.width = `${pct}%`;
    if (elapsed >= durationMs) {
      stopHoldVoid();
      void executeEmergencyVoid(taskId);
    }
  }, 50);
}

function stopHoldVoid(): void {
  if (holdTimer !== null) {
    clearInterval(holdTimer);
    holdTimer = null;
  }
  const fill = document.getElementById("hold-void-fill");
  if (fill) fill.style.width = "0%";
}

async function executeEmergencyVoid(taskId: number): Promise<void> {
  try {
    const snap = await api.emergencyVoidTask(taskId, state.voidReason.trim());
    state.voidingTaskId = null;
    state.voidReason = "";
    state.voidError = null;
    syncBusyOverlay();
    applySnapshot(snap);
  } catch (err) {
    state.voidError = String(err);
    renderTaskList();
  }
}

function extractImageFromClipboard(e: ClipboardEvent): boolean {
  const items = e.clipboardData?.items;
  if (!items) return false;
  for (const item of Array.from(items)) {
    if (item.type.startsWith("image/")) {
      const file = item.getAsFile();
      if (!file) continue;
      e.preventDefault();
      const reader = new FileReader();
      reader.onload = () => {
        if (typeof reader.result === "string") {
          state.verifyImage = reader.result;
          state.verifyError = null;
          renderTaskList();
        }
      };
      reader.readAsDataURL(file);
      return true;
    }
  }
  return false;
}

function bindShellEvents(): void {
  document.getElementById("btn-minimize")?.addEventListener("click", () => {
    void api.minimizeWindow();
  });
  document.getElementById("btn-close")?.addEventListener("click", () => {
    void api.hideWindow();
  });

  pinBtnEl.addEventListener("click", async () => {
    const current = state.snapshot?.config.always_on_top ?? false;
    try {
      const snap = await api.updatePreferences({ alwaysOnTop: !current });
      applySnapshot(snap);
    } catch (err) {
      showGlobalError(String(err));
    }
  });

  addTriggerEl.addEventListener("click", () => {
    if (state.composerOpen && !state.draftText.trim()) {
      closeComposer();
    } else {
      openComposer();
    }
  });

  taskInputEl.addEventListener("input", () => {
    state.draftText = taskInputEl.value;
    updateComposerUI();
  });
  taskInputEl.addEventListener("keydown", (e) => {
    if (e.key === "Enter" && !e.isComposing) {
      e.preventDefault();
      void handleCreateTask();
    }
  });

  priorityToggleEl.addEventListener("mousedown", (e) => {
    e.preventDefault();
    state.draftPriority = state.draftPriority === "must" ? "normal" : "must";
    updateComposerUI();
  });

  for (const btn of weightBtns) {
    btn.addEventListener("mousedown", (e) => {
      e.preventDefault();
      state.draftWeight = Number(btn.dataset.weight);
      updateComposerUI();
    });
  }

  chipTodayEl.addEventListener("click", () => {
    state.schedulePreset = state.schedulePreset === "today" ? "none" : "today";
    state.customPickerOpen = false;
    updateComposerUI();
    taskInputEl.focus({ preventScroll: true });
  });

  chipTomorrowEl.addEventListener("click", () => {
    state.schedulePreset = state.schedulePreset === "tomorrow" ? "none" : "tomorrow";
    state.customPickerOpen = false;
    updateComposerUI();
    taskInputEl.focus({ preventScroll: true });
  });

  chipClockEl.addEventListener("click", (e) => {
    const target = e.target as HTMLElement;
    if (target.dataset.clearCustom === "1") {
      e.stopPropagation();
      state.schedulePreset = "none";
      state.customEffectiveAt = null;
      state.customPickerOpen = false;
      updateComposerUI();
      return;
    }
    openCustomTimePicker();
  });

  document.getElementById("dt-apply")?.addEventListener("click", () => {
    applyCustomDateTime();
  });

  customTimePanelEl.querySelectorAll<HTMLButtonElement>("[data-preset]").forEach((btn) => {
    btn.addEventListener("click", () => {
      const now = new Date();
      let target: Date;
      if (btn.dataset.preset === "1h") {
        target = new Date(now.getTime() + 3600 * 1000);
      } else if (btn.dataset.preset === "20:00") {
        target = new Date(now.getFullYear(), now.getMonth(), now.getDate(), 20, 0, 0);
        if (target.getTime() <= now.getTime()) {
          target.setDate(target.getDate() + 1);
        }
      } else {
        target = new Date(now.getFullYear(), now.getMonth(), now.getDate() + 1, 9, 0, 0);
      }
      dtDateInputEl.value = toDateInputValue(target);
      dtTimeInputEl.value = toTimeInputValue(target);
      applyCustomDateTime();
    });
  });

  document.querySelectorAll<HTMLElement>("[data-resize]").forEach((handle) => {
    handle.addEventListener("mousedown", (e) => {
      if (e.button !== 0) return;
      e.preventDefault();
      const dir = handle.dataset.resize as ResizeDir;
      void getCurrentWindow().startResizeDragging(dir);
    });
  });
}

function bindTaskListEvents(): void {
  taskListEl.querySelectorAll<HTMLElement>("[data-action]").forEach((el) => {
    el.addEventListener("click", (e) => {
      e.stopPropagation();
      const action = el.dataset.action;
      const id = Number(el.dataset.id);
      const task = state.snapshot?.tasks.find((t) => t.id === id);

      if (action === "toggle-verify" && task) {
        openVerifyDrawer(task.id);
      } else if (action === "skip" && task) {
        void handleSkipTask(task);
      } else if (action === "delete" && task) {
        void handleDeleteTask(task);
      } else if (action === "cancel-drawer") {
        closeAllDrawers();
      } else if (action === "submit-verify" && task) {
        void handleSubmitVerification(task);
      } else if (action === "snip") {
        void handleSnip();
      } else if (action === "clear-img") {
        state.verifyImage = null;
        renderTaskList();
      }
    });
  });

  taskListEl.querySelectorAll<HTMLElement>("[data-row-id]").forEach((row) => {
    row.addEventListener("contextmenu", (e) => {
      e.preventDefault();
      const id = Number(row.dataset.rowId);
      const task = state.snapshot?.tasks.find((t) => t.id === id);
      if (task && task.priority === "must" && task.is_locked && task.status === "active") {
        openVoidDrawer(task.id);
      }
    });
  });

  const verifyInput = document.getElementById("verify-note-input") as HTMLInputElement | null;
  verifyInput?.addEventListener("input", () => {
    state.verifyNote = verifyInput.value;
  });
  verifyInput?.addEventListener("paste", (e) => {
    if (extractImageFromClipboard(e)) return;
    if (state.snapshot?.config.disable_text_paste ?? true) {
      e.preventDefault();
      state.verifyError = "禁止文本粘贴，请手动输入";
      verifyInput.classList.add("shake");
      window.setTimeout(() => verifyInput.classList.remove("shake"), 250);
      const errEl = taskListEl.querySelector(".inline-err");
      if (errEl) {
        errEl.textContent = state.verifyError;
        errEl.classList.remove("empty");
      }
    }
  });
  verifyInput?.addEventListener("keydown", (e) => {
    if (e.key === "Enter" && !e.isComposing && state.verifyingTaskId !== null) {
      e.preventDefault();
      const task = state.snapshot?.tasks.find((t) => t.id === state.verifyingTaskId);
      if (task) void handleSubmitVerification(task);
    }
  });

  const voidInput = document.getElementById("void-reason-input") as HTMLInputElement | null;
  voidInput?.addEventListener("input", () => {
    state.voidReason = voidInput.value;
  });
  const holdBtn = document.getElementById("hold-void-btn");
  if (holdBtn) {
    const id = Number(holdBtn.dataset.id);
    holdBtn.addEventListener("mousedown", () => startHoldVoid(id));
    holdBtn.addEventListener("mouseup", stopHoldVoid);
    holdBtn.addEventListener("mouseleave", stopHoldVoid);
  }
}

window.addEventListener("paste", (e) => {
  if (state.verifyingTaskId === null) return;
  extractImageFromClipboard(e);
});

window.addEventListener("keydown", (e) => {
  if (e.key === "Escape") {
    e.preventDefault();
    if (!closeAllDrawers()) {
      void api.hideWindow();
    }
  }
});

document.addEventListener("mousedown", (e) => {
  const target = e.target as HTMLElement;
  if (
    state.composerOpen &&
    !target.closest("#composer") &&
    !target.closest("#add-trigger") &&
    !state.draftText.trim()
  ) {
    closeComposer();
  }
});

async function refreshSnapshot(): Promise<void> {
  try {
    const snap = await api.getSnapshot();
    applySnapshot(snap);
  } catch (err) {
    showGlobalError(String(err));
  }
}

/**
 * Updates grace countdowns IN-PLACE without DOM teardown, and automatically refreshes
 * when a grace period expires OR a scheduled task reaches its effective_at time.
 */
function tickInPlace(): void {
  const snap = state.snapshot;
  if (!snap) return;
  const nowSec = Math.floor(Date.now() / 1000);
  let needRefresh = false;

  for (const task of snap.tasks) {
    if (task.status === "active" && task.priority === "must" && !task.is_locked) {
      if (task.grace_remaining_secs > 1) {
        task.grace_remaining_secs -= 1;
        const metaEl = taskListEl.querySelector<HTMLElement>(`[data-grace-id="${task.id}"]`);
        if (metaEl) {
          metaEl.textContent = `${task.grace_remaining_secs}s 后锁定`;
        }
      } else {
        task.grace_remaining_secs = 0;
        needRefresh = true;
      }
    }
    if (task.is_scheduled && task.effective_at !== null && task.effective_at <= nowSec) {
      needRefresh = true;
    }
  }

  if (needRefresh && state.verifyingTaskId === null && state.voidingTaskId === null) {
    void refreshSnapshot();
  }
}

async function bootstrap(): Promise<void> {
  mountShell();
  await refreshSnapshot();

  await api.onGameIntercepted((payload) => {
    state.interception = payload;
    updateBannerUI();
    void refreshSnapshot();
  });

  await api.onWindowActivated(() => {
    void refreshSnapshot();
  });

  await api.onStateRefresh(() => {
    void refreshSnapshot();
  });

  ticker = window.setInterval(tickInPlace, 1000);
}

window.addEventListener("beforeunload", () => {
  if (ticker !== null) clearInterval(ticker);
  stopHoldVoid();
});

if (import.meta.hot) {
  import.meta.hot.accept(() => {
    window.location.reload();
  });
}

void bootstrap();
