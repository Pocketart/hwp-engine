/** 편집 > 정렬: what a sort compares, and how. */
import { SORT_KINDS, type SortKey, type SortKind, type SortOptions } from '@/core/sort';
import type { Separator, SeparatorKind } from '@/core/table-text';
import { openFormDialog } from './form-dialog';
import { checkField, grid, make, numberField, selectField, textField } from './panel-controls';
import { t } from '../i18n/index.ts';

const KEYS = 3;
const SEPARATORS = [
  ['tab', 'dialog.textToTable.tab'], ['comma', 'dialog.textToTable.comma'], ['space', 'dialog.tableToText.space'], ['characters', 'dialog.sort.sign'],
] as const satisfies readonly (readonly [SeparatorKind, string])[];
const IS_DATE: ReadonlySet<SortKind> = new Set(['date', 'dateDown']);
const LONGEST = 24;

export interface SortRequest { keys: SortKey[]; options: SortOptions; separator: Separator; join: boolean }

interface SortDialog {
  /** Only lines of text have separators. Rows have cells. */
  lines: boolean;
  /** The text of each field in the first line. */
  fields(separator: Separator, join: boolean): string[];
  /** It returns false if the dialog must stay open. */
  apply(request: SortRequest): boolean;
}

export function openSortDialog({ lines, fields, apply }: SortDialog): void {
  const separator: Separator = { kind: 'tab', text: '' };
  const options: SortOptions = { backwards: false, finalFirst: false, firstYear: 1930, thisYear: new Date().getFullYear() };
  let join = true;
  // The first key of a table is the first column. Lines of text have a field only with a separator.
  const keys: { field: number | null; kind: SortKind }[] = Array.from({ length: KEYS }, (_, key) => ({ field: key > 0 ? null : lines ? 0 : 1, kind: 'letters' }));

  const error = make('p', 'form-dialog-error');
  error.setAttribute('role', 'alert');
  const kinds = SORT_KINDS.map((kind) => [kind, t(`dialog.sort.${kind}`)] as const);
  const rows = keys.map((key, index) => {
    const number = String(index + 1);
    const field = selectField<string>({
      label: t('dialog.sort.key', { number }),
      choices: [],
      onChange: (value) => { key.field = value === '' ? null : Number(value); refresh(); },
    });
    const kind = selectField<SortKind>({ label: t('dialog.sort.kind'), choices: kinds, onChange: (value) => { key.kind = value; refresh(); } });
    kind.select.setAttribute('aria-label', `${t('dialog.sort.key', { number })}, ${t('dialog.sort.kind')}`);
    return { field, kind, row: grid(field.element, kind.element) };
  });
  const year = numberField({ label: t('dialog.sort.firstYear'), min: 1000, max: 9999, digits: 0, onChange: (value) => { options.firstYear = value; } });
  const sign = textField({ label: t('dialog.textToTable.text'), max: 20, onChange: (value) => { separator.text = value; showFields(); } });

  /** The places that a key can have. The text of the first line says what is in a field. */
  const showFields = (): void => {
    error.textContent = '';
    const found = fields(separator.kind === 'characters' ? separator : { kind: separator.kind }, join);
    const choices = found.map((text, index) => {
      const short = text.trim().length > LONGEST ? `${text.trim().slice(0, LONGEST)}…` : text.trim();
      const name = t('dialog.sort.field', { number: String(index + 1) });
      return [String(index + 1), short ? `${name} (${short})` : name] as const;
    });
    rows.forEach(({ field }, index) => {
      const key = keys[index];
      if (key.field !== null && key.field > choices.length) key.field = index > 0 ? null : lines ? 0 : 1;
      const all: (readonly [string, string])[] = [...(index > 0 ? [['', t('dialog.sort.none')] as const] : []), ...(lines ? [['0', t('dialog.sort.line')] as const] : []), ...choices];
      field.select.replaceChildren(...all.map(([value, text]) => new Option(text, value)));
      field.set(key.field === null ? '' : String(key.field));
    });
    refresh();
  };
  const refresh = (): void => {
    rows.forEach(({ field, kind }, index) => {
      // A later key works only after the one before it.
      field.select.disabled = index > 0 && keys[index - 1].field === null;
      if (field.select.disabled && keys[index].field !== null) { keys[index].field = null; field.set(''); }
      kind.select.disabled = keys[index].field === null;
      kind.set(keys[index].kind);
    });
    year.disable(!keys.some((key) => key.field !== null && IS_DATE.has(key.kind)));
  };

  const divided = selectField<SeparatorKind>({
    label: t('dialog.sort.separator'),
    choices: SEPARATORS.map(([value, key]) => [value, t(key)] as const),
    onChange: (value) => { separator.kind = value; sign.element.hidden = value !== 'characters'; showFields(); },
  });
  divided.set(separator.kind);
  sign.element.hidden = true;
  const joined = checkField({ label: t('dialog.sort.join'), onChange: (on) => { join = on; showFields(); } });
  joined.set(join);
  const backwards = checkField({ label: t('dialog.sort.backwards'), onChange: (on) => { options.backwards = on; } });
  const finalFirst = checkField({ label: t('dialog.sort.finalFirst'), onChange: (on) => { options.finalFirst = on; } });
  year.set(options.firstYear);
  showFields();

  openFormDialog({
    title: t('dialog.sort.title'),
    confirmText: t('dialog.sort.run'),
    width: 440,
    parts: [
      ...rows.map(({ row }) => row),
      ...(lines ? [divided.element, sign.element, joined.element] : []),
      make('h3', 'sp-heading', t('dialog.sort.options')), backwards.element, finalFirst.element, year.element, error,
    ],
    confirm: () => {
      if (lines && separator.kind === 'characters' && !separator.text && keys.some((key) => key.field)) { error.textContent = t('dialog.textToTable.needText'); return false; }
      year.flush();
      const chosen = keys.flatMap(({ field, kind }) => (field === null ? [] : [{ field, kind }]));
      return apply({ keys: chosen, options, separator: separator.kind === 'characters' ? { ...separator } : { kind: separator.kind }, join });
    },
  });
}
