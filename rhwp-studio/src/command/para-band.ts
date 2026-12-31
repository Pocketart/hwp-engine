/** A line across the paragraph of the caret, from its left to its right margin. */
import type { CommandServices } from './types';
import { caretRect } from './page-hide';

const HWPUNIT_PER_PX = 75;
/** Hancom's program draws it as a black rectangle of 1 mm without a border. */
const HEIGHT = 283;

export function insertParaBand(services: CommandServices): void {
  const ih = services.getInputHandler();
  if (!ih) return;
  const pos = ih.getCursorPosition();
  if (pos.parentParaIndex !== undefined) return;
  const { wasm } = services;
  const rect = caretRect(services);
  const page = wasm.getPageInfo(rect?.pageIndex ?? wasm.getPageOfPosition(pos.sectionIndex, pos.paragraphIndex).page ?? 0);
  const columns = page.columns?.length ? page.columns : [{ x: page.bodyLeft, width: page.bodyRight - page.bodyLeft }];
  const column = [...columns].reverse().find((one) => !rect || one.x <= rect.x + 1) ?? columns[0];
  const para = wasm.getParaPropertiesAt(pos.sectionIndex, pos.paragraphIndex);
  const width = column.width - (para.marginLeftPx ?? para.marginLeft ?? 0) - (para.marginRightPx ?? para.marginRight ?? 0);
  ih.executeOperation({
    kind: 'snapshot',
    operationType: 'insertParaBand',
    operation: (doc) => doc.runInBatch(() => {
      const made = doc.createShapeControl({
        sectionIdx: pos.sectionIndex, paraIdx: pos.paragraphIndex, charOffset: pos.charOffset,
        width: Math.max(HEIGHT, Math.round(width * HWPUNIT_PER_PX)), height: HEIGHT,
        horzOffset: 0, vertOffset: 0, shapeType: 'rectangle', treatAsChar: false, textWrap: 'TopAndBottom',
      });
      if (!made.ok) return null;
      doc.setShapeProperties(pos.sectionIndex, made.paraIdx, made.controlIdx, {
        horzRelTo: 'Para', horzAlign: 'Left', horzOffset: 0, vertRelTo: 'Para', vertAlign: 'Top', vertOffset: 0,
        lineType: 0, borderWidth: 0, fillType: 'solid', fillBgColor: 0, fillPatType: -1,
      });
      return pos;
    }),
  });
}
