/** Places a menu beside the control that opened it, and keeps it inside the window. */
export interface Box { left: number; top: number; right: number; bottom: number }
export interface Place { left: number; top: number; maxHeight: number }

const EDGE = 8;

/** `below`: a menu under its title. `beside`: a submenu at the right of its item, or at the left if it does not fit there. */
export function menuPlace(
  anchor: Box,
  menu: { width: number; height: number },
  view: { width: number; height: number },
  side: 'below' | 'beside',
): Place {
  const lastLeft = Math.max(EDGE, view.width - menu.width - EDGE);
  if (side === 'below') {
    const top = anchor.bottom + 4;
    return { left: Math.max(EDGE, Math.min(anchor.left, lastLeft)), top, maxHeight: Math.max(120, view.height - top - EDGE) };
  }
  const maxHeight = view.height - 2 * EDGE;
  const height = Math.min(menu.height, maxHeight);
  const right = anchor.right - 4;
  const left = right + menu.width + EDGE <= view.width ? right : anchor.left - menu.width + 4;
  return {
    left: left >= EDGE ? left : Math.max(EDGE, Math.min(anchor.left + 24, lastLeft)),
    top: Math.max(EDGE, Math.min(anchor.top - 6, view.height - height - EDGE)),
    maxHeight,
  };
}

export function placeMenu(menu: HTMLElement, anchor: Element, side: 'below' | 'beside'): void {
  menu.style.maxHeight = '';
  const place = menuPlace(
    anchor.getBoundingClientRect(),
    { width: menu.offsetWidth, height: menu.offsetHeight },
    { width: window.innerWidth, height: window.innerHeight },
    side,
  );
  menu.style.left = `${place.left}px`;
  menu.style.top = `${place.top}px`;
  menu.style.maxHeight = `${place.maxHeight}px`;
}
