/** 차례 and 상호 참조: lists of the headings and the captions, and references to them that stay correct. */
import type { CommandDef, CommandServices, EditorContext } from '../types';
import type { TableOfContentsOptions, TableOfContentsResult } from '@/core/contents';
import type { CrossReferencesUpdated } from '@/core/references';
import type { DocumentPosition } from '@/core/types';
import { afterUpdate, contentsAt, sumOfUpdates } from '@/core/contents-place';
import { hyperlinkTarget } from '@/core/hyperlink';
import { openContentsDialog } from '@/ui/contents-dialog';
import { openCrossReferenceDialog } from '@/ui/cross-reference-dialog';
import { lostReferences } from '@/ui/lost-references';
import { REVIEW_PANEL_ID } from '@/ui/review-panel';
import { showToast } from '@/ui/toast';
import { oneStep } from '../one-step';
import { keptCaret, keptTextRange } from '../text-place';
import { t } from '../../i18n/index.ts';

const canChange = (ctx: EditorContext): boolean => ctx.hasDocument && ctx.isEditable && !ctx.isFormMode;
const inText = (ctx: EditorContext): boolean => canChange(ctx) && !ctx.inHeaderFooter && !ctx.inNote
  && !ctx.inCellSelectionMode && !ctx.inPictureObjectSelection && !ctx.inTableObjectSelection;
const inBody = (ctx: EditorContext): boolean => inText(ctx) && !ctx.inTable;
const say = (message: string): void => showToast({ message });

/** The caret after the table of contents: there the text goes on. */
function below(wasm: CommandServices['wasm'], { section, para, endPara }: TableOfContentsResult): DocumentPosition {
  const next = endPara + 1 < wasm.getParagraphCount(section) ? endPara + 1 : para;
  return { sectionIndex: section, paragraphIndex: next, charOffset: 0 };
}

function insertContents(services: CommandServices, actionId: string, label: string, pos: DocumentPosition, options: TableOfContentsOptions): void {
  let result: TableOfContentsResult | undefined;
  oneStep(services, actionId, label, (wasm) => {
    result = wasm.createTableOfContents(pos.sectionIndex, pos.paragraphIndex, pos.charOffset, options);
    return result.ok ? below(wasm, result) : null;
  });
  if (result && !result.ok) say(t(result.reason === 'noTargets' ? 'toast.contents.noTargets' : 'toast.insideField'));
}

/** One click: a list with the usual options at the caret */
const quickList = (id: string, label: string, options: TableOfContentsOptions): CommandDef => ({
  id,
  label,
  canExecute: inBody,
  execute(services) {
    const pos = services.getInputHandler()?.getCursorPosition();
    // A text box is in a paragraph of the body text, and the engine makes no list in it.
    if (!pos || pos.parentParaIndex !== undefined) { say(t('toast.contents.bodyOnly')); return; }
    insertContents(services, id, label, pos, options);
  },
});

/** The table of contents of the menu, or the one with the caret. Without one there, all of them. */
function updateContents(services: CommandServices, label: string, params?: Record<string, unknown>): void {
  const ih = services.getInputHandler();
  if (!ih) return;
  const all = services.wasm.getTablesOfContents();
  if (all.length === 0) { say(t('toast.contents.none')); return; }
  const here = all.find(({ fieldId }) => fieldId === params?.fieldId) ?? contentsAt(all, ih.getCursorPosition());
  const results: TableOfContentsResult[] = [];
  oneStep(services, 'insert:contents-update', label, (wasm) => {
    let pos = ih.getCursorPosition();
    for (const { fieldId } of here ? [here] : all) {
      // An update before this one can move the place.
      const before = wasm.getTablesOfContents().find((one) => one.fieldId === fieldId);
      const result = wasm.updateTableOfContents(fieldId);
      results.push(result);
      if (before && result.ok) pos = afterUpdate(pos, before, result.endPara);
    }
    const { added, changed, removed } = sumOfUpdates(results);
    return added + changed + removed > 0 ? pos : null;
  });
  if (results.length === 0) return;
  const { added, changed, removed, skipped, refused } = sumOfUpdates(results);
  const lines = refused === results.length ? [] : [added + changed + removed === 0
    ? t('toast.contents.current') : t('toast.contents.updated', { p1: added, p2: changed, p3: removed })];
  if (skipped.length) lines.push(t('toast.contents.skipped', { p1: skipped.length, p2: skipped.slice(0, 3).join(', ') + (skipped.length > 3 ? ', …' : '') }));
  if (refused) lines.push(t('toast.contents.unknownFormat'));
  say(lines.join('\n'));
}

