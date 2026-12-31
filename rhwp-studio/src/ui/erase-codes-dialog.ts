import { openFormDialog } from './form-dialog';
import { checkField, make } from './panel-controls';
import { CONTROL_CODE_KINDS } from '@/core/control-code-kinds';
import { t } from '../i18n/index.ts';

/** 편집 > 조판 부호 지우기: the kinds of control codes that the document has, with their numbers. */
export function openEraseCodesDialog(counts: ReadonlyMap<string, number>, erase: (kinds: string[]) => void): void {
  const chosen = new Set<string>();
  const found = CONTROL_CODE_KINDS.filter(([kind]) => counts.get(kind));
  const fields = found.map(([kind, name]) => ({
    kind,
    field: checkField({
      label: t('dialog.eraseCodes.choice', { p1: t(`dialog.eraseCodes.kind.${name}`), p2: counts.get(kind)! }),
      onChange: (on) => { if (on) chosen.add(kind); else chosen.delete(kind); sync(); },
    }),
  }));
  const all = make('button', 'dialog-btn');
  all.type = 'button';
  const sync = (): void => { all.textContent = t(chosen.size === found.length ? 'dialog.eraseCodes.none' : 'dialog.eraseCodes.all'); };
  all.addEventListener('click', () => {
    const on = chosen.size < found.length;
    for (const { kind, field } of fields) { field.set(on); if (on) chosen.add(kind); else chosen.delete(kind); }
    sync();
  });
  sync();
  const list = make('div', 'check-list');
  list.append(...fields.map(({ field }) => field.element));
  openFormDialog({
    title: t('dialog.eraseCodes.title'),
    width: 460,
    confirmText: found.length ? t('dialog.eraseCodes.erase') : undefined,
    parts: found.length
      ? [make('h3', 'sp-heading', t('dialog.eraseCodes.which')), list, all]
      : [make('p', '', t('dialog.eraseCodes.empty'))],
    confirm: () => { if (chosen.size) erase([...chosen]); },
  });
}
