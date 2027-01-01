/**
 * The three ways of a paste for content that has a format: keep it, take the format of the place, or only the text. And the
 * seven ways for copied cells in a table: 셀 붙이기.
 *
 * A person sees the usual result first. A small button at the end of the pasted content then offers the others, as in
 * Word and Google Docs. Hancom's program asks before the paste: 골라 붙이기.
 */
import type { EventBus } from '@/core/event-bus';
import { isCellPaste, type CellPasteMode, type PasteMode } from '@/engine/paste-format';
import { DropDown } from './drop-down.ts';
import { openFormDialog } from './form-dialog.ts';
import { choiceField, make } from './panel-controls.ts';
import { t } from '../i18n/index.ts';

const MODES = [
  { mode: 'keep', icon: 'paste', text: 'ui.pasteChoice.keep' },
  { mode: 'match', icon: 'paste-match', text: 'command.edit.pasteMatch.label' },
  { mode: 'plain', icon: 'paste-plain', text: 'command.edit.pastePlain.label' },
] as const satisfies readonly { mode: PasteMode; icon: string; text: string }[];

const CELL_MODES = [
  { mode: 'left', icon: 'col-left', text: 'ui.pasteCells.left' },
  { mode: 'right', icon: 'col-right', text: 'ui.pasteCells.right' },
  { mode: 'above', icon: 'row-above', text: 'ui.pasteCells.above' },
  { mode: 'below', icon: 'row-below', text: 'ui.pasteCells.below' },
  { mode: 'over', icon: 'paste', text: 'ui.pasteCells.over' },
  { mode: 'contents', icon: 'paste-plain', text: 'ui.pasteCells.contents' },
  { mode: 'nested', icon: 'table', text: 'ui.pasteCells.nested' },
] as const satisfies readonly { mode: CellPasteMode; icon: string; text: string }[];

/** `cells`: the clipboard has a block of cells, and the caret is in a table. */
export function openPasteSpecialDialog(cells: boolean, paste: (mode: PasteMode) => void): void {
  if (cells) { openPasteCellsDialog(paste); return; }
  let chosen: PasteMode = 'keep';
  const field = choiceField<PasteMode>({
    label: t('dialog.pasteSpecial.format'),
    choices: MODES.map(({ mode, icon, text }) => ({ value: mode, text: t(text), icon })),
    onChange: (mode) => { chosen = mode; },
  });
  field.set(chosen);
  openFormDialog({
    title: t('dialog.pasteSpecial.title'),
    parts: [make('h3', 'sp-heading', t('dialog.pasteSpecial.format')), field.element],
    confirmText: t('command.edit.paste.label'),
    confirm: () => paste(chosen),
  });
}

function openPasteCellsDialog(paste: (mode: PasteMode) => void): void {
  let chosen: PasteMode = 'over';
  const field = choiceField<PasteMode>({
    label: t('ui.pasteCells.title'),
    choices: CELL_MODES.map(({ mode, icon, text }) => ({ value: mode, text: t(text), icon })),
    onChange: (mode) => { chosen = mode; },
  });
  field.element.classList.add('paste-cells');
  field.set(chosen);
  openFormDialog({
    title: t('ui.pasteCells.title'),
    parts: [field.element],
    confirmText: t('command.edit.paste.label'),
    confirm: () => paste(chosen),
  });
}

/** `page` is the element that scrolls with the pages. The caret is in it. */
export function initPasteChoice(page: HTMLElement, eventBus: EventBus, repaste: (mode: PasteMode) => void): void {
  const host = make('span', 'drop-down paste-choice');
  host.hidden = true;
  const button = make('button', 'tb-btn tb-with-arrow');
  button.type = 'button';
  button.setAttribute('aria-haspopup', 'menu');
  button.setAttribute('aria-expanded', 'false');
  const icon = make('span', 'icon icon-paste');
  const arrow = make('span', 'tb-arrow');
  for (const picture of [icon, arrow]) picture.setAttribute('aria-hidden', 'true');
  button.append(icon, arrow);
  const panel = make('div', 'dd-panel');
  panel.setAttribute('role', 'menu');
  const items = [...MODES, ...CELL_MODES].map(({ mode, icon: name, text }) => {
    const item = make('button', 'dd-item');
    item.type = 'button';
    item.dataset.closes = '';
    item.setAttribute('role', 'menuitemradio');
    const picture = make('span', `icon icon-${name}`);
    picture.setAttribute('aria-hidden', 'true');
    item.append(picture, make('span', 'dd-label', t(text)));
    item.addEventListener('click', () => { hide(); repaste(mode); });
    return { mode, item };
  });
  panel.append(...items.map(({ item }) => item));
  host.append(button, panel);
  const menu = new DropDown(host);
  // The text keeps its focus and its selection.
  host.addEventListener('mousedown', (event) => { event.preventDefault(); event.stopPropagation(); });

  const hide = (): void => { menu.close(); host.hidden = true; };
  eventBus.on('content-pasted', (pasted) => {
    const mode = pasted as PasteMode;
    const caret = page.querySelector<HTMLElement>(':scope > .caret');
    if (!caret) return;
    for (const one of items) {
      one.item.setAttribute('aria-checked', String(one.mode === mode));
      one.item.hidden = isCellPaste(one.mode) !== isCellPaste(mode);
    }
    button.title = t(isCellPaste(mode) ? 'ui.pasteCells.title' : 'ui.pasteChoice.title');
    panel.setAttribute('aria-label', button.title);
    // The caret gets its new place with the next frame.
    requestAnimationFrame(() => {
      page.append(host);
      host.hidden = false;
      host.style.left = `${Math.min(parseFloat(caret.style.left) + 8, page.clientWidth - host.offsetWidth - 8)}px`;
      host.style.top = `${parseFloat(caret.style.top) + parseFloat(caret.style.height) + 4}px`;
      // The next change of the text takes the button away.
      ready = true;
    });
    ready = false;
  });
  let ready = false;
  for (const name of ['document-changed', 'document-mutated', 'history-jumped', 'document-swapped', 'zoom-changed']) {
    eventBus.on(name, () => { if (ready) hide(); });
  }
  // The window gets the key before the panel does. The first Escape closes the panel, and the second one takes the button away.
  window.addEventListener('keydown', (event) => { if (event.key === 'Escape' && !host.hidden && !menu.isOpen()) hide(); }, true);
}
