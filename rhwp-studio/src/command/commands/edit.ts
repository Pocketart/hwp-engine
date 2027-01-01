import type { CommandDef, CommandServices, EditorContext } from '../types';
import { FieldEditDialog } from '@/ui/field-edit-dialog';
import { FindDialog, navigateToSearchHit } from '@/ui/find-dialog';
import { openPasteSpecialDialog } from '@/ui/paste-choice';
import { GotoDialog } from '@/ui/goto-dialog';
import { HistoryDialog } from '@/ui/history-dialog';
import { CompareDialog } from '@/ui/compare-dialog';
import { CompareSessionStore } from '@/compare/session';
import { canExecuteFormatPaste } from '../format-paste-availability';

import { t } from '../../i18n/index.ts';
/** 검색 대화상자 싱글톤 — 열려 있으면 재사용 */
let findDialogInstance: FindDialog | null = null;
/** 싱글톤: 문서 이력 관리 대화상자 */
let historyDialogInstance: HistoryDialog | null = null;
/** 싱글톤: 두 파일 문서 비교 대화상자 */
let compareDialogInstance: CompareDialog | null = null;
/** 비교/이력 공용 세션 스토어 */
let compareSessionStore: CompareSessionStore | null = null;

/** The next or the previous result of the last search, also without the dialog. */
function findAgain(services: CommandServices, forward: boolean): void {
  if (findDialogInstance?.isOpen()) {
    if (forward) findDialogInstance.findNext();
    else findDialogInstance.findPrev();
    return;
  }
  const ih = services.getInputHandler();
  if (!ih || !FindDialog.lastQuery) return;
  // The last result is still selected. The one before it starts before this selection.
  const pos = (forward ? null : ih.getSelection()?.start) ?? ih.getCursorPosition();
  const hit = services.wasm.searchText(
    FindDialog.lastQuery, pos.sectionIndex, pos.paragraphIndex, pos.charOffset, forward, FindDialog.lastCaseSensitive,
    // [#3865] The dialog also finds text in cells.
    true,
  );
  navigateToSearchHit(ih, hit);
}

/** These keys delete text of the body or of a cell. A header, a note and a form have their own caret. */
const inText = (ctx: EditorContext): boolean => ctx.hasDocument && !ctx.isFormMode && !ctx.inHeaderFooter && !ctx.inNote;

