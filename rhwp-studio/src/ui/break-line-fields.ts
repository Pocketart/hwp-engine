/** 자동으로 나뉜 표의 경계선 설정: the line of a table where a page ends and where the next one starts. */
import type { BorderLineInfo } from '@/core/types';
import { LINE_KINDS, LINE_WIDTHS } from '../core/line-choices.ts';
import { checkField, colorField, make, selectField, type Field } from './panel-controls.ts';
import { t } from '../i18n/index.ts';

/** The first line that a person gets with the check box */
const NEW_LINE: BorderLineInfo = { type: 1, width: 1, color: '#000000' };

/** `null`: the cells keep their own line. */
export function breakLineFields(onChange: (line: BorderLineInfo | null) => void): Field<BorderLineInfo | null> {
  let line: BorderLineInfo | null = null;
  let last = NEW_LINE;
  const change = (values: Partial<BorderLineInfo>): void => { show({ ...last, ...values }); onChange(line); };
  const on = checkField({ label: t('ui.objectPanel.breakLine'), onChange: (checked) => { show(checked ? last : null); onChange(line); } });
  const kind = selectField<string>({
    label: t('ui.pagePanel.line.kind'),
    choices: LINE_KINDS.map(([value, name]) => [value, t(`ui.pagePanel.line.${name}`)] as const),
    onChange: (value) => change({ type: Number(value) }),
  });
  const width = selectField<string>({
    label: t('ui.pagePanel.line.width'),
    choices: LINE_WIDTHS.map((mm, index) => [String(index), `${mm} mm`] as const),
    onChange: (value) => change({ width: Number(value) }),
  });
  const color = colorField({ label: t('ui.pagePanel.line.color'), onChange: (value) => change({ color: value ?? '#000000' }) });
  const fields = make('div', 'break-line-fields');
  fields.append(kind.element, width.element, color.element);
  const element = make('div', 'break-line');
  element.append(on.element, fields);

  function show(value: BorderLineInfo | null): void {
    line = value;
    if (value) last = value;
    on.set(!!value);
    fields.hidden = !value;
    kind.set(String(last.type));
    width.set(String(last.width));
    color.set(last.color);
  }
  show(null);
  return { element, set: show };
}
