# Keyboard input on Linux

MechKeys uses the best source available and shows its reach in the window.

| Source | Reach | Requires |
| --- | --- | --- |
| evdev | Every app, any desktop | Read access to keyboard devices |
| XInput2 | Every app on X11. On Wayland, only X11 apps the compositor shares keys with | Nothing |
| Window | Only the MechKeys window | Nothing |

Devices are only read. They are never grabbed, and no event is changed.

## Why Wayland needs a decision from the user

Wayland deliberately gives applications no way to watch keys meant for others.
The GlobalShortcuts portal reports chosen shortcuts, not all typing, so it
cannot drive key sounds. That leaves the kernel's devices, which are readable
only by root and the `input` group.

MechKeys does not elevate itself or change permissions, and its packages do not
install the rule below. The window explains the trade-off and shows a command:

```
SUBSYSTEM=="input", KERNEL=="event*", ENV{ID_INPUT_KEYBOARD}=="1", TAG+="uaccess"
```

in `/etc/udev/rules.d/70-mechkeys.rules`. The user at the machine then gets
access to keyboards. Compared with joining the `input` group, it covers only
keyboards, ends with the session, and works without logging out.

**The cost:** any program that user runs can then read keystrokes, not only
MechKeys. Undo it by deleting the file and restarting.

A later version could confine access to a small helper that reports key codes to
MechKeys alone. That would remove this cost, and is the preferred next step.

## Known limits

- Keys remapped by a compositor or tool are reported by physical position.
- Under XWayland, key visibility depends on the compositor. In Plasma see
  System Settings → Legacy X11 App Support.
- Windows input is not implemented yet.
