/** Commands of Hancom's program for the document as a whole and for special text at the caret. */
import type { CommandDef, CommandServices, EditorContext } from '../types';
import type { DocumentPosition } from '@/core/types';
import type { WasmBridge } from '@/core/wasm-bridge';
import { CONTROL_CODE_KINDS } from '@/core/control-code-kinds';
import { countText } from '@/core/document-counts';
import { downloadBlob } from '@/core/download';
import { dateOfCode } from '@/core/hwp-constants';
import { openOverlapDialog, openRubyDialog, type OverlapChoice, type RubyChoice } from '@/ui/compose-dialogs';
import { openDocumentInfoDialog } from '@/ui/document-info-dialog';
import { openEraseCodesDialog } from '@/ui/erase-codes-dialog';
import { openMemoShapeDialog } from '@/ui/memo-shape-dialog';
import { showCommandFailure } from '@/ui/failure-toast';
import { showToast } from '@/ui/toast';
import { keptTextRange, textRange } from '../text-place';
import { insertHfField } from './page';
import { getLocale, t } from '../../i18n/index.ts';

const hasDocument = (ctx: EditorContext): boolean => ctx.hasDocument;
const inText = (ctx: EditorContext): boolean => ctx.hasDocument && ctx.isEditable && !ctx.isFormMode && !ctx.inHeaderFooter && !ctx.inNote
  && !ctx.inCellSelectionMode && !ctx.inPictureObjectSelection && !ctx.inTableObjectSelection;

/** One step of undo. `operation` returns the new place of the caret, or null if it changed nothing. */
function change(services: CommandServices, actionId: string, operation: (wasm: WasmBridge) => DocumentPosition | null): void {
  const ih = services.getInputHandler();
  if (!ih) return;
  const { cursor } = ih as unknown as { cursor: { clearSelection(): void } };
  try {
    ih.executeOperation({
      kind: 'snapshot',
      operationType: actionId.split(':')[1],
      operation: (wasm) => {
        const at = operation(wasm);
        // The selected text is away, and its end is no place of the new text.
        if (at) cursor.clearSelection();
        return at;
      },
      meta: { actionId, domain: 'field', refresh: 'full', dirtyScope: 'document' },
    });
  } catch (error) {
    const label = documentToolCommands.find((command) => command.id === actionId)?.label ?? actionId;
    showCommandFailure(label, error);
  }
}

function showDocumentInfo(services: CommandServices, first: 'summary' | 'counts'): void {
  const { wasm } = services;
  const ih = services.getInputHandler();
  if (!ih) return;
  openDocumentInfoDialog({
    first,
    summary: wasm.getDocumentSummary(),
    counts: { ...countText(wasm.getDocumentText()), pages: wasm.pageCount, ...wasm.getObjectCount() },
    apply: (changes) => change(services, 'file:document-info', (doc) => {
      const at = ih.getCursorPosition();
      doc.setDocumentSummary(changes);
      return at;
    }),
  });
}

/** Puts a control of one place at the caret. The dialog starts with the selected text, and the control replaces it. */
function compose<T>(services: CommandServices, actionId: string, open: (text: string, apply: (choice: T) => void) => void,
  put: (wasm: WasmBridge, at: NonNullable<ReturnType<typeof textRange>>['place'], choice: T) => void): void {
  const found = keptTextRange(services);
  if (!found) { showToast({ message: t('toast.oneParagraph') }); return; }
  open(found()!.text, (choice) => {
    const range = found();
    if (!range) { showToast({ message: t('toast.documentChanged') }); return; }
    change(services, actionId, (wasm) => {
      range.remove(wasm);
      put(wasm, range.place, choice);
      return { ...range.start, charOffset: range.start.charOffset + 1 };
    });
  });
}

/** 현재 쪽 번호 or 전체 쪽수: a code in the body text, or the field of a header or a footer. */
const pageCode = (id: string, label: string, kind: 'current' | 'total'): CommandDef => ({
  id,
  label,
  // The engine has no such code for the text of a cell or a note yet.
  canExecute: (ctx) => ctx.hasDocument && (ctx.inHeaderFooter || (inText(ctx) && !ctx.inTable)),
  execute(services) {
    if (services.getContext().inHeaderFooter) { insertHfField(services, kind === 'current' ? 1 : 2); return; }
    const range = textRange(services);
    if (!range || range.place.path) return;
    change(services, id, (wasm) => {
      range.remove(wasm);
      wasm.insertPageCode(range.place.section, range.place.para, range.place.offset, kind);
      return { ...range.start, charOffset: range.start.charOffset + 1 };
    });
  },
});

/** Types text at the caret or over a short selection. `code` makes it a code: Hancom's program writes such a text again when it changes. */
function typeText(services: CommandServices, actionId: string, text: string, code?: 'date' | 'fileName'): void {
  const range = textRange(services);
  if (!range) { showToast({ message: t('toast.oneParagraph') }); return; }
  change(services, actionId, (wasm) => {
    const { section, para, path, offset } = range.place;
    const length = [...text].length;
    range.remove(wasm);
    if (path) wasm.insertTextInCellByPath(section, para, path, offset, text);
    else wasm.insertText(section, para, offset, text);
    if (code) wasm.addCodeField(range.place, length, code);
    return { ...range.start, charOffset: range.start.charOffset + length };
  });
}

