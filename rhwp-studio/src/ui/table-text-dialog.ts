/** 표 > 문자열을 표로 and 표를 문자열로: what divides the text of two cells. */
import type { Separator, SeparatorKind } from '@/core/table-text';
import { openFormDialog } from './form-dialog';
import { checkField, make, selectField, textField } from './panel-controls';
import { t } from '../i18n/index.ts';

const TO_TABLE = [
  ['auto', 'dialog.textToTable.auto'], ['tab', 'dialog.textToTable.tab'], ['comma', 'dialog.textToTable.comma'], ['spaces', 'dialog.textToTable.spaces'],
  ['lines', 'dialog.textToTable.lines'], ['characters', 'dialog.textToTable.characters'], ['word', 'dialog.textToTable.word'],
] as const satisfies readonly (readonly [SeparatorKind, string])[];
const TO_TEXT = [
  ['tab', 'dialog.textToTable.tab'], ['comma', 'dialog.textToTable.comma'], ['space', 'dialog.tableToText.space'], ['word', 'dialog.tableToText.word'],
] as const satisfies readonly (readonly [SeparatorKind, string])[];

const NEEDS_TEXT: ReadonlySet<SeparatorKind> = new Set(['characters', 'word']);

/** `apply` returns false if the dialog must stay open. */
function openSeparatorDialog(title: string, label: string, kinds: readonly (readonly [SeparatorKind, string])[], more: HTMLElement[], apply: (separator: Separator) => boolean): void {
  const separator: Separator = { kind: kinds[0][0], text: '' };
  const error = make('p', 'form-dialog-error');
  error.setAttribute('role', 'alert');
  const text = textField({ label: t('dialog.textToTable.text'), max: 40, onChange: (value) => { separator.text = value; error.textContent = ''; } });
  text.element.hidden = true;
  const kind = selectField<SeparatorKind>({
    label,
    choices: kinds.map(([value, key]) => [value, t(key)] as const),
    onChange: (value) => {
      separator.kind = value;
      error.textContent = '';
      text.element.hidden = !NEEDS_TEXT.has(value);
      if (!text.element.hidden) text.element.querySelector('input')?.focus();
    },
  });
  kind.set(separator.kind);
  openFormDialog({
    title,
    confirmText: t('dialog.textToTable.convert'),
    parts: [kind.element, text.element, ...more, error],
    confirm: () => {
      if (!NEEDS_TEXT.has(separator.kind)) return apply({ kind: separator.kind });
      if (!separator.text) { error.textContent = t('dialog.textToTable.needText'); return false; }
      return apply({ ...separator });
    },
  });
}

export function openTextToTableDialog(apply: (separator: Separator, keep: boolean) => boolean): void {
  let keep = false;
  const field = checkField({ label: t('dialog.textToTable.keep'), onChange: (on) => { keep = on; } });
  openSeparatorDialog(t('dialog.textToTable.title'), t('dialog.textToTable.separator'), TO_TABLE, [field.element], (separator) => apply(separator, keep));
}

export function openTableToTextDialog(apply: (separator: Separator) => boolean): void {
  openSeparatorDialog(t('dialog.tableToText.title'), t('dialog.textToTable.separator'), TO_TEXT, [], apply);
}
