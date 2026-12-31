/** Places a menu beside the control that opened it, and keeps it inside the window. */
import { isRightToLeft } from './direction.ts';

export interface Box { left: number; top: number; right: number; bottom: number }
export interface Place { left: number; top: number; maxHeight: number }

const EDGE = 8;

/**
 * `below`: a menu under its title. `beside`: a submenu at the right of its item, or at the left if it does not fit there.
 * In an interface from right to left, the two sides change.
 */
export function menuPlace(
  anchor: Box,
  menu: { width: number; height: number },
  view: { width: number; height: number },
  side: 'below' | 'beside',
  rightToLeft = false,
): Place {
  if (rightToLeft) {
    // The box of an element has no fields of its own, so a spread is empty.
    const { left, right, top, bottom } = anchor;
    const mirrored = { left: view.width - right, right: view.width - left, top, bottom };
    const place = menuPlace(mirrored, menu, view, side);
    return { ...place, left: view.width - place.left - menu.width };
  }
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
    isRightToLeft(),
  );
  menu.style.left = `${place.left}px`;
  menu.style.top = `${place.top}px`;
  menu.style.maxHeight = `${place.maxHeight}px`;
}