export const documentToolCommands: CommandDef[] = [
  {
    id: 'file:document-info',
    opensDialog: true,
    label: t('command.file.documentInfo.label'),
    canExecute: hasDocument,
    execute: (services) => showDocumentInfo(services, 'summary'),
  },
  {
    id: 'tool:word-count',
    opensDialog: true,
    label: t('command.tool.wordCount.label'),
    canExecute: hasDocument,
    execute: (services) => showDocumentInfo(services, 'counts'),
  },
  {
    id: 'file:export-text',
    label: t('command.file.exportText.label'),
    canExecute: hasDocument,
    execute(services) {
      // The mark at the start tells the text editor of Windows that the file has Unicode text.
      const name = services.wasm.fileName.replace(/\.[^.]*$/, '') || services.wasm.fileName;
      downloadBlob(new Blob(['\uFEFF', services.wasm.getDocumentText()], { type: 'text/plain;charset=utf-8' }), `${name}.txt`);
    },
  },
  {
    id: 'edit:erase-codes',
    opensDialog: true,
    label: t('command.edit.eraseCodes.label'),
    canExecute: hasDocument,
    execute(services) {
      const counts = new Map<string, number>();
      for (const { kind } of services.wasm.getControlCodes(CONTROL_CODE_KINDS.map(([kind]) => kind))) counts.set(kind, (counts.get(kind) ?? 0) + 1);
      openEraseCodesDialog(counts, (kinds) => change(services, 'edit:erase-codes', (wasm) => {
        if (!wasm.eraseControlCodes(kinds)) return null;
        // The paragraph or the cell of the caret can be away. The start of the document is always there.
        return { sectionIndex: 0, paragraphIndex: 0, charOffset: 0 };
      }));
    },
  },
  {
    id: 'insert:char-overlap',
    opensDialog: true,
    label: t('command.insert.charOverlap.label'),
    canExecute: inText,
    execute: (services) => compose<OverlapChoice>(services, 'insert:char-overlap', (text, apply) => openOverlapDialog(text.replace(/\s/g, '').slice(0, 9), apply),
      (wasm, at, choice) => wasm.insertCharOverlap(at, choice)),
  },
  {
    id: 'insert:ruby',
    opensDialog: true,
    label: t('command.insert.ruby.label'),
    canExecute: inText,
    execute: (services) => compose<RubyChoice>(services, 'insert:ruby', openRubyDialog,
      (wasm, at, choice) => wasm.insertRuby(at, { ...choice, styleId: null })),
  },
  pageCode('insert:current-page', t('command.insert.currentPage.label'), 'current'),
  pageCode('insert:total-pages', t('command.insert.totalPages.label'), 'total'),
  {
    id: 'insert:file-name',
    label: t('command.insert.fileName.label'),
    canExecute: (ctx) => ctx.hasDocument && (ctx.inHeaderFooter || inText(ctx)),
    execute(services) {
      if (services.getContext().inHeaderFooter) insertHfField(services, 3);
      else typeText(services, 'insert:file-name', services.wasm.fileName, 'fileName');
    },
  },
  {
    id: 'insert:date-text',
    label: t('command.insert.dateText.label'),
    canExecute: inText,
    execute: (services) => typeText(services, 'insert:date-text', new Intl.DateTimeFormat(getLocale(), { dateStyle: 'full', timeStyle: 'short' }).format(new Date())),
  },
  {
    id: 'insert:date-code',
    label: t('command.insert.dateCode.label'),
    canExecute: inText,
    execute(services) {
      typeText(services, 'insert:date-code', dateOfCode(new Date()), 'date');
    },
  },
  {
    id: 'insert:memo-shape',
    opensDialog: true,
    label: t('command.insert.memoShape.label'),
    canExecute: (ctx) => ctx.hasDocument && ctx.isEditable && !ctx.isFormMode,
    execute(services) {
      const { wasm } = services;
      const input = services.getInputHandler();
      if (!input) return;
      const { sectionIndex } = input.getCursorPosition();
      const sections = wasm.getSectionCount();
      const opened = JSON.stringify(wasm.getMemoShape(sectionIndex));
      openMemoShapeDialog({
        shape: wasm.getMemoShape(sectionIndex),
        sectionIndex,
        sections,
        apply: (shape, scope) => {
          // After an edit, another section can have this number.
          if (scope === 'section' && (wasm.getSectionCount() !== sections || JSON.stringify(wasm.getMemoShape(sectionIndex)) !== opened)) {
            showToast({ message: t('toast.documentChanged') });
            return;
          }
          change(services, 'insert:memo-shape', (doc) => {
            const at = input.getCursorPosition();
            doc.setMemoShape(scope === 'document' ? null : sectionIndex, shape);
            return at;
          });
        },
      });
    },
  },
];
