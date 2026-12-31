/** Connects the buttons of the toolbar to their commands, and shows which of them can work now. */
import type { CommandDispatcher } from '@/command/dispatcher';
import type { EventBus } from '@/core/event-bus';
import { formatShortcutLabel } from '../engine/navigation-keymap.ts';
import { keysInText } from './direction.ts';
import { DropDown, moveWithArrows } from './drop-down.ts';

/** The buttons whose state changes with each edit. The dispatcher refuses all others itself. */
const CAN_CHANGE = ['edit:undo', 'edit:redo'];

export function initToolbarCommands(
  toolbar: HTMLElement,
  dispatcher: CommandDispatcher,
  eventBus: EventBus,
  openSearch: (anchor: HTMLElement) => void,
  columnCommand: () => string | null,
): void {
  new DropDown(toolbar.querySelector('#btn-tb-zoom')!.parentElement!);
  new DropDown(toolbar.querySelector('#paste-dropdown')!);
  const columns = new DropDown(toolbar.querySelector('#columns-dropdown')!);
  columns.onOpen = () => {
    const now = columnCommand();
    for (const item of columns.panel.querySelectorAll<HTMLElement>('[role="menuitemradio"]')) item.setAttribute('aria-checked', String(item.dataset.cmd === now));
  };
  const more = new DropDown(toolbar.querySelector('#tb-more')!);

  // The selection of the text must stay. Only a text field and a list can take the focus with the mouse.
  toolbar.addEventListener('mousedown', (event) => {
    if (!(event.target as Element).closest('input, select')) event.preventDefault();
  });

  toolbar.addEventListener('click', (event) => {
    const button = (event.target as Element).closest<HTMLElement>('[data-cmd]');
    if (!button || button.getAttribute('aria-disabled') === 'true') return;
    // A button in a closed panel has no place on the screen. A list of forms then opens under the button of the panel.
    const anchorEl = button.getClientRects().length > 0 ? button : more.button;
    dispatcher.dispatch(button.dataset.cmd!, { anchorEl });
  });

  const search = toolbar.querySelector<HTMLElement>('#tb-search')!;
  search.addEventListener('click', () => openSearch(search));

  toolbar.addEventListener('keydown', (event) => {
    if ((event.target as Element).closest('.dd-panel')) return;
    moveWithArrows(toolbar, event, { next: ['ArrowRight'], previous: ['ArrowLeft'] });
  });

  // "Bold (Ctrl+B)" is "Bold (⌘B)" on a Mac, as in the menus. The top bar has such buttons too. The button for the toolbox writes its own.
  for (const element of document.querySelectorAll<HTMLElement>('[data-i18n-title][title*="("]:not(#toolbox-basic-toggle)')) {
    element.title = element.title.replace(/\(([^)]+)\)$/, (_, keys: string) => `(${keysInText(formatShortcutLabel(keys))})`);
  }

  const changing = CAN_CHANGE.map((command) => ({ command, button: toolbar.querySelector(`[data-cmd="${command}"]`)! }));
  const update = (): void => {
    for (const { command, button } of changing) button.setAttribute('aria-disabled', String(!dispatcher.isEnabled(command)));
  };
  for (const name of ['command-state-changed', 'document-changed', 'document-swapped', 'history-jumped']) eventBus.on(name, update);
  update();
}
