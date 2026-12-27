import { createResource, createSignal, For, Show } from "solid-js";
import { api, DEFAULT_TUNING, type Initial, type Performance } from "./api";
import { percent, Row, Slider, Toggle } from "./controls";
import { Keyboard } from "./Keyboard";
import { fail, setTuning, settings, status, tap, tuningOf, update } from "./store";

const KEY_G = 34;

export function scopeText() {
  switch (status()?.input.scope) {
    case "global": return "Playing in every app";
    case "x11_apps": return "Playing here and in some X11 apps";
    case "window": return "Playing only in this window";
    default: return "";
  }
}

function engineText() {
  const e = status()?.engine;
  if (!e) return "";
  if (e.state === "error") return "Not available";
  if (e.state === "idle") return "Asleep until the next key";
  return `${e.device}, ${Math.round(e.sample_rate / 100) / 10} kHz`;
}

const layoutOf = (init: Initial) =>
  init.layouts.find((l) => l.id === settings.layout) ?? init.layouts[0];

export function Dashboard(props: { init: Initial; onPermission: () => void }) {
  const current = () => props.init.profiles.find((p) => p.id === settings.profile)!;
  const tuning = () => tuningOf(settings.profile);
  const tune = (change: Parameters<typeof setTuning>[1]) => void setTuning(settings.profile, change);
  const sample = () => tap(KEY_G);
  const isDefault = () =>
    Object.entries(DEFAULT_TUNING).every(([k, v]) => tuning()[k as keyof typeof DEFAULT_TUNING] === v);

  return (
    <div class="space-y-6">
      <div class="panel p-5 flex flex-wrap items-center gap-x-8 gap-y-4">
        <div class="flex items-center gap-3">
          <Toggle label="Key sounds" checked={settings.enabled} onChange={(enabled) => update({ enabled })} />
          <div>
            <div class="font-medium">{settings.enabled ? "Key sounds on" : "Key sounds off"}</div>
            <div class="text-dim">{scopeText()}</div>
          </div>
        </div>
        <div class="flex-1 min-w-52">
          <Slider label="Volume" value={settings.volume} min={0} max={1} step={0.01} format={percent}
            onInput={(volume) => update({ volume })} onRelease={sample} />
        </div>
        <Show when={status()?.input.needs_permission}>
          <button class="btn btn-main" onClick={props.onPermission}>Play in every app</button>
        </Show>
      </div>

      <Keyboard layout={layoutOf(props.init)} />

      <div class="grid gap-6 lg:grid-cols-[1fr_320px]">
        <section>
          <h2 class="font-semibold text-base mb-3">Switches</h2>
          <div class="grid gap-3 grid-cols-[repeat(auto-fill,minmax(210px,1fr))]" role="radiogroup" aria-label="Switch profile">
            <For each={props.init.profiles}>
              {(p) => (
                <button
                  role="radio"
                  aria-checked={p.id === settings.profile}
                  class="panel text-left p-4 transition-colors hover:bg-raised"
                  classList={{ "!border-coral !bg-raised": p.id === settings.profile }}
                  onClick={() => { void update({ profile: p.id }); tap(KEY_G, p.id); }}
                >
                  <span class="flex justify-between items-baseline">
                    <span class="font-semibold">{p.name}</span>
                    <span class="text-dim text-[13px] capitalize">{p.kind}</span>
                  </span>
                  <span class="block text-dim mt-1.5 text-[13px] leading-snug">{p.description}</span>
                </button>
              )}
            </For>
          </div>
        </section>

        <section>
          <div class="flex justify-between items-center mb-3 h-6">
            <h2 class="font-semibold text-base">Tune {current().name}</h2>
            <Show when={!isDefault()}>
              <button class="text-coral hover:underline" onClick={() => { tune(DEFAULT_TUNING); sample(); }}>
                Reset
              </button>
            </Show>
          </div>
          <div class="panel p-5 space-y-4">
            <Slider label="Level" value={tuning().level} min={0} max={1.5} step={0.01} format={percent}
              onInput={(level) => tune({ level })} onRelease={sample} />
            <Slider label="Pitch" value={tuning().pitch} min={-12} max={12} step={0.5}
              format={(v) => `${v > 0 ? "+" : ""}${v} st`}
              onInput={(pitch) => tune({ pitch })} onRelease={sample} />
            <Slider label="Release sound" value={tuning().release} min={0} max={1} step={0.01} format={percent}
              onInput={(release) => tune({ release })} onRelease={sample} />
            <Slider label="Variation" value={tuning().variation} min={0} max={1} step={0.01} format={percent}
              onInput={(variation) => tune({ variation })} onRelease={sample} />
            <Slider label="Stereo width" value={tuning().stereo} min={0} max={1} step={0.01} format={percent}
              onInput={(stereo) => tune({ stereo })} onRelease={sample} />
          </div>
        </section>
      </div>

      <dl class="grid sm:grid-cols-2 gap-x-8 gap-y-3 text-dim">
        <div>
          <dt class="text-[13px]">Keyboards</dt>
          <dd class="text-text">{status()?.input.keyboards.join(", ") || "None detected"}</dd>
        </div>
        <div>
          <dt class="text-[13px]">Sound output</dt>
          <dd class="text-text">{engineText()}</dd>
        </div>
      </dl>
    </div>
  );
}

