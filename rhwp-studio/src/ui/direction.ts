/** What the code of the interface needs to know in Arabic and Urdu. src/styles/direction.css has the rest. */

/** The interface goes from right to left. The page of the document never does. */
export function isRightToLeft(): boolean {
  return typeof document !== 'undefined' && document.documentElement?.dir === 'rtl';
}

/** The key with its meaning from left to right: the arrow to the right is always the one to the next control. */
export function readingKey(key: string, rightToLeft = isRightToLeft()): string {
  if (!rightToLeft) return key;
  return key === 'ArrowLeft' ? 'ArrowRight' : key === 'ArrowRight' ? 'ArrowLeft' : key;
}

/** The keys of a shortcut for a tooltip. In a text from right to left, the marks keep their order: `Ctrl+/`. */
export function keysInText(keys: string, rightToLeft = isRightToLeft()): string {
  return rightToLeft ? `\u2066${keys}\u2069` : keys;
}

/** Puts an element with a fixed position at the start of a control, and keeps it in the window. Returns the distance to the edge. */
export function placeAtStart(element: HTMLElement, control: DOMRect, width: number, edge = 8): number {
  const start = isRightToLeft() ? window.innerWidth - control.right : control.left;
  const place = Math.max(edge, Math.min(start, window.innerWidth - width - edge));
  element.style.insetInlineStart = `${place}px`;
  return place;
}
