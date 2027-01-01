/** 도구 > 차례 만들기: what the table of contents collects, and how its lines look. */
import type { TableOfContentsOptions } from '@/core/contents';
import { openFormDialog } from './form-dialog';
import { checkField, choiceField, make, section, selectField } from './panel-controls';
import { t } from '../i18n/index.ts';

const LEVELS = ['1', '2', '3', '4', '5', '6', '7', '8', '9', '10'] as const;
/** The line between a heading and its page number. 0 is no line. */
const LEADERS = ['0', '1', '2', '3', '4', '5', '6', '7'] as const;

export function openContentsDialog(styles: readonly string[], create: (options: TableOfContentsOptions) => void): void {
  const on = { headings: true, outline: true, byStyle: false, titleMarks: false, tables: false, pictures: false, equations: false, links: true };
  const chosen = new Set<string>();
  let levels = 3;
  let leader = 3;
  let autoTabRight = false;

  const check = (name: keyof typeof on, label: string): HTMLElement => {
    const field = checkField({ label, onChange: (value) => { on[name] = value; sync(); } });
    field.set(on[name]);
    return field.element;
  };
  const headings = check('headings', t('dialog.contents.headings'));
  const sources = make('fieldset', 'contents-sources');
  const levelField = selectField({
    label: t('dialog.contents.levels'),
    choices: LEVELS.map((level) => [level, level === '1' ? level : `1 – ${level}`] as const),
    onChange: (value) => { levels = Number(value); },
  });
  levelField.set('3');
  const list = make('div', 'check-list');
  list.setAttribute('role', 'group');
  list.setAttribute('aria-label', t('dialog.contents.styles'));
  // The engine writes the names with a semicolon between them.
  list.append(...styles.filter((name) => !name.includes(';')).map((name) => checkField({
    label: name,
    onChange: (value) => { if (value) chosen.add(name); else chosen.delete(name); sync(); },
  }).element));
  sources.append(check('outline', t('dialog.contents.outline')), levelField.element, check('byStyle', t('dialog.contents.styles')), list, check('titleMarks', t('dialog.contents.marks')));

  const leaderField = selectField({
    label: t('dialog.contents.leader'),
    choices: LEADERS.map((value) => [value, t(`option.diagonalLineTypeOptions.${value}`)] as const),
    onChange: (value) => { leader = Number(value); },
  });
  leaderField.set('3');
  const tab = choiceField<'right' | 'auto'>({
    label: t('dialog.contents.tab'),
    choices: [{ value: 'right', text: t('dialog.contents.tab.right') }, { value: 'auto', text: t('dialog.contents.tab.auto') }],
    onChange: (value) => { autoTabRight = value === 'auto'; sync(); },
  });
  tab.set('right');
  const links = check('links', t('dialog.contents.links'));
  const noLinks = make('p', 'sp-note', t('dialog.contents.noLinks'));
  const error = make('p', 'form-dialog-error');
  error.setAttribute('role', 'alert');

  function read(): TableOfContentsOptions {
    const names = on.headings && on.byStyle ? [...chosen] : [];
    const outline = on.headings && on.outline;
    const titleMarks = on.headings && on.titleMarks;
    return {
      headings: outline || titleMarks || names.length > 0, outline, levels, styles: names, titleMarks,
      tables: on.tables, pictures: on.pictures, equations: on.equations,
      leader: autoTabRight ? 0 : leader, autoTabRight, links: on.links,
    };
  }
  function sync(): void {
    sources.disabled = !on.headings;
    levelField.select.disabled = !on.outline;
    list.hidden = !on.byStyle;
    leaderField.select.disabled = autoTabRight;
    // As in Hancom's program, a list from styles or codes has no links.
    const { styles: names = [], titleMarks = false } = read();
    const without = names.length > 0 || titleMarks;
    links.querySelector('input')!.disabled = without;
    noLinks.hidden = !without;
    error.textContent = '';
  }
  sync();

  openFormDialog({
    title: t('dialog.contents.title'),
    width: 420,
    confirmText: t('dialog.contents.create'),
    parts: [
      section(t('dialog.contents.lists'), headings, sources, check('tables', t('command.insert.contentsTables.label')),
        check('pictures', t('command.insert.contentsPictures.label')), check('equations', t('dialog.contents.equations'))),
      section(t('dialog.contents.tab'), tab.element, leaderField.element),
      links, noLinks, error,
    ],
    confirm: () => {
      const options = read();
      if (!options.headings && !options.tables && !options.pictures && !options.equations) {
        error.textContent = t('dialog.contents.nothing');
        return false;
      }
      create(options);
    },
  });
}
