import { invoke } from "@tauri-apps/api/core";

export type Kind = "linear" | "tactile" | "clicky" | "silent";
export type Performance = "low_latency" | "balanced" | "light";

export interface Tuning {
  level: number;
  pitch: number;
  variation: number;
  release: number;
  stereo: number;
}

/** Mirrors `Tuning::default` in crates/mechkeys-core/src/settings.rs. */
export const DEFAULT_TUNING: Tuning = {
  level: 1, pitch: 0, variation: 0.35, release: 0.8, stereo: 0.3,
};

export interface Settings {
  enabled: boolean;
  volume: number;
  profile: string;
  performance: Performance;
  output_device: string;
  layout: string;
  run_in_background: boolean;
  tuning: Record<string, Tuning>;
}

export type Patch = Partial<Settings>;

export interface Profile {
  id: string;
  name: string;
  kind: Kind;
  description: string;
}

export interface Key {
  code: number;
  label: string;
  x: number;
  y: number;
  w: number;
  h: number;
}

export interface Layout {
  id: string;
  name: string;
  width: number;
  height: number;
  keys: Key[];
}

export interface Initial {
  settings: Settings;
  profiles: Profile[];
  layouts: Layout[];
  start_at_login: boolean;
  tray: boolean;
  warning: string | null;
  version: string;
}

export interface Status {
  engine: {
    state: "idle" | "running" | "error";
    device: string;
    sample_rate: number;
    buffer_frames: number;
    message: string | null;
    underruns: number;
  };
  input: {
    scope: "global" | "x11_apps" | "window";
    source: string;
    keyboards: string[];
    needs_permission: boolean;
  };
}

export interface OutputDevice {
  id: string;
  name: string;
}

export const api = {
  initial: () => invoke<Initial>("initial"),
  status: () => invoke<Status>("status"),
  outputDevices: () => invoke<OutputDevice[]>("output_devices"),
  update: (patch: Patch) => invoke<Settings>("update_settings", { patch }),
  setStartAtLogin: (enabled: boolean) => invoke<boolean>("set_start_at_login", { enabled }),
  preview: (code: number, pressed: boolean, profile?: string) =>
    invoke<void>("preview", { code, pressed, profile }),
  windowKey: (code: number, pressed: boolean) => invoke<void>("window_key", { code, pressed }),
  watchKeys: (active: boolean) => invoke<void>("watch_keys", { active }),
};
