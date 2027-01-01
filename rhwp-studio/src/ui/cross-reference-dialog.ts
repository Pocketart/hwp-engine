/** 입력 > 상호 참조: the kind of target, what the reference shows, and the target. */
import type { ReferenceContent, ReferenceKind, ReferenceTarget } from '@/core/references';
import type { WasmBridge } from '@/core/wasm-bridge';
import { findTargets, sameTarget } from '@/core/reference-list';
import { ModalDialog } from './dialog';
import { checkField, grid, make, selectField } from './panel-controls';
import { t } from '../i18n/index.ts';

/** The kinds in the order of Hancom's program, with the words for them */
const KINDS = [
  ['table', 'dialog.eraseCodes.kind.table'], ['picture', 'dialog.eraseCodes.kind.picture'], ['equation', 'dialog.eraseCodes.kind.equation'],
  ['footnote', 'dialog.eraseCodes.kind.footnote'], ['endnote', 'dialog.eraseCodes.kind.endnote'], ['heading', 'dialog.crossReference.heading'],
  ['bookmark', 'dialog.eraseCodes.kind.bookmark'],
] as const satisfies readonly (readonly [ReferenceKind, string])[];

const NUMBERS = {
  table: 'dialog.eraseCodes.kind.tableNumber', picture: 'dialog.eraseCodes.kind.pictureNumber', equation: 'dialog.eraseCodes.kind.equationNumber',
  footnote: 'dialog.eraseCodes.kind.footnoteNumber', endnote: 'dialog.eraseCodes.kind.endnoteNumber',
  heading: 'dialog.crossReference.headingNumber', bookmark: 'dialog.crossReference.bookmarkName',
} as const;

function nameOf(kind: ReferenceKind, content: ReferenceContent): string {
  if (content === 'page') return t(`dialog.crossReference.page.${kind}`);
  if (content === 'number') return t(NUMBERS[kind]);
  if (content === 'position') return t('dialog.crossReference.position');
  return t(`dialog.crossReference.text.${kind === 'heading' || kind === 'bookmark' ? kind : 'caption'}`);
}

/** A long report has hundreds of targets. The list makes the next rows when a person scrolls to its end. */
const ROWS = 200;

/** The next reference usually has the same kind as the last one. */
const last: { kind: ReferenceKind; content: Partial<Record<ReferenceKind, ReferenceContent>>; link: boolean } = { kind: 'table', content: {}, link: true };

/** It puts the reference into the text. It returns false if the target is not there any more. */
export type InsertReference = (target: ReferenceTarget, content: ReferenceContent, link: boolean) => boolean;

class CrossReferenceDialog extends ModalDialog {
  private targets: ReferenceTarget[];
  private rows: ReferenceTarget[] = [];
  private chosen: ReferenceTarget | undefined;
  private readonly search = make('input', 'sp-input');
  private readonly list = make('ul', 'sp-list ref-list');
  private readonly note = make('p', 'sp-note');
  private readonly error = make('p', 'form-dialog-error');
  private content!: ReturnType<typeof selectField<ReferenceContent>>;

  constructor(private readonly wasm: WasmBridge, private readonly insert: InsertReference) {
    super(t('dialog.crossReference.title'), 480);
    this.targets = wasm.getReferenceTargets();
    const has = (kind: ReferenceKind): boolean => this.targets.some((one) => one.kind === kind);
    if (!has(last.kind)) last.kind = KINDS.find(([kind]) => has(kind))?.[0] ?? last.kind;
  }

  protected createBody(): HTMLElement {
    const kind = selectField<ReferenceKind>({
      label: t('dialog.crossReference.kind'),
      choices: KINDS.map(([value, key]) => [value, t(key)] as const),
      onChange: (value) => { last.kind = value; this.search.value = ''; this.chosen = undefined; this.showRows(); },
    });
    kind.set(last.kind);
    this.content = selectField<ReferenceContent>({
      label: t('dialog.crossReference.content'), choices: [], onChange: (value) => { last.content[last.kind] = value; },
    });
    const link = checkField({ label: t('dialog.crossReference.link'), onChange: (on) => { last.link = on; } });
    link.set(last.link);

    const { search, list, note, error } = this;
    const title = make('h3', 'sp-heading', t('dialog.crossReference.target'));
    title.id = 'cross-reference-targets';
    list.id = 'cross-reference-list';
    list.tabIndex = 0;
    list.setAttribute('role', 'listbox');
    list.setAttribute('aria-labelledby', title.id);
    search.type = 'text';
    search.placeholder = t('dialog.crossReference.search');
    search.autocomplete = 'off';
    for (const [name, value] of Object.entries({ role: 'combobox', 'aria-label': search.placeholder, 'aria-controls': list.id, 'aria-expanded': 'true', 'aria-autocomplete': 'list' })) search.setAttribute(name, value);
    error.setAttribute('role', 'alert');
    search.addEventListener('input', () => this.showRows());
    list.addEventListener('click', (event) => {
      const row = (event.target as Element).closest('li');
      if (row) this.choose([...list.children].indexOf(row));
    });
    list.addEventListener('dblclick', () => this.dialog.querySelector<HTMLButtonElement>('.dialog-btn-primary')!.click());
    list.addEventListener('scroll', () => { if (list.scrollTop + list.clientHeight > list.scrollHeight - 200) this.addRows(); }, { passive: true });

    const body = make('div', 'form-dialog');
    body.append(grid(kind.element, this.content.element), title, search, list, note, link.element, error);
    this.showRows();
    return body;
  }

