import { createSignal, onMount, Show } from "solid-js";
import { status } from "./store";

const RULE =
  'SUBSYSTEM=="input", KERNEL=="event*", ENV{ID_INPUT_KEYBOARD}=="1", TAG+="uaccess"';
const RELOAD =
  "sudo udevadm control --reload && sudo udevadm trigger --subsystem-match=input --action=change";
const GRANT = `echo '${RULE}' | sudo tee /etc/udev/rules.d/70-mechkeys.rules && ${RELOAD}`;
const REVOKE = "sudo rm /etc/udev/rules.d/70-mechkeys.rules";

function Command(props: { text: string }) {
  let code!: HTMLElement;
  const [copied, setCopied] = createSignal(false);
  const copy = async () => {
    try {
      await navigator.clipboard.writeText(props.text);
      setCopied(true);
      setTimeout(() => setCopied(false), 1500);
    } catch {
      // Clipboard refused: select the text so Ctrl+C works.
      getSelection()?.selectAllChildren(code);
    }
  };
  return (
    <div class="flex gap-2 items-start mt-2">
      <code ref={code} class="field font-mono [font-variant-ligatures:none] text-[12px] select-text break-all flex-1">
        {props.text}
      </code>
      <button class="btn" onClick={copy}>
        {copied() ? "Copied" : "Copy"}
      </button>
    </div>
  );
}

/** Explains the trade-off and leaves the decision, and the command, to the user. */
export function PermissionDialog(props: { onClose: () => void }) {
  let dialog!: HTMLDialogElement;
  onMount(() => dialog.showModal());
  return (
    <dialog
      ref={dialog}
      onClose={props.onClose}
      class="panel m-auto p-7 w-[640px] max-w-[92vw] text-text backdrop:bg-black/60"
    >
      <Show
        when={status()?.input.scope !== "global"}
        fallback={
          <>
            <h2 class="text-xl font-semibold">MechKeys can hear every keyboard</h2>
            <p class="text-dim mt-2">Sounds now play in every application. No restart needed.</p>
          </>
        }
      >
        <h2 class="text-xl font-semibold">Hear your keys in every app</h2>
        <p class="text-dim mt-2">
          Linux keeps keyboards private, and Wayland does not let one app see keys meant for
          another. To play sounds everywhere, MechKeys needs read access to your keyboard devices.
        </p>
        <p class="mt-4">Run this once in a terminal. MechKeys picks it up immediately.</p>
        <Command text={GRANT} />
        <p class="mt-4 pl-3 border-l-2 border-warn text-dim">
          <span class="text-text">This is not limited to MechKeys.</span> Any program you run while
          logged in will be able to read keystrokes, including passwords. MechKeys itself only uses
          which key moved. It never stores or sends keys.
        </p>
        <p class="mt-4 text-dim">To undo it, run this and restart the computer:</p>
        <Command text={REVOKE} />
      </Show>
      <div class="mt-6 text-right">
        <button class="btn" onClick={() => dialog.close()}>
          Close
        </button>
      </div>
    </dialog>
  );
}
