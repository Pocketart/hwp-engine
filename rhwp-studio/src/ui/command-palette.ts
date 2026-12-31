import type { CommandRegistry } from '@/command/registry';
import type { CommandDispatcher } from '@/command/dispatcher';
import { formatShortcutLabel } from '@/engine/navigation-keymap';

import { COMMAND_ALIASES } from '@/command/aliases';

import { hasCatalog, loadCatalog, t, textIn } from '../i18n/index.ts';
import { placeAtStart } from './direction.ts';

interface Row {
  id: string;
  label: string;
  keys: string;
  /** The menu that has this command, for example "서식 › 정렬" */
  place: string;
  icon: string;
  /** Its names in Korean, in English and in other programs, for the search only */
  names: string;
}

/** The languages of the names, beside the language of the interface. */
const NAME_LANGUAGES = ['ko', 'en'] as const;

/** A person can leave out the spaces of a name: "찾아바꾸기" also finds "찾아 바꾸기". */
const searchable = (text: string): string => text.toLowerCase().replace(/\s+/g, '');

/** `file:new-doc` has its texts at `command.file.newDoc`. */
function namesOf(id: string): string {
  const [group, name] = id.split(':');
  const key = `command.${group}.${name.replace(/-(\w)/g, (_, letter: string) => letter.toUpperCase())}`;
  const texts = NAME_LANGUAGES.flatMap((locale) => ['label', 'registryLabel', 'tooltip'].map((part) => textIn(locale, `${key}.${part}`)));
  return searchable([...texts, COMMAND_ALIASES[id]].filter(Boolean).join('\n'));
}

/**
 * The search of all commands. The first button of the toolbar and Ctrl+/ open it.
 *
 * It finds a command by its name in Korean or English, by its name in Word and Google Docs, by its menu, its keys or
 * its id. It shows where the command is in the menus.
 */
export class CommandPalette {
  private overlay: HTMLDivElement | null = null;
  private input: HTMLInputElement | null = null;
  private list: HTMLDivElement | null = null;
  private rows: Row[] = [];
  private shown: Row[] = [];
  private selected = 0;
  private onKey: ((event: KeyboardEvent) => void) | null = null;

  constructor(
    private registry: CommandRegistry,
    private dispatcher: CommandDispatcher,
  ) {}

  /** With `anchor`, the search opens at this button. Otherwise it is in the middle of the window. */
  open(anchor?: HTMLElement): void {
    if (this.overlay) return;
    this.rows = this.readRows();

    this.overlay = document.createElement('div');
    this.overlay.className = 'cp-overlay';

    const panel = document.createElement('div');
    panel.className = 'cp-panel';
    panel.setAttribute('role', 'dialog');
    panel.setAttribute('aria-label', t('ui.tbSearch.label'));
    if (anchor) {
      const at = anchor.getBoundingClientRect();
      this.overlay.classList.add('at-button');
      placeAtStart(panel, at, 480);
      panel.style.top = `${at.top - 6}px`;
    }

    const field = document.createElement('div');
    field.className = 'cp-input-wrap';
    const icon = document.createElement('span');
    icon.className = 'icon icon-find';
    icon.setAttribute('aria-hidden', 'true');

    this.input = document.createElement('input');
    this.input.type = 'text';
    this.input.className = 'cp-input';
    this.input.placeholder = t('dialog.commandPalette.input.placeholder');
    this.input.setAttribute('aria-label', t('dialog.commandPalette.input.placeholder'));
    this.input.setAttribute('role', 'combobox');
    this.input.setAttribute('aria-expanded', 'true');
    this.input.setAttribute('aria-controls', 'cp-list');
    this.input.setAttribute('aria-autocomplete', 'list');
    this.input.autocomplete = 'off';
    this.input.spellcheck = false;
    field.append(icon, this.input);

    this.list = document.createElement('div');
    this.list.className = 'cp-list';
    this.list.id = 'cp-list';
    this.list.setAttribute('role', 'listbox');
    this.list.setAttribute('aria-label', t('ui.tbSearch.label'));
    panel.append(field, this.list);
    this.overlay.append(panel);
    document.body.append(this.overlay);
    this.show(this.rows);
    void this.addNames();

    this.input.addEventListener('input', () => this.show(this.find(this.input!.value)));

    this.onKey = (event) => {
      // No key of the search goes to the text of the document.
      event.stopPropagation();
      if (event.isComposing) return;
      if (event.key === 'Escape') this.close();
      else if (event.key === 'ArrowDown') this.select(this.selected + 1);
      else if (event.key === 'ArrowUp') this.select(this.selected - 1);
      else if (event.key === 'Enter') this.run(this.selected);
      else if (event.key !== 'Tab') return;
      event.preventDefault();
    };
    document.addEventListener('keydown', this.onKey, true);
    this.overlay.addEventListener('mousedown', (event) => {
      if (event.target === this.overlay) this.close();
    });
    this.input.focus();
  }

