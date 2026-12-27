import { createEffect, For, onCleanup, onMount } from "solid-js";
import { api, type Layout } from "./api";
import { fail, followKeys } from "./store";

const ACCENT = new Set([1, 28]);
const isMod = (code: number) =>
  code === 14 || code === 15 || code === 29 || code === 42 || code === 54 || code === 56 ||
  code === 58 || (code >= 59 && code <= 70) || code >= 87;

/** Draws a layout, mirrors physical keys, and plays keys when clicked. */
export function Keyboard(props: { layout: Layout }) {
  let board!: HTMLDivElement;
  const pad = 0.35;

  // Key state goes straight to the DOM: this must keep up with fast typing.
  const mark = (code: number, down: boolean) =>
    board.querySelector(`[data-code="${code}"]`)?.classList.toggle("down", down);

  onMount(() => onCleanup(followKeys(mark)));
  createEffect(() => {
    props.layout.id;
    board.querySelectorAll(".down").forEach((k) => k.classList.remove("down"));
  });

  const press = (code: number, e: PointerEvent) => {
    if (e.button !== 0) return;
    mark(code, true);
    api.preview(code, true).catch(fail);
    addEventListener(
      "pointerup",
      () => {
        mark(code, false);
        api.preview(code, false).catch(fail);
      },
      { once: true },
    );
  };

  const at = (n: number) => `calc(var(--u) * ${n})`;
  return (
    <div class="board w-full mx-auto" style={{ "max-width": `${props.layout.width * 62}px` }}>
      <div
        ref={board}
        class="case"
        role="img"
        aria-label={`${props.layout.name} keyboard`}
        style={{
          "--u": `calc(100cqw / ${props.layout.width + pad * 2})`,
          height: at(props.layout.height + pad * 2),
        }}
      >
        <For each={props.layout.keys}>
          {(k) => (
            <div
              class="key"
              classList={{ mod: isMod(k.code), accent: ACCENT.has(k.code) }}
              data-code={k.code}
              onPointerDown={(e) => press(k.code, e)}
              style={{ left: at(k.x + pad), top: at(k.y + pad), width: at(k.w), height: at(k.h) }}
            >
              <div class="cap">
                <span>{k.label}</span>
              </div>
            </div>
          )}
        </For>
      </div>
    </div>
  );
}
