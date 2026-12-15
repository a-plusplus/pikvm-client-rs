import type { ShortcutConfig } from "./ipc";

export interface ResolvedShortcut {
  id: string;
  label: string;
  codes: string[];
  isCustom?: boolean;
}

export const BUILTIN_SHORTCUTS: ResolvedShortcut[] = [
  {
    id: "builtin-cad",
    label: "Ctrl + Alt + Del",
    codes: ["ControlLeft", "AltLeft", "Delete"],
  },
  {
    id: "builtin-alt-tab",
    label: "Alt + Tab",
    codes: ["AltLeft", "Tab"],
  },
  {
    id: "builtin-win",
    label: "Win (Super)",
    codes: ["MetaLeft"],
  },
  {
    id: "builtin-prtsc",
    label: "PrintScreen",
    codes: ["PrintScreen"],
  },
  {
    id: "builtin-ime-off-nonconvert",
    label: "IME OFF (無変換 / NonConvert)",
    codes: ["NonConvert"],
  },
  {
    id: "builtin-ime-off",
    label: "IME OFF (英数 / Lang2)",
    codes: ["Lang2"],
  },
  {
    id: "builtin-ime-toggle",
    label: "IME Toggle (半角/全角)",
    codes: ["Backquote"],
  },
];

const MODIFIER_MAP: Record<string, string> = {
  ctrl: "ControlLeft",
  lctrl: "ControlLeft",
  leftctrl: "ControlLeft",
  control: "ControlLeft",
  controlleft: "ControlLeft",
  rctrl: "ControlRight",
  rightctrl: "ControlRight",
  controlright: "ControlRight",
  shift: "ShiftLeft",
  lshift: "ShiftLeft",
  leftshift: "ShiftLeft",
  shiftleft: "ShiftLeft",
  rshift: "ShiftRight",
  rightshift: "ShiftRight",
  shiftright: "ShiftRight",
  alt: "AltLeft",
  lalt: "AltLeft",
  leftalt: "AltLeft",
  altleft: "AltLeft",
  ralt: "AltRight",
  rightalt: "AltRight",
  altright: "AltRight",
  win: "MetaLeft",
  gui: "MetaLeft",
  meta: "MetaLeft",
  super: "MetaLeft",
  lwin: "MetaLeft",
  lgui: "MetaLeft",
  metaleft: "MetaLeft",
  rwin: "MetaRight",
  rgui: "MetaRight",
  metaright: "MetaRight",
};

const KEY_MAP: Record<string, string> = {
  enter: "Enter",
  return: "Enter",
  esc: "Escape",
  escape: "Escape",
  backspace: "Backspace",
  bs: "Backspace",
  tab: "Tab",
  space: "Space",
  del: "Delete",
  delete: "Delete",
  ins: "Insert",
  insert: "Insert",
  home: "Home",
  end: "End",
  pageup: "PageUp",
  pgup: "PageUp",
  pagedown: "PageDown",
  pgdn: "PageDown",
  up: "ArrowUp",
  arrowup: "ArrowUp",
  down: "ArrowDown",
  arrowdown: "ArrowDown",
  left: "ArrowLeft",
  arrowleft: "ArrowLeft",
  right: "ArrowRight",
  arrowright: "ArrowRight",
  printscreen: "PrintScreen",
  prtsc: "PrintScreen",
  prtscr: "PrintScreen",
  scrolllock: "ScrollLock",
  pause: "Pause",
  capslock: "CapsLock",
  backquote: "Backquote",
  zenkaku: "Backquote",
  hankaku: "Backquote",
  lang1: "Lang1",
  kana: "Lang1",
  lang2: "Lang2",
  eisu: "Lang2",
  nonconvert: "NonConvert",
  muhenkan: "NonConvert",
  convert: "Convert",
  henkan: "Convert",
};

function parseModifierName(name: string): string | null {
  return MODIFIER_MAP[name.trim().toLowerCase()] ?? null;
}

function parseKeyName(name: string): string | null {
  const lower = name.trim().toLowerCase();
  if (!lower) return null;
  if (KEY_MAP[lower]) return KEY_MAP[lower];

  if (/^[a-z]$/.test(lower)) {
    return `Key${lower.toUpperCase()}`;
  }
  if (/^key[a-z]$/.test(lower)) {
    return `Key${lower[3].toUpperCase()}`;
  }
  if (/^[0-9]$/.test(lower)) {
    return `Digit${lower}`;
  }
  if (/^digit[0-9]$/.test(lower)) {
    return `Digit${lower[5]}`;
  }
  if (/^f([1-9]|1[0-2])$/.test(lower)) {
    return lower.toUpperCase();
  }
  return null;
}

export function resolveCustomShortcuts(configs: ShortcutConfig[]): ResolvedShortcut[] {
  const resolved: ResolvedShortcut[] = [];
  configs.forEach((entry, idx) => {
    const codes: string[] = [];
    let valid = true;
    for (const mod of entry.modifiers) {
      const code = parseModifierName(mod);
      if (!code) {
        valid = false;
        break;
      }
      codes.push(code);
    }
    if (!valid) return;

    const trimmedKey = entry.key.trim();
    if (trimmedKey) {
      const keyCode = parseKeyName(trimmedKey);
      if (!keyCode) return;
      codes.push(keyCode);
    }

    if (codes.length === 0) return;

    resolved.push({
      id: `custom-${idx}`,
      label: entry.label || codes.join(" + "),
      codes,
      isCustom: true,
    });
  });
  return resolved;
}
