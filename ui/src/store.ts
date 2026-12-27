import { listen } from "@tauri-apps/api/event";
import { createSignal } from "solid-js";
import { createStore, reconcile } from "solid-js/store";
import { api, DEFAULT_TUNING, type Initial, type Patch, type Settings, type Status, type Tuning } from "./api";
import { EVDEV } from "./keycodes";

export const [settings, setSettings] = createStore<Settings>({} as Settings);
export const [status, setStatus] = createSignal<Status>();
export const [problem, setProblem] = createSignal<string>();

export const fail = (e: unknown) => setProblem(String(e));

// Dragging a slider yields far more changes than are worth sending. The newest
// waits for the one in flight, and patches made meanwhile are merged.
let queued: Patch | undefined;
let sending = false;

export async function update(patch: Patch) {
  setSettings(patch);
  queued = { ...queued, ...patch };
  if (sending) return;
  sending = true;
  while (queued) {
    const next: Patch = queued;
    queued = undefined;
    try {
      const applied = await api.update(next);
      if (!queued) setSettings(reconcile(applied));
    } catch (e) {
      fail(e);
    }
  }
  sending = false;
  void refreshStatus();
}

export const tuningOf = (id: string): Tuning => settings.tuning[id] ?? DEFAULT_TUNING;

export function setTuning(id: string, change: Partial<Tuning>) {
  return update({ tuning: { ...settings.tuning, [id]: { ...tuningOf(id), ...change } } });
}

export async function refreshStatus() {
  try {
    setStatus(await api.status());
  } catch (e) {
    fail(e);
  }
}

/** Play a short press and release. */
export function tap(code: number, profile?: string) {
  api.preview(code, true, profile).catch(fail);
  setTimeout(() => api.preview(code, false, profile).catch(fail), 85);
}

type KeyListener = (code: number, pressed: boolean) => void;
const keyListeners = new Set<KeyListener>();

/** Follow physical keys. MechKeys only sends them while someone listens. */
export function followKeys(listener: KeyListener): () => void {
  keyListeners.add(listener);
  syncWatching();
  return () => {
    keyListeners.delete(listener);
    syncWatching();
  };
}

function syncWatching() {
  api.watchKeys(keyListeners.size > 0 && !document.hidden).catch(fail);
}

export async function connect(): Promise<Initial> {
  const initial = await api.initial();
  setSettings(reconcile(initial.settings));
  if (initial.warning) setProblem(initial.warning);

  await listen<[number, boolean]>("key", ({ payload: [code, pressed] }) =>
    keyListeners.forEach((l) => l(code, pressed)),
  );
  await listen<Settings>("settings", ({ payload }) => setSettings(reconcile(payload)));
  await listen<string>("problem", ({ payload }) => setProblem(payload));
  await listen("status", () => void refreshStatus());

  // Used only when no system-wide source is available; the core decides.
  const held = new Set<number>();
  const forward = (e: KeyboardEvent) => {
    const code = EVDEV[e.code];
    if (code === undefined || e.repeat) return;
    const pressed = e.type === "keydown";
    if (pressed) held.add(code);
    else if (!held.delete(code)) return;
    api.windowKey(code, pressed).catch(fail);
  };
  addEventListener("keydown", forward, true);
  addEventListener("keyup", forward, true);
  addEventListener("blur", () => {
    held.forEach((code) => api.windowKey(code, false).catch(fail));
    held.clear();
  });

  document.addEventListener("visibilitychange", () => {
    syncWatching();
    if (!document.hidden) void refreshStatus();
  });
  setInterval(() => !document.hidden && void refreshStatus(), 2000);
  await refreshStatus();
  return initial;
}