  show(): void {
    super.show();
    const insert = this.dialog.querySelector('.dialog-btn-primary')!;
    insert.textContent = t('dialog.compose.insert');
    insert.toggleAttribute('disabled', !this.chosen);
    this.scrollToChosen();
    this.search.focus();
  }

  /** Shows the targets of the kind that have the words of the search. */
  private showRows(): void {
    this.error.textContent = '';
    this.rows = findTargets(this.targets, last.kind, this.search.value);
    this.list.replaceChildren();
    const any = this.rows.length > 0;
    this.list.hidden = !any;
    this.note.hidden = any;
    this.note.textContent = any ? '' : t(this.search.value.trim() ? 'ui.findPanel.nothing' : 'dialog.crossReference.none');
    const at = this.chosen ? this.rows.indexOf(this.chosen) : -1;
    this.addRows(Math.max(ROWS, at + 1));
    this.choose(Math.max(0, at));
  }

  private addRows(count = ROWS): void {
    const from = this.list.childElementCount;
    this.list.append(...this.rows.slice(from, from + count).map((target, index) => {
      const row = make('li', 'sp-row');
      row.id = `cross-reference-${from + index}`;
      row.setAttribute('role', 'option');
      if (target.level > 1) row.style.paddingInlineStart = `${8 + (target.level - 1) * 16}px`;
      const name = make('span', 'sp-row-name');
      if (target.number) name.append(make('strong', '', target.number), ' ');
      name.append(target.text || (target.kind === 'endnote' || target.kind === 'bookmark' ? '' : t('dialog.crossReference.noText')));
      row.append(name);
      if (target.page) row.append(make('span', 'ref-page', t('ui.findPanel.page', { p1: target.page })));
      return row;
    }));
  }

  private choose(index: number): void {
    this.list.querySelector('[aria-selected="true"]')?.setAttribute('aria-selected', 'false');
    this.chosen = this.rows[index];
    const row = this.list.children[index];
    row?.setAttribute('aria-selected', 'true');
    for (const element of [this.search, this.list]) {
      if (row) element.setAttribute('aria-activedescendant', row.id); else element.removeAttribute('aria-activedescendant');
    }
    this.dialog?.querySelector('.dialog-btn-primary')?.toggleAttribute('disabled', !row);
    const { kind } = last;
    const contents = this.chosen?.contents ?? [];
    this.content.select.replaceChildren(...contents.map((one) => new Option(nameOf(kind, one), one)));
    this.content.select.disabled = contents.length === 0;
    const wanted = last.content[kind];
    if (wanted && contents.includes(wanted)) this.content.set(wanted);
  }

  private scrollToChosen(): void {
    this.list.querySelector('[aria-selected="true"]')?.scrollIntoView({ block: 'nearest' });
  }

  protected shouldConfirmOnEnter(target: HTMLElement): boolean { return target === this.search; }

  protected onDialogKey(event: KeyboardEvent): boolean {
    const inSearch = event.target === this.search;
    if (!inSearch && event.target !== this.list) return false;
    const now = this.chosen ? this.rows.indexOf(this.chosen) : 0;
    const page = Math.max(1, Math.floor(this.list.clientHeight / 34) - 1);
    const steps: Record<string, number> = { ArrowDown: 1, ArrowUp: -1, PageDown: page, PageUp: -page, ...(inSearch ? {} : { Home: -now, End: this.rows.length }) };
    const step = steps[event.key];
    if (step === undefined || this.rows.length === 0) return false;
    const next = Math.min(this.rows.length - 1, Math.max(0, now + step));
    if (next >= this.list.childElementCount) this.addRows(next + 1 - this.list.childElementCount + page);
    this.choose(next);
    this.scrollToChosen();
    return true;
  }

  protected onConfirm(): boolean {
    if (!this.chosen) return false;
    // An edit can move the target while the dialog is open.
    this.targets = this.wasm.getReferenceTargets();
    const target = sameTarget(this.targets, this.chosen);
    const content = this.content.select.value as ReferenceContent;
    if (target?.contents.includes(content) && this.insert(target, content, last.link)) {
      last.content[last.kind] = content;
      return true;
    }
    this.chosen = target;
    this.showRows();
    this.error.textContent = t('dialog.crossReference.changed');
    return false;
  }
}

export function openCrossReferenceDialog(wasm: WasmBridge, insert: InsertReference): void {
  new CrossReferenceDialog(wasm, insert).show();
}
