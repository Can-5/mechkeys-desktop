import type { JSX } from "solid-js";

export function Slider(props: {
  label: string;
  value: number;
  min: number;
  max: number;
  step: number;
  format: (v: number) => string;
  onInput: (v: number) => void;
  onRelease?: () => void;
}) {
  const fill = () => `${((props.value - props.min) / (props.max - props.min)) * 100}%`;
  return (
    <label class="block">
      <span class="flex justify-between mb-0.5">
        <span class="text-dim">{props.label}</span>
        <span class="font-mono text-[13px]">{props.format(props.value)}</span>
      </span>
      <input
        type="range"
        class="slider"
        style={{ "--fill": fill() }}
        min={props.min}
        max={props.max}
        step={props.step}
        value={props.value}
        onInput={(e) => props.onInput(e.currentTarget.valueAsNumber)}
        onChange={() => props.onRelease?.()}
      />
    </label>
  );
}

export function Toggle(props: {
  label: string;
  checked: boolean;
  disabled?: boolean;
  onChange: (v: boolean) => void;
}) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={props.checked}
      aria-label={props.label}
      disabled={props.disabled}
      onClick={() => props.onChange(!props.checked)}
      class="relative w-11 h-6 rounded-lg shrink-0 transition-colors disabled:opacity-40"
      classList={{ "bg-coral": props.checked, "bg-[#3b4148]": !props.checked }}
    >
      <span
        class="absolute top-1 left-1 w-4 h-4 rounded-[5px] bg-text transition-transform"
        classList={{ "translate-x-5": props.checked }}
      />
    </button>
  );
}

export function Row(props: { title: string; note?: string; children: JSX.Element }) {
  return (
    <div class="flex items-center justify-between gap-8 py-4 border-b border-line last:border-0">
      <div>
        <div class="font-medium">{props.title}</div>
        {props.note && <div class="text-dim mt-0.5 max-w-[56ch]">{props.note}</div>}
      </div>
      {props.children}
    </div>
  );
}

export const percent = (v: number) => `${Math.round(v * 100)}%`;