function insertReference(services: CommandServices, label: string): void {
  const range = keptTextRange(services);
  if (!range) { say(t('toast.oneParagraph')); return; }
  openCrossReferenceDialog(services.wasm, (target, content, link) => {
    const now = range();
    if (!now) { say(t('toast.documentChanged')); return true; }
    let reason: string | undefined;
    oneStep(services, 'insert:cross-reference', label, (wasm) => {
      const result = wasm.insertCrossReference({ place: hyperlinkTarget(now.start), offset: now.start.charOffset, atCaret: true, target, content, link });
      if (!result.ok) { reason = result.reason; return null; }
      const length = [...result.text].length;
      now.remove(wasm, length);
      return { ...now.start, charOffset: now.start.charOffset + length };
    });
    if (reason === 'insideField') say(t('toast.insideField'));
    return reason === undefined || reason === 'insideField';
  });
}

function updateReferences(services: CommandServices, label: string): void {
  const ih = services.getInputHandler();
  if (!ih) return;
  let result: CrossReferencesUpdated | undefined;
  oneStep(services, 'insert:references-update', label, (wasm) => {
    const pos = ih.getCursorPosition();
    result = wasm.updateCrossReferences();
    return result.changed > 0 ? pos : null;
  });
  if (!result) return;
  const { total, changed, unresolved } = result;
  if (total === 0) { say(t('toast.references.none')); return; }
  lostReferences.keep(services.wasm, unresolved);
  services.eventBus.emit('references-updated');
  const lines = [t('toast.references.updated', { p1: changed, p2: total })];
  if (unresolved.length) {
    lines.push(t('toast.references.lost', { p1: unresolved.length }));
    services.eventBus.emit('side-panel-toggle', REVIEW_PANEL_ID, true);
  }
  say(lines.join('\n'));
}

const define = (def: Omit<CommandDef, 'execute'> & { run(services: CommandServices, label: string, params?: Record<string, unknown>): void }): CommandDef => {
  const { run, ...rest } = def;
  return { ...rest, execute: (services, params) => run(services, rest.label, params) };
};

export const contentsCommands: CommandDef[] = [
  quickList('insert:contents', t('command.insert.contents.label'), {}),
  quickList('insert:contents-tables', t('command.insert.contentsTables.label'), { headings: false, tables: true }),
  quickList('insert:contents-pictures', t('command.insert.contentsPictures.label'), { headings: false, pictures: true }),
  define({
    id: 'tool:contents',
    opensDialog: true,
    label: t('command.tool.contents.label'),
    canExecute: inBody,
    run(services, label) {
      const caret = keptCaret(services);
      if (!caret || caret()?.parentParaIndex !== undefined) { say(t('toast.contents.bodyOnly')); return; }
      openContentsDialog(services.wasm.getStyleList().map(({ name }) => name), (options) => {
        const pos = caret();
        if (pos) insertContents(services, 'tool:contents', label, pos, options);
        else say(t('toast.documentChanged'));
      });
    },
  }),
  define({ id: 'insert:contents-update', label: t('command.insert.contentsUpdate.label'), canExecute: canChange, run: updateContents }),
  define({ id: 'insert:cross-reference', opensDialog: true, label: t('command.insert.crossReference.label'), canExecute: inText, run: insertReference }),
  define({ id: 'insert:references-update', label: t('command.insert.referencesUpdate.label'), canExecute: canChange, run: updateReferences }),
];
