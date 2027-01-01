/** 메모 모양: the width, the border and the colors of the comments. */
import { LINE_KINDS } from '@/core/line-choices';
import { MEMO_LINE_WIDTHS, MOST_MEMO_WIDTH_MM, type MemoShape } from '@/core/memo-shape';
import type { PageScope } from '@/core/page-scope';
import { hwpunitToMm, mmToHwpunit } from '@/core/paper';
import { openFormDialog } from './form-dialog';
import { colorField, grid, lengthField, section, selectField } from './panel-controls';
import { t } from '../i18n/index.ts';

export function openMemoShapeDialog(options: {
  shape: MemoShape; sectionIndex: number; sections: number; apply: (shape: MemoShape, scope: PageScope) => void;
}): void {
  const shape = { ...options.shape };
  let scope: PageScope = options.sections > 1 ? 'section' : 'document';
  const width = lengthField({ label: t('dialog.memoShape.width'), max: MOST_MEMO_WIDTH_MM, onChange: (mm) => { shape.width = mmToHwpunit(Math.max(1, mm)); } });
  const kind = selectField({
    label: t('ui.pagePanel.line.kind'),
    choices: LINE_KINDS.map(([value, name]) => [value, t(`ui.pagePanel.line.${name}`)] as const),
    onChange: (value) => { shape.lineType = Number(value); },
  });
  const thickness = selectField({
    label: t('ui.pagePanel.line.width'),
    choices: MEMO_LINE_WIDTHS.map((mm, index) => [String(index), `${mm} mm`] as const),
    onChange: (value) => { shape.lineWidth = Number(value); },
  });
  const color = (label: string, key: 'lineColor' | 'fillColor' | 'activeColor') => {
    const field = colorField({ label, onChange: (value) => { shape[key] = value ?? '#000000'; field.set(shape[key]); } });
    field.set(shape[key]);
    return field.element;
  };
  const target = selectField<PageScope>({
    label: t('ui.pagePanel.scope'),
    choices: [
      ['section', t('ui.pagePanel.scope.section', { p1: options.sectionIndex + 1, p2: options.sections })],
      ['document', t('ui.pagePanel.scope.document')],
    ],
    onChange: (value) => { scope = value; },
  });
  width.set(hwpunitToMm(shape.width));
  kind.set(String(shape.lineType) as (typeof LINE_KINDS)[number][0]);
  thickness.set(String(shape.lineWidth));
  target.set(scope);
  openFormDialog({
    title: t('command.insert.memoShape.label').replace(/\.+$/, ''),
    parts: [
      section(t('dialog.memoShape.size'), grid(width.element)),
      // A kind of line has a long name in some languages, so it has its own row.
      section(t('ui.pagePanel.line'), kind.element, grid(thickness.element, color(t('ui.pagePanel.line.color'), 'lineColor'))),
      section(t('dialog.memoShape.colors'), grid(color(t('dialog.memoShape.fill'), 'fillColor'), color(t('dialog.memoShape.active'), 'activeColor'))),
      ...(options.sections > 1 ? [target.element] : []),
    ],
    confirm: () => {
      width.flush();
      options.apply(shape, scope);
    },
  });
}
