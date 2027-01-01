/** 문자열을 표로, 표를 문자열로: a table from lines of text, and lines of text from a table. */
import type { CommandDef, EditorContext } from '../types';
import type { ControlPlace, DocumentPosition } from '@/core/types';
import { openTableToTextDialog, openTextToTableDialog } from '@/ui/table-text-dialog';
import { showToast } from '@/ui/toast';
import { oneStep } from '../one-step';
import { keptParagraphs, keptTable } from '../paragraph-range';
import { t } from '../../i18n/index.ts';

const canChange = (ctx: EditorContext): boolean => ctx.hasDocument && ctx.isEditable && !ctx.isFormMode && !ctx.inHeaderFooter && !ctx.inNote;
const changed = (): boolean => { showToast({ message: t('toast.documentChanged') }); return true; };

/** The start of a paragraph in the list of `place`. */
function startOf(place: ControlPlace, para: number): DocumentPosition {
  const cellPath = place.cellPath.map(([controlIndex, cellIndex, cellParaIndex]) => ({ controlIndex, cellIndex, cellParaIndex }));
  const inner = cellPath.at(-1);
  if (!inner) return { sectionIndex: place.section, paragraphIndex: para, charOffset: 0 };
  inner.cellParaIndex = para;
  return { sectionIndex: place.section, paragraphIndex: 0, charOffset: 0, parentParaIndex: place.para, cellPath, ...cellPath[0] };
}

/** The first cell of a table. */
function firstCell(place: ControlPlace, para: number, control: number): DocumentPosition {
  const host = place.cellPath.length ? { ...place, cellPath: [...place.cellPath.slice(0, -1), [place.cellPath.at(-1)![0], place.cellPath.at(-1)![1], para] as [number, number, number]] } : { ...place, para };
  return startOf({ ...host, cellPath: [...host.cellPath, [control, 0, 0]] }, 0);
}

export const tableTextCommands: CommandDef[] = [
  {
    id: 'table:from-text',
    label: t('command.table.fromText.label'),
    opensDialog: true,
    canExecute: (ctx) => canChange(ctx) && ctx.hasSelection && !ctx.inCellSelectionMode && !ctx.inTableObjectSelection && !ctx.inPictureObjectSelection,
    execute(services) {
      const range = keptParagraphs(services);
      if (!range) { showToast({ message: t('toast.textToTable.noText') }); return; }
      openTextToTableDialog((separator, keep) => {
        const lines = range();
        if (!lines) return changed();
        oneStep(services, 'table:from-text', t('command.table.fromText.label'), (wasm) => {
          const made = wasm.convertTextToTable(lines, separator, keep);
          return firstCell(lines.place, made.paraIdx, made.controlIdx);
        });
        return true;
      });
    },
  },
  {
    id: 'table:to-text',
    label: t('command.table.toText.label'),
    opensDialog: true,
    canExecute: (ctx) => canChange(ctx) && (ctx.inTable || ctx.inTableObjectSelection),
    execute(services) {
      const table = keptTable(services);
      if (!table) return;
      openTableToTextDialog((separator) => {
        const found = table();
        if (!found) return changed();
        oneStep(services, 'table:to-text', t('command.table.toText.label'), (wasm) => startOf(found.place, wasm.convertTableToText(found.place, found.control, separator).paraIdx));
        return true;
      });
    },
  },
];
