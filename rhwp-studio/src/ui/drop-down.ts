/**
 * A button that opens a panel under it, in the toolbar.
 *
 *   <span class="drop-down"><button aria-haspopup="true" aria-expanded="false" aria-controls="x">…</button><div id="x" class="dd-panel">…</div></span>
 *
 * The mouse never takes the focus from the text, so the selection stays. Enter and Space open the panel, the down arrow
 * also goes into it, and Escape comes back to the button. A click on an element with `data-closes` closes the panel.
 */
import { readingKey } from './direction.ts';
import { placeMenu } from './menu-position.ts';

const FOCUSABLE = 'button, select, input:not([type="color"]):not([type="file"])';
const all: DropDown[] = [];

/** The controls that a person can reach with the arrow keys, in order. */
export function reachableControls(root: Element): HTMLElement[] {
  return [...root.querySelectorAll<HTMLElement>(FOCUSABLE)].filter((element) =>
    element.getClientRects().length > 0 && !element.closest('[inert]') && !(element as HTMLButtonElement).disabled);
}

/** Moves the focus from one control to another with the arrow keys. In a text field, the arrow must be at the end of the text. */
export function moveWithArrows(root: Element, event: KeyboardEvent, keys: { next: string[]; previous: string[] }): boolean {
  const key = readingKey(event.key);
  const step = keys.next.includes(key) ? 1 : keys.previous.includes(key) ? -1 : 0;
  const from = event.target as HTMLElement;
  if (step === 0 || event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return false;
  if (from instanceof HTMLInputElement) {
    if (from.selectionStart !== from.selectionEnd || from.selectionStart !== (step > 0 ? from.value.length : 0)) return false;
  }
  if (from instanceof HTMLSelectElement && (event.key === 'ArrowUp' || event.key === 'ArrowDown')) return false;
  const controls = reachableControls(root);
  const at = controls.indexOf(from);
  if (at < 0) return false;
  controls[(at + step + controls.length) % controls.length].focus({ preventScroll: true });
  event.preventDefault();
  event.stopPropagation();
  return true;
}

export class DropDown {
  readonly host: HTMLElement;
  readonly button: HTMLButtonElement;
  readonly panel: HTMLElement;
  /** Brings the panel up to date before a person sees it. */
  onOpen?: () => void;

  /** `canToggle` returns false if a click on the button has another meaning now. */
  constructor(host: HTMLElement, canToggle: () => boolean = () => true) {
    this.host = host;
    this.button = host.querySelector<HTMLButtonElement>(':scope > button')!;
    this.panel = host.querySelector<HTMLElement>(':scope > .dd-panel')!;
    all.push(this);

    this.button.addEventListener('mousedown', (event) => event.preventDefault());
    this.button.addEventListener('click', () => {
      if (canToggle()) this.toggle();
    });
    this.button.addEventListener('keydown', (event) => {
      if (event.key !== 'ArrowDown') return;
      event.preventDefault();
      event.stopPropagation();
      this.open();
      reachableControls(this.panel)[0]?.focus({ preventScroll: true });
    });
    this.host.addEventListener('keydown', (event) => {
      if (event.key !== 'Escape' || !this.isOpen()) return;
      event.preventDefault();
      event.stopPropagation();
      this.close();
      this.button.focus({ preventScroll: true });
    });
    this.panel.addEventListener('keydown', (event) => {
      moveWithArrows(this.panel, event, { next: ['ArrowDown', 'ArrowRight'], previous: ['ArrowUp', 'ArrowLeft'] });
    });
    this.panel.addEventListener('click', (event) => {
      if (!(event.target as Element).closest('[data-closes]')) return;
      this.close();
      // A key pressed the element, and the element goes out of view. The command can still move the focus.
      if ((event as MouseEvent).detail === 0) this.button.focus({ preventScroll: true });
    }, true);
    this.host.addEventListener('focusout', (event) => {
      const to = event.relatedTarget;
      if (to instanceof Node && !this.host.contains(to)) this.close();
    });
  }

  isOpen(): boolean { return this.host.classList.contains('open'); }

  toggle(): void { this.isOpen() ? this.close() : this.open(); }

  open(): void {
    // A command can open a panel that is in a closed panel, for example the bullets in "More tools" of a small window.
    all.find((other) => other !== this && !other.isOpen() && other.panel.contains(this.host))?.open();
    for (const other of all) if (other !== this && !other.host.contains(this.host)) other.close();
    this.onOpen?.();
    this.host.classList.add('open');
    this.button.setAttribute('aria-expanded', 'true');
    placeMenu(this.panel, this.button, 'below');
  }

  close(): void {
    if (!this.isOpen()) return;
    this.host.classList.remove('open');
    this.button.setAttribute('aria-expanded', 'false');
  }
}

if (typeof document !== 'undefined') {
  document.addEventListener('pointerdown', (event) => {
    for (const one of all) if (!one.host.contains(event.target as Node)) one.close();
  }, true);
  // The mouse leaves the focus in the text, so Escape does not come to the panel. It closes the panel and nothing else.
  document.addEventListener('keydown', (event) => {
    const open = all.filter((one) => one.isOpen());
    if (event.key !== 'Escape' || open.length === 0 || open.some((one) => one.host.contains(event.target as Node))) return;
    event.preventDefault();
    event.stopPropagation();
    for (const one of open) one.close();
  }, true);
  window.addEventListener('resize', () => { for (const one of all) one.close(); });
}
