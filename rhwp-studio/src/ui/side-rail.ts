/**
 * The rail at the right edge of the window (index.html #side-rail). Each button opens one panel, and only one is open.
 *
 * A small window has no rail. The menu View > Side panels opens the same panels there.
 */
import type { EventBus } from '@/core/event-bus';
import type { SidePanelController } from '../view/side-panel-host.ts';
import { moveWithArrows } from './drop-down.ts';

export function initSideRail(rail: HTMLElement, panels: SidePanelController, eventBus: EventBus, dispatch: (command: string) => void): void {
  const host = document.getElementById('side-panel-host')!;
  const switches = [...document.querySelectorAll<HTMLElement>('[data-panel]')];
  /** True if a key, and not the mouse, was the last thing that a person used. The focus then goes into the new panel. */
  let byKey = false;
  document.addEventListener('keydown', () => { byKey = true; }, true);
  document.addEventListener('pointerdown', () => { byKey = false; }, true);

  panels.onChange = (active) => {
    for (const element of switches) {
      const open = element.dataset.panel === active;
      element.classList.toggle('active', open);
      element.setAttribute(element.getAttribute('role') === 'menuitemcheckbox' ? 'aria-checked' : 'aria-expanded', String(open));
    }
    if (active && byKey) host.querySelector<HTMLElement>('.spl-panel:not([hidden]) :is([tabindex="0"], button, input, select)')?.focus();
  };
  eventBus.on('side-panel-toggle', (id, open) => { panels.toggle(id as string, open as boolean | undefined); });
  rail.addEventListener('mousedown', (event) => event.preventDefault()); // the text keeps the focus
  rail.addEventListener('click', (event) => {
    const command = (event.target as Element).closest<HTMLElement>('[data-cmd]')?.dataset.cmd;
    if (command) dispatch(command);
  });
  rail.addEventListener('keydown', (event) => { moveWithArrows(rail, event, { next: ['ArrowDown'], previous: ['ArrowUp'] }); });
}
