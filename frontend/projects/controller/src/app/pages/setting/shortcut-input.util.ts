export interface CapturedShortcut {
  accelerator: string;
}

const MODIFIER_CODES = new Set([
  "ControlLeft",
  "ControlRight",
  "ShiftLeft",
  "ShiftRight",
  "AltLeft",
  "AltRight",
  "MetaLeft",
  "MetaRight"
]);

const SPECIAL_CODE_MAP: Record<string, string> = {
  Space: "Space",
  Minus: "Minus",
  Equal: "Equal",
  BracketLeft: "BracketLeft",
  BracketRight: "BracketRight",
  Backslash: "Backslash",
  Semicolon: "Semicolon",
  Quote: "Quote",
  Backquote: "Backquote",
  Comma: "Comma",
  Period: "Period",
  Slash: "Slash",
  ArrowUp: "ArrowUp",
  ArrowDown: "ArrowDown",
  ArrowLeft: "ArrowLeft",
  ArrowRight: "ArrowRight",
  Home: "Home",
  End: "End",
  PageUp: "PageUp",
  PageDown: "PageDown",
  Insert: "Insert",
  Delete: "Delete",
  Enter: "Enter",
  Tab: "Tab"
};

/**
 * Converts a browser KeyboardEvent into a canonical Tauri global shortcut accelerator string
 * (e.g. `Ctrl+Alt+P`, `CommandOrControl+Shift+T`).
 * Returns `null` for modifier-only presses, Escape, or unsupported keys.
 */
export function keyboardEventToAccelerator(
  event: Pick<KeyboardEvent, "code" | "ctrlKey" | "metaKey" | "altKey" | "shiftKey">,
  platform: string
): CapturedShortcut | null {
  if (!event.code || MODIFIER_CODES.has(event.code) || event.code === "Escape") {
    return null;
  }

  const keyToken = mapEventCodeToKeyToken(event.code);
  if (!keyToken) {
    return null;
  }

  const modifiers: string[] = [];
  if (platform === "darwin") {
    if (event.metaKey) modifiers.push("Command");
    if (event.ctrlKey) modifiers.push("Control");
  } else {
    if (event.ctrlKey) modifiers.push("Control");
    if (event.metaKey) modifiers.push("Super");
  }
  if (event.altKey) modifiers.push("Alt");
  if (event.shiftKey) modifiers.push("Shift");

  if (modifiers.length === 0) {
    return null;
  }

  return {
    accelerator: [...modifiers, keyToken].join("+")
  };
}

function mapEventCodeToKeyToken(code: string): string | null {
  if (/^Key[A-Z]$/.test(code)) {
    return code.slice(3);
  }
  if (/^Digit[0-9]$/.test(code)) {
    return code.slice(5);
  }
  if (/^F([1-9]|1[0-2])$/.test(code)) {
    return code;
  }
  return SPECIAL_CODE_MAP[code] ?? null;
}

/**
 * Formats a canonical Tauri accelerator into platform-friendly key caps for display.
 */
export function formatAcceleratorTokens(
  accelerator: string | null | undefined,
  platform: string
): string[] {
  if (!accelerator || !accelerator.trim()) {
    return [];
  }
  const isMac = platform === "darwin";
  return accelerator
    .split("+")
    .map((part) => part.trim())
    .filter(Boolean)
    .map((part) => {
      const lower = part.toLowerCase();
      if (lower === "commandorcontrol" || lower === "cmdorctrl") {
        return isMac ? "⌘" : "Ctrl";
      }
      if (lower === "command" || lower === "cmd" || lower === "super" || lower === "meta") {
        return isMac ? "⌘" : "Win";
      }
      if (lower === "control" || lower === "ctrl") {
        return isMac ? "⌃" : "Ctrl";
      }
      if (lower === "alt" || lower === "option") {
        return isMac ? "⌥" : "Alt";
      }
      if (lower === "shift") {
        return isMac ? "⇧" : "Shift";
      }
      if (part.startsWith("Key") && part.length === 4) {
        return part.slice(3);
      }
      if (part.startsWith("Digit") && part.length === 6) {
        return part.slice(5);
      }
      return part;
    });
}

/**
 * Parses a multi-line / comma / semicolon separated custom bypass textarea into a clean
 * deduplicated array of entries.
 */
export function parseBypassTextarea(raw: string): string[] {
  const result: string[] = [];
  const seen = new Set<string>();

  for (const part of raw.split(/[\r\n,;]+/)) {
    const trimmed = part.trim();
    if (!trimmed) continue;
    const key = trimmed.toLowerCase();
    if (!seen.has(key)) {
      seen.add(key);
      result.push(trimmed);
    }
  }
  return result;
}

export function formatBypassTextarea(entries: readonly string[]): string {
  return entries.join("\n");
}
