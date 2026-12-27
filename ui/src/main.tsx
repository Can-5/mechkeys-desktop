import { createSignal, For, Match, onMount, Show, Switch } from "solid-js";
import { render } from "solid-js/web";
import type { Initial } from "./api";
import { Dashboard, KeyboardPage, SettingsPage } from "./pages";
import { PermissionDialog } from "./Permission";
import { connect, fail, problem, setProblem, status } from "./store";
import "./style.css";

const PAGES = ["Dashboard", "Keyboard", "Settings"] as const;
type Page = (typeof PAGES)[number];

function App() {
  const [init, setInit] = createSignal<Initial>();
  const [page, setPage] = createSignal<Page>("Dashboard");
  const [asking, setAsking] = createSignal(false);
  onMount(() => connect().then(setInit, fail));

  const notice = () => problem() ?? status()?.engine.message;

  return (
    <div class="h-full flex">
      <nav class="w-48 shrink-0 border-r border-line p-4 flex flex-col">
        <div class="px-3 pt-1 pb-6">
          <div class="text-lg font-bold tracking-tight">MechKeys</div>
          <div class="text-dim text-[13px]">Feel Every Keystroke.</div>
        </div>
        <For each={PAGES}>
          {(p) => (
            <button
              class="text-left px-3 py-2 rounded-lg mb-1 transition-colors hover:bg-panel"
              classList={{ "bg-raised font-medium": page() === p, "text-dim": page() !== p }}
              aria-current={page() === p ? "page" : undefined}
              onClick={() => setPage(p)}
            >
              {p}
            </button>
          )}
        </For>
      </nav>

      <main class="flex-1 min-w-0 overflow-y-auto">
        <div class="max-w-[1240px] mx-auto p-7 min-h-full flex flex-col">
          <Show when={notice()}>
            <div role="alert" class="mb-5 px-4 py-3 rounded-lg border border-warn/50 bg-warn/10 flex justify-between gap-4">
              <span class="select-text">{notice()}</span>
              <Show when={problem()}>
                <button class="text-dim hover:text-text" onClick={() => setProblem(undefined)}>Dismiss</button>
              </Show>
            </div>
          </Show>
          <h1 class="text-2xl font-semibold tracking-tight mb-5">{page()}</h1>
          <div class="flex-1">
            <Show when={init()}>
              {(i) => (
                <Switch>
                  <Match when={page() === "Dashboard"}>
                    <Dashboard init={i()} onPermission={() => setAsking(true)} />
                  </Match>
                  <Match when={page() === "Keyboard"}><KeyboardPage init={i()} /></Match>
                  <Match when={page() === "Settings"}>
                    <SettingsPage init={i()} onPermission={() => setAsking(true)} />
                  </Match>
                </Switch>
              )}
            </Show>
          </div>
        </div>
      </main>
      <Show when={asking()}><PermissionDialog onClose={() => setAsking(false)} /></Show>
    </div>
  );
}

render(() => <App />, document.getElementById("root")!);