export function KeyboardPage(props: { init: Initial }) {
  return (
    <div>
      <div class="flex flex-wrap gap-2" role="radiogroup" aria-label="Layout">
        <For each={props.init.layouts}>
          {(l) => (
            <button role="radio" aria-checked={l.id === settings.layout} class="btn"
              classList={{ "!border-coral": l.id === settings.layout }}
              onClick={() => update({ layout: l.id })}>
              {l.name}
            </button>
          )}
        </For>
      </div>
      <div class="py-8">
        <Keyboard layout={layoutOf(props.init)} />
      </div>
      <p class="text-dim">Type to see your keys, or click one to hear it.</p>
    </div>
  );
}

const MODES: { id: Performance; name: string }[] = [
  { id: "low_latency", name: "Lowest latency" },
  { id: "balanced", name: "Balanced" },
  { id: "light", name: "Lightweight" },
];
const MODE_NOTES: Record<Performance, string> = {
  low_latency: "Smallest buffer. Audio stays open, which uses a little CPU all the time.",
  balanced: "Quick response. Audio closes after a minute without typing.",
  light: "Larger buffer. Audio closes after five seconds without typing.",
};

export function SettingsPage(props: { init: Initial; onPermission: () => void }) {
  const [devices, { refetch }] = createResource(() => api.outputDevices().catch((e) => (fail(e), [])));
  const [login, setLogin] = createSignal(props.init.start_at_login);
  const missing = () =>
    !!settings.output_device && !devices.loading && !devices()?.some((d) => d.id === settings.output_device);

  return (
    <div class="max-w-3xl space-y-8">
      <section>
        <h2 class="font-semibold text-base mb-3">Sound</h2>
        <div class="panel px-5">
          <Row title="Output" note="The system default follows your desktop's sound settings and responds fastest.">
            <select class="field w-64 shrink-0" aria-label="Output device" onFocus={() => void refetch()}
              onChange={(e) => update({ output_device: e.currentTarget.value })}>
              <option value="" selected={!settings.output_device}>System default</option>
              <Show when={missing()}>
                <option value={settings.output_device} selected>Disconnected device</option>
              </Show>
              <For each={devices()}>
                {(d) => <option value={d.id} selected={d.id === settings.output_device}>{d.name}</option>}
              </For>
            </select>
          </Row>
          <Row title="Performance" note={MODE_NOTES[settings.performance]}>
            <select class="field w-64 shrink-0" aria-label="Performance"
              onChange={(e) => update({ performance: e.currentTarget.value as Performance })}>
              <For each={MODES}>
                {(m) => <option value={m.id} selected={m.id === settings.performance}>{m.name}</option>}
              </For>
            </select>
          </Row>
        </div>
      </section>

      <section>
        <h2 class="font-semibold text-base mb-3">Startup</h2>
        <div class="panel px-5">
          <Row title="Start at login" note={props.init.tray ? "Opens in the tray, without a window." : "Opens with its window, because this desktop has no tray."}>
            <Toggle label="Start at login" checked={login()}
              onChange={(v) => api.setStartAtLogin(v).then(setLogin, fail)} />
          </Row>
          <Row title="Keep playing when the window is closed"
            note={props.init.tray ? "Reopen or quit MechKeys from its tray icon." : "Not available: this desktop has no tray to reopen MechKeys from."}>
            <Toggle label="Keep playing when the window is closed" disabled={!props.init.tray}
              checked={props.init.tray && settings.run_in_background}
              onChange={(run_in_background) => update({ run_in_background })} />
          </Row>
        </div>
      </section>

      <section>
        <h2 class="font-semibold text-base mb-3">Keyboard access and privacy</h2>
        <div class="panel px-5">
          <Row title={scopeText()} note={status()?.input.needs_permission
            ? "Your desktop does not share keys typed in other apps. You can grant access yourself."
            : "MechKeys only listens. It never blocks or changes a key."}>
            <Show when={status()?.input.needs_permission}>
              <button class="btn" onClick={props.onPermission}>Set up access</button>
            </Show>
          </Row>
          <div class="py-4 text-dim max-w-[64ch]">
            MechKeys makes no network connections and keeps no record of what you type. A key press
            becomes a sound and is forgotten.
          </div>
        </div>
      </section>

      <p class="text-dim">MechKeys {props.init.version}</p>
    </div>
  );
}
