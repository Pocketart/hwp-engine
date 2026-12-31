/**
 * The three ways of a paste for content that has a format: keep it, take the format of the place, or only the text.
 *
 * A person sees the usual result first. A small button at the end of the pasted content then offers the other two, as in
 * Word and Google Docs. Hancom's program asks before the paste: 골라 붙이기.
 */
import type { EventBus } from '@/core/event-bus';
import type { PasteMode } from '@/engine/paste-format';
import { DropDown } from './drop-down.ts';
import { openFormDialog } from './form-dialog.ts';
import { choiceField, make } from './panel-controls.ts';
import { t } from '../i18n/index.ts';

const MODES = [
  { mode: 'keep', icon: 'paste', text: 'ui.pasteChoice.keep', command: 'edit:paste' },
  { mode: 'match', icon: 'paste-match', text: 'command.edit.pasteMatch.label', command: 'edit:paste-match' },
  { mode: 'plain', icon: 'paste-plain', text: 'command.edit.pastePlain.label', command: 'edit:paste-plain' },
] as const satisfies readonly { mode: PasteMode; icon: string; text: string; command: string }[];

export function openPasteSpecialDialog(paste: (mode: PasteMode) => void): void {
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

/** `page` is the element that scrolls with the pages. The caret is in it. */
export function initPasteChoice(page: HTMLElement, eventBus: EventBus, repaste: (mode: PasteMode) => void): void {
  const host = make('span', 'drop-down paste-choice');
  host.hidden = true;
  const button = make('button', 'tb-btn tb-with-arrow');
  button.type = 'button';
  button.title = t('ui.pasteChoice.title');
  button.setAttribute('aria-haspopup', 'menu');
  button.setAttribute('aria-expanded', 'false');
  const icon = make('span', 'icon icon-paste');
  const arrow = make('span', 'tb-arrow');
  for (const picture of [icon, arrow]) picture.setAttribute('aria-hidden', 'true');
  button.append(icon, arrow);
  const panel = make('div', 'dd-panel');
  panel.setAttribute('role', 'menu');
  panel.setAttribute('aria-label', button.title);
  const items = MODES.map(({ mode, icon: name, text }) => {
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
  eventBus.on('content-pasted', (mode) => {
    const caret = page.querySelector<HTMLElement>(':scope > .caret');
    if (!caret) return;
    for (const one of items) one.item.setAttribute('aria-checked', String(one.mode === mode));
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
