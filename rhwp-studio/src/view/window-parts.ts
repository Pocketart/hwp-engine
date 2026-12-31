/**
 * 보기 > 문서 창: the parts of the window that a person can hide. The settings keep them, and the root element has their
 * names in one attribute. `public/theme-init.js` writes the same attribute before the first paint.
 */
export const WINDOW_PARTS = ['statusBar', 'rulerHorizontal', 'rulerVertical'] as const;
export type WindowPart = typeof WINDOW_PARTS[number];

export const WINDOW_PART_COMMANDS: Record<WindowPart, string> = {
  statusBar: 'view:status-bar',
  rulerHorizontal: 'view:ruler-horizontal',
  rulerVertical: 'view:ruler-vertical',
};

export function normalizeWindowParts(value: unknown): WindowPart[] {
  return Array.isArray(value) ? WINDOW_PARTS.filter((part) => value.includes(part)) : [];
}

export function toggledWindowPart(hidden: readonly WindowPart[], part: WindowPart): WindowPart[] {
  return WINDOW_PARTS.filter((one) => hidden.includes(one) !== (one === part));
}

/** Writes the hidden parts on the root element and the marks in the menu. */
export function applyWindowParts(hidden: readonly WindowPart[]): void {
  document.documentElement.dataset.windowHidden = hidden.join(' ');
  for (const part of WINDOW_PARTS) {
    for (const item of document.querySelectorAll(`[data-cmd="${WINDOW_PART_COMMANDS[part]}"]`)) {
      item.classList.toggle('active', !hidden.includes(part));
      item.setAttribute('aria-checked', String(!hidden.includes(part)));
    }
  }
}
