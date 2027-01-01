/** 입력 > 문서 끼워 넣기: the content of a file at the caret. */
import type { CommandDef, CommandServices } from '../types';
import type { ControlPlace, DocumentPosition } from '@/core/types';
import { hyperlinkTarget } from '@/core/hyperlink';
import { keepPlaces } from '@/core/kept-place';
import { openInsertDocumentDialog } from '@/ui/insert-document-dialog';
import { showToast } from '@/ui/toast';
import { oneStep } from '../one-step';
import { t } from '../../i18n/index.ts';

/** The caret for a dialog: call the result just before the change. It is null if an edit changed the paragraph. */
function keptCaret(services: CommandServices): (() => { place: ControlPlace; caret: DocumentPosition } | null) | null {
  const ih = services.getInputHandler();
  if (!ih) return null;
  const caret = ih.getCursorPosition();
  let place: ControlPlace;
  try { place = hyperlinkTarget(caret); } catch { return null; }
  const find = keepPlaces(services.wasm, [place]);
  return () => {
    const by = find();
    return by === null ? null : { place: { ...place, para: place.para + by }, caret };
  };
}

/** The end of the new content. In a cell, `para` is the paragraph of the cell. */
function endOf(place: ControlPlace, section: number, para: number, charOffset: number): DocumentPosition {
  const cellPath = place.cellPath.map(([controlIndex, cellIndex, cellParaIndex]) => ({ controlIndex, cellIndex, cellParaIndex }));
  const inner = cellPath.at(-1);
  if (!inner) return { sectionIndex: section, paragraphIndex: para, charOffset };
  inner.cellParaIndex = para;
  return { sectionIndex: section, paragraphIndex: 0, charOffset, parentParaIndex: place.para, cellPath, ...cellPath[0] };
}

/** Asks for a HWP, HWPX or HWPML file. `use` runs only if the user chooses one. */
function chooseDocumentFile(use: (file: File) => void): void {
  const input = document.createElement('input');
  input.type = 'file';
  input.accept = '.hwp,.hwpx,.hml';
  input.onchange = () => {
    const file = input.files?.[0];
    if (file) use(file);
  };
  input.click();
}

export const insertDocumentCommands: CommandDef[] = [{
  id: 'insert:document',
  label: t('command.insert.document.label'),
  opensDialog: true,
  canExecute: (ctx) => ctx.hasDocument && ctx.isEditable && !ctx.isFormMode && !ctx.inHeaderFooter && !ctx.inNote
    && !ctx.inCellSelectionMode && !ctx.inPictureObjectSelection && !ctx.inTableObjectSelection,
  execute(services) {
    chooseDocumentFile(async (file) => {
      const data = new Uint8Array(await file.arrayBuffer());
      const kept = keptCaret(services);
      const now = kept?.();
      if (!kept || !now) return;
      openInsertDocumentDialog({
        name: file.name,
        inCell: now.place.cellPath.length > 0,
        apply: (keep) => {
          const found = kept();
          if (!found) { showToast({ message: t('toast.documentChanged') }); return; }
          const { place, caret } = found;
          oneStep(services, 'insert:document', t('command.insert.document.label'), (wasm) => {
            const made = wasm.insertDocument(place, caret.charOffset, keep, data);
            if (made.ok) return endOf(place, made.section, made.paraIdx, made.charOffset);
            showToast({ message: t(`toast.insertDocument.${made.problem}`) });
            return null;
          });
        },
      });
    });
  },
}];
