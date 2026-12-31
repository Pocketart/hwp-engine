/**
 * The switch automatic / light / dark in the top bar.
 *
 * It runs the commands of the menu View > Theme, and `syncThemeMenu` marks the choice in both places.
 * A narrow window shows only the current choice. A click on it then takes the next one.
 */
import type { CommandDispatcher } from '@/command/dispatcher';
import { readingKey } from './direction.ts';

export function initThemeSwitch(root: HTMLElement | null, dispatcher: Pick<CommandDispatcher, 'dispatch'>): void {
  if (!root) return;
  const choices = Array.from(root.querySelectorAll<HTMLButtonElement>('[data-theme-mode-choice]'));
  const current = () => Math.max(0, choices.findIndex((choice) => choice.classList.contains('active')));
  const select = (index: number, focus = false) => {
    const choice = choices[(index + choices.length) % choices.length];
    dispatcher.dispatch(choice.dataset.cmd!);
    syncTabStop();
    if (focus) choice.focus();
  };
  const syncTabStop = () => choices.forEach((choice, index) => { choice.tabIndex = index === current() ? 0 : -1; });

  root.addEventListener('mousedown', (event) => event.preventDefault());
  root.addEventListener('click', (event) => {
    const index = choices.indexOf((event.target as Element).closest('button')!);
    if (index < 0) return;
    const showsOnlyCurrent = choices.some((choice) => choice.offsetParent === null);
    select(showsOnlyCurrent ? index + 1 : index);
  });
  root.addEventListener('keydown', (event) => {
    const step = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[readingKey(event.key)];
    if (!step) return;
    event.preventDefault();
    select(current() + step, true);
  });
  // The menu, another window or the system can change the theme too.
  new MutationObserver(syncTabStop).observe(root, { subtree: true, attributeFilter: ['class'] });
  syncTabStop();
}
