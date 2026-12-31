import type { CommandRegistry } from '@/command/registry';
import { CELL_KEYS, OBJECT_KEYS, styleKeys } from '@/command/hancom-keys';
import { formatShortcutLabel } from '@/engine/navigation-keymap';
import { t } from '../i18n/index.ts';
import { openFormDialog } from './form-dialog';
import { make } from './panel-controls';

interface KeyRow { label: string; keys: string }

/** The list of all keys. It reads the menus and the commands, thus each key is one that works. */
export function openShortcutsDialog(registry: CommandRegistry): void {
  const shown = new Set<string>();
  const ofCommand = (id: string, keys = registry.get(id)?.shortcutLabel): KeyRow[] => {
    const command = registry.get(id);
    if (!command || !keys || shown.has(id)) return [];
    shown.add(id);
    return [{ label: command.label.replace(/\.\.\.$/, ''), keys }];
  };
  const fixed = (key: string, keys: string): KeyRow => ({ label: t(`dialog.shortcuts.${key}`), keys });
  const groups: { title: string; rows: KeyRow[] }[] = [
    {
      title: t('dialog.shortcuts.cells'),
      rows: [
        fixed('cellBlock', 'F5'), fixed('columnBlock', 'F5,F7'), fixed('rowBlock', 'F5,F8'),
        ...Object.entries(CELL_KEYS).flatMap(([key, id]) => ofCommand(id, key.toUpperCase())),
      ],
    },
    {
      title: t('dialog.shortcuts.object'),
      rows: [
        fixed('nextObject', 'Tab'), fixed('previousObject', 'Shift+Tab'),
        ...OBJECT_KEYS.flatMap(([key, id]) => ofCommand(id, key)),
      ],
    },
    { title: t('dialog.shortcuts.erase'), rows: ['edit:delete-word', 'edit:delete-line', 'edit:delete-line-end'].flatMap((id) => ofCommand(id)) },
  ];
  const menus = [...document.querySelectorAll<HTMLElement>('#menu-bar .menu-item')].map((menu) => ({
    title: menu.querySelector('.menu-title')?.textContent?.trim() ?? '',
    rows: [
      ...[...menu.querySelectorAll<HTMLElement>('.md-item[data-cmd]')].flatMap((item) => ofCommand(item.dataset.cmd!)),
      ...(menu.dataset.menu === 'format' ? [fixed('style', styleKeys())] : []),
    ],
  }));
  groups.unshift(...menus);
  const rest = registry.getAllIds().flatMap((id) => ofCommand(id));
  if (rest.length) groups.push({ title: t('dialog.shortcuts.more'), rows: rest });

  const search = make('input', 'sp-input shortcuts-search');
  search.type = 'search';
  search.placeholder = t('dialog.shortcuts.search');
  search.setAttribute('aria-label', search.placeholder);
  const list = make('div', 'shortcuts-list');
  const sections = groups.filter(({ rows }) => rows.length).map(({ title, rows }) => {
    const section = make('section');
    const terms = make('dl');
    const lines = rows.map((row) => {
      const line = make('div');
      const keys = make('dd');
      for (const stroke of formatShortcutLabel(row.keys).split(',')) keys.append(make('kbd', '', stroke));
      line.append(make('dt', '', row.label), keys);
      terms.append(line);
      return { line, text: `${row.label} ${keys.textContent}`.toLowerCase() };
    });
    section.append(make('h3', 'sp-heading', title), terms);
    list.append(section);
    return { section, lines };
  });
  const none = make('p', 'shortcuts-none', t('dialog.shortcuts.none'));
  none.hidden = true;
  list.append(none);
  search.addEventListener('input', () => {
    const words = search.value.trim().toLowerCase();
    for (const { section, lines } of sections) {
      for (const { line, text } of lines) line.hidden = !text.includes(words);
      section.hidden = lines.every(({ line }) => line.hidden);
    }
    none.hidden = sections.some(({ section }) => !section.hidden);
  });
  openFormDialog({ title: t('dialog.shortcuts.title'), width: 620, parts: [search, list], confirm: () => {}, only: true });
}
