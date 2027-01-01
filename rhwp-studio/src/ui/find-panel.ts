/**
 * Find and replace in the panel at the right, with a list of all results by page.
 *
 * The small window 찾기 stays. It goes from one result to the next. This panel is for a long document with many results.
 */
import type { CommandServices } from '@/command/types';
import type { PluginSidePanelSpec } from '@/plugin/types';
import { canReplaceOne, excerptOf, findAll, replaceEach, replaceHit, samePlace, type FindOptions, type Hit } from '../core/find-text.ts';
import { readSelectionText } from '../plugin/selection-text.ts';
import { FindDialog, navigateToSearchHit } from './find-dialog.ts';
import { livePanel } from './live-panel.ts';
import { checkField, make, textField } from './panel-controls.ts';
import { t } from '../i18n/index.ts';

export const FIND_PANEL_ID = 'find';

/** The list shows this many results at first, and this many more with each click. */
const PAGE_OF_RESULTS = 200;
const TYPING_PAUSE_MS = 200;
/** After an edit, a long document gets a longer pause. */
const EDIT_PAUSE_MS = 700;
/** A selected text up to this length is the first text to find. */
const MAX_SELECTION = 80;

export function findPanel(services: CommandServices, dispatch: (command: string) => void): PluginSidePanelSpec {
  const { wasm, eventBus } = services;
  const options: FindOptions = { caseSensitive: false, wholeWord: false };
  let query = '';
  let replacement = '';
  let hits: Hit[] = [];
  let current = -1;
  let shown = 0;
  let timer: number | undefined;
  let message = '';

  return livePanel(services, dispatch, {
    id: FIND_PANEL_ID,
    title: t('ui.panels.find'),
    events: [],
    build: () => {
      let open = false;
      const later = (pause: number): void => { window.clearTimeout(timer); timer = window.setTimeout(search, pause); };
      const what = textField({ label: t('ui.findPanel.query'), onChange: (text) => { query = text; message = ''; later(TYPING_PAUSE_MS); } });
      const by = textField({ label: t('ui.findPanel.replacement'), onChange: (text) => { replacement = text; } });
      const field = what.element.querySelector('input')!;
      const caseSensitive = checkField({ label: t('ui.findPanel.caseSensitive'), onChange: (on) => { options.caseSensitive = on; search(); } });
      const wholeWord = checkField({ label: t('ui.findPanel.wholeWord'), onChange: (on) => { options.wholeWord = on; search(); } });
      const button = (key: string, run: () => void): HTMLButtonElement => {
        const element = make('button', 'sp-button', t(`ui.findPanel.${key}`));
        element.type = 'button';
        element.addEventListener('click', run);
        return element;
      };
      const previous = button('previous', () => step(-1));
      const next = button('next', () => step(1));
      const one = button('replace', () => replace());
      const all = button('replaceAll', () => replaceAll());
      const buttons = make('div', 'sp-buttons');
      buttons.append(previous, next, one, all);
      const status = make('p', 'sp-note');
      status.setAttribute('role', 'status');
      const list = make('div', 'sp-results');
      const more = button('more', () => { draw(shown + PAGE_OF_RESULTS); });
      const form = make('div', 'sp-find');
      form.append(what.element, by.element, caseSensitive.element, wholeWord.element, buttons, status);
      const body = make('div', 'sp-body');
      body.append(list, more);

      const search = (): void => {
        window.clearTimeout(timer);
        timer = undefined;
        if (!open || !services.getContext().hasDocument) return;
        const kept = hits[current];
        const before = hits.length;
        try { hits = findAll(wasm, query, options); } catch (error) { console.warn('[find-panel]', error); hits = []; }
        // The number of the last replacement is no longer true after an undo or with another option.
        if (hits.length !== before) message = '';
        FindDialog.lastQuery = query;
        FindDialog.lastCaseSensitive = options.caseSensitive;
        current = kept ? hits.findIndex((hit) => samePlace(hit, kept) && hit.charOffset === kept.charOffset) : -1;
        draw(PAGE_OF_RESULTS);
      };

      const groupOf = (hit: Hit): string => {
        if (hit.area) return t(hit.area === 'header' || hit.area === 'footer' ? 'ui.findPanel.headers' : 'ui.findPanel.notes');
        try {
          const page = wasm.getPageOfPosition(hit.sec, hit.para);
          return page.ok && page.page !== undefined ? t('ui.findPanel.page', { p1: wasm.getPageInfo(page.page).pageNumber ?? page.page + 1 }) : '';
        } catch { return ''; }
      };

      const draw = (count: number): void => {
        shown = Math.min(hits.length, count);
        const groups: HTMLElement[] = [];
        let group = '';
        for (const [index, hit] of hits.slice(0, shown).entries()) {
          const name = groupOf(hit);
          if (groups.length === 0 || name !== group) {
            const heading = make('h3', 'sp-group', name);
            const rows = make('ul', 'sp-list');
            groups.push(heading, rows);
            group = name;
          }
          const [before, found, after] = excerptOf(wasm, hit, query);
          const row = make('button', 'sp-result');
          row.type = 'button';
          row.dataset.index = String(index);
          const text = make('span', 'sp-result-text');
          text.append(before, make('mark', '', found), after);
          row.append(text);
          const line = make('li');
          line.append(row);
          groups[groups.length - 1].append(line);
        }
        list.replaceChildren(...groups);
        more.hidden = shown === hits.length;
        mark(false);
      };

      const mark = (scroll: boolean): void => {
        const rows = list.querySelectorAll<HTMLElement>('.sp-result');
        for (const row of rows) {
          if (row.dataset.index === String(current)) row.setAttribute('aria-current', 'true');
          else row.removeAttribute('aria-current');
        }
        if (scroll) rows[current]?.scrollIntoView({ block: 'nearest' });
        status.textContent = message || (!query ? '' : hits.length === 0 ? t('ui.findPanel.nothing')
          : current < 0 ? t('ui.findPanel.count', { p1: hits.length }) : t('ui.findPanel.position', { p1: current + 1, p2: hits.length }));
        previous.disabled = next.disabled = hits.length === 0;
        const editable = services.getContext().isEditable && !services.getContext().isFormMode;
        one.disabled = !editable || hits.length === 0;
        all.disabled = !editable || hits.length === 0;
      };

      const show = (index: number): void => {
        current = index;
        const hit = hits[index];
        if (hit) {
          if (index >= shown) draw(index + PAGE_OF_RESULTS);
          // The caret cannot go into a header or a note from here. It goes to the place of the note in the text.
          const place = hit.area ? { found: true, sec: hit.sec, para: hit.para, charOffset: 0, length: 0 } : { found: true, ...hit };
          navigateToSearchHit(services.getInputHandler(), place);
        }
        mark(true);
      };
      /** Without a chosen result, the first step goes to the result after the caret. */
      const step = (by: 1 | -1): void => {
        if (timer !== undefined) search();
        if (hits.length === 0) return;
        message = '';
        if (current >= 0) { show((current + by + hits.length) % hits.length); return; }
        const caret = services.getInputHandler()?.getCursorPosition();
        const para = caret?.parentParaIndex ?? caret?.paragraphIndex ?? 0;
        const after = hits.findIndex((hit) => !hit.area && (hit.sec - (caret?.sectionIndex ?? 0) || hit.para - para || (hit.cellPath ? 0 : hit.charOffset - (caret?.charOffset ?? 0))) >= 0);
        show(by > 0 ? Math.max(0, after) : ((after < 0 ? hits.length : after) - 1 + hits.length) % hits.length);
      };

      const change = (operationType: string, apply: (bridge: typeof wasm) => void): boolean => {
        const input = services.getInputHandler();
        if (!input) return false;
        try {
          input.executeOperation({ kind: 'snapshot', operationType, operation: (bridge) => { apply(bridge); return input.getCursorPosition(); } });
          return true;
        } catch (error) { console.warn('[find-panel]', error); return false; }
      };
      const replace = (): void => {
        // An edit moves the results, and the list follows only after a pause. An old place has another text now.
        search();
        const hit = hits[current];
        if (!hit) { step(1); return; }
        if (!canReplaceOne(hit)) { message = t('ui.findPanel.onlyAll'); mark(false); return; }
        const at = current;
        if (!change('replaceText', (bridge) => replaceHit(bridge, hit, replacement))) return;
        current = -1;
        search();
        // The new text can have the old one in it. The next result comes after it.
        const end = hit.charOffset + [...replacement].length;
        const next = hits.findIndex((one, index) => index >= at && !(samePlace(one, hit) && one.charOffset < end));
        if (hits.length > 0) show(Math.max(0, next));
      };
      const replaceAll = (): void => {
        let count = 0;
        if (!change('replaceAll', (bridge) => { count = replaceEach(bridge, query, replacement, options); })) return;
        current = -1;
        search();
        message = t('ui.findPanel.replaced', { p1: count });
        mark(false);
      };

      form.addEventListener('keydown', (event) => {
        if (event.key !== 'Enter' || event.isComposing || !(event.target instanceof HTMLInputElement) || event.target.type === 'checkbox') return;
        event.preventDefault();
        if (event.target === field) step(event.shiftKey ? -1 : 1);
        else replace();
      });
      list.addEventListener('mousedown', (event) => event.preventDefault());
      list.addEventListener('click', (event) => {
        const row = (event.target as Element).closest<HTMLElement>('.sp-result');
        if (!row) return;
        message = '';
        show(Number(row.dataset.index));
      });
      for (const name of ['document-changed', 'history-jumped']) eventBus.on(name, () => { if (open && query) later(EDIT_PAUSE_MS); });
      eventBus.on('document-swapped', () => { hits = []; current = -1; if (open) later(0); });

      return {
        parts: [form, body],
        opened: () => {
          open = true;
          const range = services.getInputHandler()?.getSelection();
          const selected = (range && readSelectionText(wasm, range.start, range.end, MAX_SELECTION)) || undefined;
          const start = selected && !selected.truncated && selected.text && !selected.text.includes('\n') ? selected.text : query || FindDialog.lastQuery;
          query = start;
          options.caseSensitive ||= FindDialog.lastCaseSensitive;
          what.set(start);
          caseSensitive.set(options.caseSensitive);
          search();
          field.focus();
          field.select();
        },
        closed: () => { open = false; window.clearTimeout(timer); timer = undefined; },
        refresh: () => mark(false),
      };
    },
  });
}