  close(): void {
    if (this.onKey) document.removeEventListener('keydown', this.onKey, true);
    this.onKey = null;
    this.overlay?.remove();
    this.overlay = null;
    this.input = null;
    this.list = null;
  }

  isOpen(): boolean {
    return this.overlay !== null;
  }

  /** All commands. Those of a menu come first, in the order of the menus. */
  private readRows(): Row[] {
    const places = new Map<string, { place: string; icon: string; order: number }>();
    for (const item of document.querySelectorAll<HTMLElement>('#menu-bar .md-item[data-cmd]')) {
      const id = item.dataset.cmd!;
      if (places.has(id)) continue;
      const menu = item.closest('.menu-item')?.querySelector('.menu-title')?.textContent ?? '';
      const sub = item.closest('.md-sub')?.querySelector(':scope > .md-label')?.textContent ?? '';
      const icon = item.querySelector('.md-icon')?.className.match(/\bicon-[\w-]+/)?.[0] ?? '';
      places.set(id, { place: [menu, sub].filter(Boolean).join(' › '), icon, order: places.size });
    }
    return this.registry.getAllIds()
      .map((id) => ({ id, def: this.registry.get(id)!, at: places.get(id) }))
      .sort((left, right) => (left.at?.order ?? Infinity) - (right.at?.order ?? Infinity) || 0)
      .map(({ id, def, at }) => ({
        id,
        label: def.label,
        keys: def.shortcutLabel ?? '',
        place: at?.place ?? '',
        icon: at?.icon ?? '',
        names: namesOf(id),
      }));
  }

  /** At the start of the program only the texts of the current language load. The names in Korean and in English come here. */
  private async addNames(): Promise<void> {
    if (NAME_LANGUAGES.every(hasCatalog)) return;
    await Promise.allSettled(NAME_LANGUAGES.map(loadCatalog));
    if (!this.input) return;
    for (const row of this.rows) row.names = namesOf(row.id);
    if (this.input.value) this.show(this.find(this.input.value));
  }

  /** The command with this exact name comes first, then these letters in the name, in another name, and in the menu, the keys or the id. */
  private find(query: string): Row[] {
    const wanted = searchable(query);
    if (!wanted) return this.rows;
    const has = (text: string): boolean => searchable(text).includes(wanted);
    const rank = (row: Row): number => {
      if (searchable(row.label) === wanted) return 0;
      if (has(row.label)) return 1;
      if (row.names.includes(wanted)) return 2;
      return [row.place, row.id, row.keys, formatShortcutLabel(row.keys)].some(has) ? 3 : 4;
    };
    return this.rows.map((row) => ({ row, at: rank(row) })).filter(({ at }) => at < 4)
      .sort((left, right) => left.at - right.at).map(({ row }) => row);
  }

  private show(rows: Row[]): void {
    this.shown = rows;
    this.selected = 0;
    const list = this.list!;
    if (rows.length === 0) {
      const empty = document.createElement('div');
      empty.className = 'cp-empty';
      empty.textContent = t('dialog.commandPalette.empty.text');
      list.replaceChildren(empty);
      this.input!.removeAttribute('aria-activedescendant');
      return;
    }
    list.replaceChildren(...rows.map((row, index) => this.rowElement(row, index)));
    list.scrollTop = 0;
    this.select(0);
  }

  private rowElement(row: Row, index: number): HTMLElement {
    const element = document.createElement('div');
    element.className = 'cp-item';
    element.id = `cp-item-${index}`;
    element.setAttribute('role', 'option');
    const enabled = this.dispatcher.isEnabled(row.id);
    if (!enabled) element.setAttribute('aria-disabled', 'true');
    const part = (className: string, text: string): HTMLElement => {
      const span = document.createElement('span');
      span.className = className;
      span.textContent = text;
      return span;
    };
    element.append(part(`icon ${row.icon}`, ''), part('cp-item-label', row.label));
    if (row.place) element.append(part('cp-item-place', row.place));
    if (row.keys) element.append(part('cp-item-shortcut', formatShortcutLabel(row.keys)));
    element.addEventListener('mousedown', (event) => {
      event.preventDefault();
      this.run(index);
    });
    element.addEventListener('mousemove', () => {
      if (this.selected !== index) this.select(index, false);
    });
    return element;
  }

  private select(index: number, scroll = true): void {
    const count = this.shown.length;
    if (count === 0 || !this.list) return;
    this.selected = (index + count) % count;
    for (const element of this.list.querySelectorAll('.cp-item--selected')) {
      element.classList.remove('cp-item--selected');
      element.setAttribute('aria-selected', 'false');
    }
    const element = this.list.children[this.selected];
    element.classList.add('cp-item--selected');
    element.setAttribute('aria-selected', 'true');
    this.input!.setAttribute('aria-activedescendant', element.id);
    if (scroll) element.scrollIntoView({ block: 'nearest' });
  }

  private run(index: number): void {
    const row = this.shown[index];
    if (!row || !this.dispatcher.isEnabled(row.id)) return;
    this.close();
    this.dispatcher.dispatch(row.id);
  }
}
