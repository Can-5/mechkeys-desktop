/** Browser `KeyboardEvent.code` to Linux evdev code, for keys on our layouts. */
const letters: [string, number][] = [
  ["QWERTYUIOP", 16], ["ASDFGHJKL", 30], ["ZXCVBNM", 44],
].flatMap(([row, first]) =>
  [...(row as string)].map((c, i): [string, number] => [`Key${c}`, (first as number) + i]),
);

export const EVDEV: Record<string, number> = {
  ...Object.fromEntries(letters),
  ...Object.fromEntries([..."1234567890"].map((c, i) => [`Digit${c}`, 2 + i])),
  ...Object.fromEntries(Array.from({ length: 10 }, (_, i) => [`F${i + 1}`, 59 + i])),
  F11: 87, F12: 88,
  Escape: 1, Minus: 12, Equal: 13, Backspace: 14, Tab: 15,
  BracketLeft: 26, BracketRight: 27, Enter: 28, ControlLeft: 29,
  Semicolon: 39, Quote: 40, Backquote: 41, ShiftLeft: 42, Backslash: 43,
  Comma: 51, Period: 52, Slash: 53, ShiftRight: 54, NumpadMultiply: 55,
  AltLeft: 56, Space: 57, CapsLock: 58, NumLock: 69, ScrollLock: 70,
  Numpad7: 71, Numpad8: 72, Numpad9: 73, NumpadSubtract: 74,
  Numpad4: 75, Numpad5: 76, Numpad6: 77, NumpadAdd: 78,
  Numpad1: 79, Numpad2: 80, Numpad3: 81, Numpad0: 82, NumpadDecimal: 83,
  IntlBackslash: 86, NumpadEnter: 96, ControlRight: 97, NumpadDivide: 98,
  PrintScreen: 99, AltRight: 100, Home: 102, ArrowUp: 103, PageUp: 104,
  ArrowLeft: 105, ArrowRight: 106, End: 107, ArrowDown: 108, PageDown: 109,
  Insert: 110, Delete: 111, Pause: 119,
  MetaLeft: 125, MetaRight: 126, ContextMenu: 127,
};