export const editCommands: CommandDef[] = [
  {
    id: 'edit:undo',
    label: t('command.edit.undo.label'),
    icon: 'icon-undo',
    shortcutLabel: 'Ctrl+Z',
    canExecute: (ctx) => ctx.hasDocument && ctx.canUndo,
    execute(services) {
      services.getInputHandler()?.performUndo();
    },
  },
  {
    id: 'edit:redo',
    label: t('command.edit.redo.label'),
    icon: 'icon-redo',
    shortcutLabel: 'Ctrl+Shift+Z',
    canExecute: (ctx) => ctx.hasDocument && ctx.canRedo,
    execute(services) {
      services.getInputHandler()?.performRedo();
    },
  },
  {
    id: 'edit:cut',
    label: t('command.edit.cut.label'),
    icon: 'icon-cut',
    shortcutLabel: 'Ctrl+X',
    canExecute: (ctx) => ctx.hasDocument && !ctx.isFormMode && (ctx.hasSelection || ctx.inPictureObjectSelection || ctx.inTableObjectSelection),
    execute(services) {
      services.getInputHandler()?.performCut();
    },
  },
  {
    id: 'edit:copy',
    label: t('command.edit.copy.label'),
    icon: 'icon-copy',
    shortcutLabel: 'Ctrl+C',
    canExecute: (ctx) => ctx.hasDocument && (ctx.hasSelection || ctx.inPictureObjectSelection || ctx.inTableObjectSelection || ctx.inCellSelectionMode),
    execute(services) {
      services.getInputHandler()?.performCopy();
    },
  },
  {
    id: 'edit:copy-plain',
    label: t('command.edit.copyPlain.label'),
    icon: 'icon-copy',
    shortcutLabel: 'Ctrl+Shift+C',
    canExecute: (ctx) => ctx.hasDocument && (ctx.hasSelection || ctx.inPictureObjectSelection || ctx.inTableObjectSelection || ctx.inCellSelectionMode),
    execute(services) {
      services.getInputHandler()?.performCopyPlain();
    },
  },
  {
    id: 'edit:paste',
    label: t('command.edit.paste.label'),
    icon: 'icon-paste',
    shortcutLabel: 'Ctrl+V',
    canExecute: (ctx) => ctx.hasDocument && !ctx.isFormMode,
    execute(services) {
      services.getInputHandler()?.performPaste();
    },
  },
  {
    id: 'edit:paste-plain',
    label: t('command.edit.pastePlain.label'),
    icon: 'icon-paste',
    shortcutLabel: 'Ctrl+Shift+V',
    canExecute: (ctx) => ctx.hasDocument && !ctx.isFormMode,
    execute(services) {
      services.getInputHandler()?.performPaste('plain');
    },
  },
  {
    id: 'edit:paste-match',
    label: t('command.edit.pasteMatch.label'),
    icon: 'icon-paste-match',
    shortcutLabel: 'Ctrl+Alt+Shift+V',
    canExecute: (ctx) => ctx.hasDocument && !ctx.isFormMode,
    execute(services) {
      services.getInputHandler()?.performPaste('match');
    },
  },
  {
    id: 'edit:paste-special',
    opensDialog: true,
    label: t('command.edit.pasteSpecial.label'),
    icon: 'icon-paste',
    shortcutLabel: 'Ctrl+Alt+V',
    canExecute: (ctx) => ctx.hasDocument && !ctx.isFormMode,
    execute(services) {
      const ih = services.getInputHandler();
      openPasteSpecialDialog(ih?.canPasteCells() ?? false, (mode) => ih?.performPaste(mode));
    },
  },
  {
    id: 'edit:format-copy',
    label: t('command.edit.formatCopy.label'),
    icon: 'icon-format-copy',
    shortcutLabel: 'Alt+C',
    canExecute: (ctx) => ctx.hasDocument,
    execute(services) {
      services.getInputHandler()?.performFormatCopy();
    },
  },
  {
    id: 'edit:format-paste',
    label: t('command.edit.formatPaste.label'),
    icon: 'icon-format-copy',
    canExecute: canExecuteFormatPaste,
    execute(services) {
      services.getInputHandler()?.performFormatPaste();
    },
  },
  {
    id: 'edit:delete',
    label: t('command.edit.delete.label'),
    icon: 'icon-delete',
    shortcutLabel: 'Ctrl+E',
    canExecute: (ctx) => ctx.hasDocument && !ctx.isFormMode && (ctx.hasSelection || ctx.inCellSelectionMode || ctx.inPictureObjectSelection || ctx.inTableObjectSelection),
    execute(services) {
      services.getInputHandler()?.performDelete();
    },
  },
  {
    id: 'edit:delete-word',
    label: t('command.edit.deleteWord.label'),
    shortcutLabel: 'Ctrl+Delete',
    canExecute: inText,
    execute(services) { services.getInputHandler()?.deletePart('word'); },
  },
  {
    id: 'edit:delete-line',
    label: t('command.edit.deleteLine.label'),
    canExecute: inText,
    execute(services) { services.getInputHandler()?.deletePart('line'); },
  },
  {
    id: 'edit:delete-line-end',
    label: t('command.edit.deleteLineEnd.label'),
    shortcutLabel: 'Alt+Y',
    canExecute: inText,
    execute(services) { services.getInputHandler()?.deletePart('line-end'); },
  },
  {
    id: 'edit:select-all',
    label: t('command.edit.selectAll.label'),
    icon: 'icon-select-all',
    shortcutLabel: 'Ctrl+A',
    canExecute: (ctx) => ctx.hasDocument,
    execute(services) {
      services.getInputHandler()?.performSelectAll();
    },
  },
  {
    id: 'edit:find',
    opensDialog: true,
    label: t('command.edit.find.label'),
    icon: 'icon-find',
    shortcutLabel: 'Ctrl+F',
    canExecute: (ctx) => ctx.hasDocument,
    execute(services) {
      if (findDialogInstance && findDialogInstance.isOpen()) {
        findDialogInstance.focusInput();
        return;
      }
      findDialogInstance = new FindDialog(services, 'find');
      findDialogInstance.show();
    },
  },
  {
    id: 'edit:find-replace',
    opensDialog: true,
    label: t('command.edit.findReplace.label'),
    icon: 'icon-find-replace',
    shortcutLabel: 'Ctrl+F2',
    canExecute: (ctx) => ctx.hasDocument,
    execute(services) {
      if (findDialogInstance && findDialogInstance.isOpen()) {
        findDialogInstance.switchMode('replace');
        findDialogInstance.focusInput();
        return;
      }
      findDialogInstance = new FindDialog(services, 'replace');
      findDialogInstance.show();
    },
  },
  {
    id: 'edit:find-again',
    label: t('command.edit.findAgain.label'),
    shortcutLabel: 'Ctrl+L',
    canExecute: (ctx) => ctx.hasDocument,
    execute: (services) => findAgain(services, true),
  },
  {
    id: 'edit:find-previous',
    label: t('command.edit.findPrevious.label'),
    canExecute: (ctx) => ctx.hasDocument,
    execute: (services) => findAgain(services, false),
  },
  {
    id: 'edit:compare-documents',
    opensDialog: true,
    label: t('command.edit.compareDocuments.label'),
    shortcutLabel: 'Alt+Shift+V',
    canExecute: () => true,
    execute(services) {
      if (!compareSessionStore) {
        compareSessionStore = new CompareSessionStore(services.eventBus);
      }
      if (historyDialogInstance?.isOpen()) historyDialogInstance.hide();
      if (compareDialogInstance && compareDialogInstance.isOpen()) return;
      compareDialogInstance = new CompareDialog(services, compareSessionStore);
      compareDialogInstance.show();
    },
  },
  {
    id: 'edit:document-history',
    opensDialog: true,
    label: t('command.edit.documentHistory.label'),
    shortcutLabel: 'Ctrl+Alt+Shift+H',
    canExecute: () => true,
    execute(services) {
      if (!compareSessionStore) {
        compareSessionStore = new CompareSessionStore(services.eventBus);
      }
      if (compareDialogInstance?.isOpen()) compareDialogInstance.hide();
      if (historyDialogInstance && historyDialogInstance.isOpen()) {
        return;
      }
      historyDialogInstance = new HistoryDialog(services, compareSessionStore);
      historyDialogInstance.show();
    },
  },
  {
    id: 'edit:goto',
    opensDialog: true,
    label: t('command.edit.goto.label'),
    shortcutLabel: 'Alt+G',
    canExecute: (ctx) => ctx.hasDocument,
    execute(services) {
      const dialog = new GotoDialog(services);
      dialog.show();
    },
  },
  {
    id: 'field:edit',
    opensDialog: true,
    label: t('command.field.edit.registryLabel'),
    shortcutLabel: 'Ctrl+M,K',
    canExecute: (ctx) => ctx.hasDocument && !ctx.isFormMode && ctx.inField,
    execute(services) {
      const ih = services.getInputHandler();
      if (!ih) return;
      const fi = (ih as any).getFieldInfo?.();
      console.log('[field:edit] fieldInfo:', fi);
      if (!fi || fi.fieldId == null) return;
      const props = services.wasm.getClickHereProps(fi.fieldId);
      console.log('[field:edit] props:', props);
      if (!props.ok) return;

      const dialog = new FieldEditDialog();
      const restoreEditorFocus = () => {
        requestAnimationFrame(() => {
          (ih as any).updateCaret?.();
          ih.focus();
        });
      };
      dialog.onApply = (newProps) => {
        console.log('[field:edit] apply:', newProps);
        try {
          // [Task #2377] 누름틀 속성 갱신은 안내문 텍스트를 바꿀 수 있다(문자 수 변경) —
          // snapshot 으로 라우팅(일반 모드 전용 커맨드). 실패 시 throw 로 엔트리 생성을 막는다.
          ih.executeOperation({
            kind: 'snapshot',
            operationType: 'updateFieldProps',
            operation: (wasm) => {
              const result = wasm.updateClickHereProps(
                fi.fieldId, newProps.guide, newProps.memo, newProps.name, newProps.editable,
              );
              if (!result.ok) throw new Error('updateClickHereProps not ok');
              return ih.getCursorPosition();
            },
          });
          // [Task #2370] 수동 emit 제거 — 라우터의 'full' refresh(afterEdit)가 이미
          // 'document-mutated'/'document-changed' 를 emit 한다(insert:field 와 동형).
        } catch (err) {
          console.warn('[field:edit] 누름틀 고치기 실패:', err);
        }
      };
      dialog.onClose = restoreEditorFocus;
      dialog.showWith({
        guide: props.guide ?? '',
        memo: props.memo ?? '',
        name: props.name ?? '',
        editable: props.editable ?? true,
      });
    },
  },
  {
    id: 'field:remove',
    label: t('command.field.remove.registryLabel'),
    canExecute: (ctx) => ctx.hasDocument && !ctx.isFormMode && ctx.inField,
    execute(services) {
      const ih = services.getInputHandler();
      if (ih) (ih as any).confirmRemoveCurrentField?.();
    },
  },
];
