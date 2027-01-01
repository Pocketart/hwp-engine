/** 편집 > 정렬: lines of text or rows of a table in a new order. */
import type { CommandDef, CommandServices } from '../types';
import type { ControlPlace } from '@/core/types';
import type { SortPart, SortRows } from '@/core/sort';
import { keepPlaces } from '@/core/kept-place';
import { openSortDialog } from '@/ui/sort-dialog';
import { showToast } from '@/ui/toast';
import { oneStep } from '../one-step';
import { keptParagraphs, tableAtCaret } from '../paragraph-range';
import { t } from '../../i18n/index.ts';

type Kept = () => SortPart | null;

/** The selected lines. Null if fewer than two lines are selected. */
function keptLines(services: CommandServices): Kept | null {
  const range = keptParagraphs(services);
  const now = range?.();
  const first = now && (now.place.cellPath.at(-1)?.[2] ?? now.place.para);
  if (!range || first === null || first === undefined || now!.endPara === first) return null;
  return () => {
    const found = range();
    return found && { kind: 'lines', range: found, separator: { kind: 'tab' }, join: true };
  };
}

/** The selected block of cells, or the whole table of the caret. An edit in a cell is good, but the table must keep its rows and its columns. */
function keptRows(services: CommandServices): Kept | null {
  const table = tableAtCaret(services);
  if (!table) return null;
  const { place, control } = table;
  const { wasm } = services;
  const block = services.getInputHandler()?.getSelectedCellRange();
  const cells: SortRows['cells'] = block ? [block.startRow, block.startCol, block.endRow, block.endCol] : null;
  const size = (by: number): string => {
    const path = [...place.cellPath, [control, 0, 0]].map(([controlIndex, cellIndex, cellParaIndex]) => ({ controlIndex, cellIndex, cellParaIndex }));
    try { return JSON.stringify(wasm.getTableDimensionsByPath(place.section, place.para + by, JSON.stringify(path))); } catch { return ''; }
  };
  const inCell = (cell: number): ControlPlace => ({ ...place, cellPath: [...place.cellPath, [control, cell, 0]] });
  const before = size(0);
  const { cellCount } = JSON.parse(before || '{"cellCount":1}') as { cellCount: number };
  const find = keepPlaces(wasm, [place, inCell(0), inCell(cellCount - 1)]);
  return () => {
    const by = find();
    return by === null || size(by) !== before ? null : { kind: 'rows', place: { ...place, para: place.para + by }, control, cells };
  };
}

export const sortCommands: CommandDef[] = [{
  id: 'edit:sort',
  label: t('command.edit.sort.label'),
  opensDialog: true,
  canExecute: (ctx) => ctx.hasDocument && ctx.isEditable && !ctx.isFormMode && !ctx.inHeaderFooter && !ctx.inNote && !ctx.inPictureObjectSelection
    && (ctx.hasSelection || ctx.inTable || ctx.inCellSelectionMode || ctx.inTableObjectSelection),
  execute(services) {
    const part = keptLines(services) ?? keptRows(services);
    const now = part?.();
    if (!part || !now) { showToast({ message: t('toast.sort.lines') }); return; }
    const { problem } = services.wasm.getSortInfo(now);
    if (problem) { showToast({ message: t(`toast.sort.${problem}`) }); return; }
    openSortDialog({
      lines: now.kind === 'lines',
      fields: (separator, join) => {
        const found = services.wasm.getSortInfo(now.kind === 'lines' ? { ...now, separator, join } : now);
        return found.problem ? [] : found.fields;
      },
      apply: ({ keys, options, separator, join }) => {
        const found = part();
        if (!found || services.wasm.getSortInfo(found).problem) { showToast({ message: t('toast.documentChanged') }); return true; }
        const caret = services.getInputHandler()!.getCursorPosition();
        oneStep(services, 'edit:sort', t('command.edit.sort.label'), (wasm) => {
          const { moved } = wasm.sortLinesOrRows(found.kind === 'lines' ? { ...found, separator, join } : found, keys, options);
          if (moved === 0) return null;
          // The caret stays in its line of the page, or in its cell. Another text is there now.
          const inCell = found.kind === 'rows' && caret.cellPath ? { paragraphIndex: 0, cellParaIndex: 0, cellPath: caret.cellPath.map((step, depth, path) => (depth === path.length - 1 ? { ...step, cellParaIndex: 0 } : step)) } : {};
          return { ...caret, ...inCell, charOffset: 0 };
        });
        return true;
      },
    });
  },
}];
