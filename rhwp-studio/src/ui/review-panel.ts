/** The comments of the document in the panel at the right, with the functions for a review: 메모, 문서 이력, 문서 비교. */
import type { CommandServices } from '@/command/types';
import type { PluginSidePanelSpec } from '@/plugin/types';
import { formatMemoDate, type MemoInfo } from '../core/memo-editor.ts';
import { goToPlace } from './go-to-place.ts';
import { livePanel } from './live-panel.ts';
import { lostReferences, textAround } from './lost-references.ts';
import { commandButtons, make, section } from './panel-controls.ts';
import { t } from '../i18n/index.ts';

export const REVIEW_PANEL_ID = 'review';

export function reviewPanel(services: CommandServices, dispatch: (command: string, params?: Record<string, unknown>) => void, enabled: (command: string) => boolean): PluginSidePanelSpec {
  const { wasm } = services;
  return livePanel(services, dispatch, {
    id: REVIEW_PANEL_ID,
    title: t('ui.panels.review'),
    events: ['picture-object-selection-changed', 'table-object-selection-changed', 'cursor-rect-updated', 'references-updated'],
    build: () => {
      let memos: MemoInfo[] = [];
      let shown = '';
      const list = make('ul', 'sp-comments');
      const note = make('p', 'sp-note', t('ui.reviewPanel.none'));
      const insert = commandButtons([{ id: 'insert:memo-here', text: t('command.insert.comment.label') }], dispatch);
      const others = commandButtons([
        { id: 'edit:document-history', text: t('command.edit.documentHistory.label') }, { id: 'edit:compare-documents', text: t('command.edit.compareDocuments.label') },
      ], dispatch);
      const go = (memo: MemoInfo): void => {
        const place = wasm.getMemoTarget(memo);
        if (place) services.getInputHandler()?.focusMemoRange(place.start, place.end, place.rect);
      };
      const card = (memo: MemoInfo): HTMLElement => {
        const element = make('li', memo.parentId === null ? 'sp-comment' : 'sp-comment sp-reply');
        const text = make('button', 'sp-comment-text');
        text.type = 'button';
        const head = make('span', 'sp-comment-head');
        head.append(make('strong', '', memo.author || t('ui.reviewPanel.nobody')), make('span', '', formatMemoDate(memo.date)));
        text.append(head, make('span', 'sp-comment-body', memo.text));
        text.addEventListener('click', () => go(memo));
        element.append(text);
        if (memo.editable) {
          const tools = make('span', 'sp-comment-tools');
          for (const [compose, key] of [...(memo.parentId === null ? [['reply', 'reply']] : []), ['update', 'edit'], ['remove', 'delete']]) {
            const button = make('button', 'sp-link', t(`ui.reviewPanel.${key}`));
            button.type = 'button';
            button.addEventListener('click', () => { if (compose !== 'remove') go(memo); dispatch('insert:comment', { memoId: memo.id, compose }); });
            tools.append(button);
          }
          element.append(tools);
        }
        return element;
      };
      const references = commandButtons([
        { id: 'insert:cross-reference', text: t('command.insert.crossReference.label') }, { id: 'insert:references-update', text: t('command.insert.referencesUpdate.label') },
      ], dispatch);
      const lostNote = make('p', 'sp-note');
      const lostList = make('ul', 'sp-list sp-lost');
      let shownLost = '';
      let changed = true;
      for (const name of ['document-changed', 'document-mutated', 'history-jumped', 'document-swapped', 'references-updated']) services.eventBus.on(name, () => { changed = true; });
      const showLost = (): void => {
        // A move of the caret changes no reference.
        if (!changed) return;
        changed = false;
        const { total, lost } = lostReferences.of(wasm);
        const around = lost.map((one) => textAround(wasm, one));
        const now = JSON.stringify([total > 0, lost, around]);
        if (now === shownLost) return;
        shownLost = now;
        lostNote.textContent = lost.length ? t('ui.reviewPanel.lost') : t(total ? 'ui.reviewPanel.noneLost' : 'toast.references.none');
        lostList.replaceChildren(...lost.map(({ place, start }, index) => {
          const row = make('li');
          const button = make('button', 'sp-result');
          button.type = 'button';
          const [before, found, after] = around[index];
          const words = make('span', 'sp-result-text');
          words.append(before, make('mark', '', found), after);
          button.append(words);
          button.addEventListener('click', () => {
            const ih = services.getInputHandler();
            if (ih) goToPlace(ih, wasm, place, start);
          });
          row.append(button);
          return row;
        }));
      };
      const body = make('div', 'sp-body');
      body.append(section(t('ui.reviewPanel.comments'), insert, note, list), section(t('dialog.eraseCodes.kind.crossReference'), references, lostNote, lostList), section(t('ui.reviewPanel.documents'), others));
      return {
        parts: [body],
        refresh: () => {
          for (const buttons of [insert, references, others]) buttons.refresh(enabled);
          showLost();
          memos = wasm.getMemos();
          const text = JSON.stringify(memos);
          if (text === shown) return;
          shown = text;
          note.hidden = memos.length > 0;
          // A reply stands below its comment.
          const threads = memos.filter((memo) => memo.parentId === null).flatMap((memo) => [memo, ...memos.filter((one) => one.parentId === memo.id)]);
          list.replaceChildren(...threads.map(card));
        },
      };
    },
  });
}
