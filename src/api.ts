import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { AppSnapshot, InterceptionPayload, Priority, ThemeMode } from "./types";

export const api = {
  getSnapshot(): Promise<AppSnapshot> {
    return invoke<AppSnapshot>("get_snapshot");
  },

  createTask(
    title: string,
    priority: Priority,
    weight: number,
    effectiveAt: number | null = null
  ): Promise<AppSnapshot> {
    return invoke<AppSnapshot>("create_task", {
      title,
      priority,
      weight,
      effectiveAt,
    });
  },

  deleteTask(id: number): Promise<AppSnapshot> {
    return invoke<AppSnapshot>("delete_task", { id });
  },

  completeTask(
    id: number,
    textNote: string | null,
    imageBase64: string | null
  ): Promise<AppSnapshot> {
    return invoke<AppSnapshot>("complete_task", {
      id,
      textNote,
      imageBase64,
    });
  },

  skipTask(id: number): Promise<AppSnapshot> {
    return invoke<AppSnapshot>("skip_task", { id });
  },

  emergencyVoidTask(id: number, reason: string): Promise<AppSnapshot> {
    return invoke<AppSnapshot>("emergency_void_task", { id, reason });
  },

  updatePreferences(prefs: {
    theme?: ThemeMode;
    alwaysOnTop?: boolean;
  }): Promise<AppSnapshot> {
    return invoke<AppSnapshot>("update_preferences", {
      theme: prefs.theme ?? null,
      alwaysOnTop: prefs.alwaysOnTop ?? null,
    });
  },

  setBusyOverlay(busy: boolean): Promise<void> {
    return invoke<void>("set_busy_overlay", { busy });
  },

  hideWindow(): Promise<void> {
    return invoke<void>("hide_window");
  },

  minimizeWindow(): Promise<void> {
    return invoke<void>("minimize_window");
  },

  triggerScreenSnip(): Promise<string | null> {
    return invoke<string | null>("trigger_screen_snip");
  },

  onGameIntercepted(cb: (payload: InterceptionPayload) => void): Promise<UnlistenFn> {
    return listen<InterceptionPayload>("game-intercepted", (e) => cb(e.payload));
  },

  onWindowActivated(cb: () => void): Promise<UnlistenFn> {
    return listen("window-activated", () => cb());
  },

  onStateRefresh(cb: () => void): Promise<UnlistenFn> {
    return listen("state-refresh", () => cb());
  },
};
