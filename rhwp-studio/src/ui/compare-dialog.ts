import type { CommandServices } from '@/command/types';
import { formatDiffLocationCombined } from '@/compare/diff-location-label';
import { compareDocuments } from '@/compare/diff-engine';
import { diffItemHtml } from '@/compare/diff-text';
import type { CompareSessionStore } from '@/compare/session';
import type { CompareOptions, DiffItem, DiffKind } from '@/compare/types';
import { CompareResultWindow } from './compare-result-window';

import { t as i18nText } from '../i18n/index.ts';
import { describeFailure, openFailureReason, UserError } from '../core/user-error';
const DEFAULT_KINDS: DiffKind[] = ['text', 'table', 'shape', 'image', 'chart'];
const DEFAULT_COMPARE_OPTS: CompareOptions = {
  caseSensitive: true,
  ignoreWhitespace: true,
  kinds: DEFAULT_KINDS,
  // 외부 문서 비교는 stable_id 공유를 가정하지 않고 정렬 기반으로 고정.
  strategy: 'alignment',
  anchorTuning: {
    // 문서 비교 전용 프리셋: 앵커 품질을 높여 오정렬 연쇄를 줄인다.
    minTextLen: 22,
    minUniqueChars: 7,
    maxWhitespaceRatio: 0.58,
    minEntropy: 2.05,
  },
  performanceTuning: {
    // UI 프리징 방지: 타임버짓 이후 greedy/fallback 비중을 높인다.
    maxComputeMs: 2200,
    hardSegmentCells: 160000,
  },
};

type CompareFile = {
  bytes: Uint8Array;
  fileName: string;
};

export class CompareDialog {
  private readonly services: CommandServices;
  private readonly compareSessionStore: CompareSessionStore;
  private _open = false;
  private running = false;

  private wrap!: HTMLDivElement;
  private leftFileNameEl!: HTMLSpanElement;
  private rightFileNameEl!: HTMLSpanElement;
  private runBtn!: HTMLButtonElement;
  private openTwoPaneBtn!: HTMLButtonElement;
  private caseSensitiveCheck!: HTMLInputElement;
  private resultMetaEl!: HTMLSpanElement;
  private resultListEl!: HTMLUListElement;

  private leftFile: CompareFile | null = null;
  private rightFile: CompareFile | null = null;
  private resultWindow: CompareResultWindow | null = null;

  constructor(services: CommandServices, compareSessionStore: CompareSessionStore) {
    this.services = services;
    this.compareSessionStore = compareSessionStore;
  }

  isOpen(): boolean {
    return this._open;
  }

  show(): void {
    if (this._open) return;
    this._open = true;
    this.build();
    document.body.appendChild(this.wrap);
  }

  hide(): void {
    this._open = false;
    this.wrap?.remove();
  }

  private build(): void {
    this.wrap = document.createElement('div');
    this.wrap.className = 'compare-dialog doc-compare-dialog';

    const title = document.createElement('div');
    title.className = 'compare-dialog-title';
    const titleText = document.createElement('span');
    titleText.textContent = i18nText('command.edit.compareDocuments.label');
    title.append(titleText);
    const close = document.createElement('button');
    close.className = 'dialog-close';
    close.textContent = '\u00D7';
    close.addEventListener('click', () => this.hide());
    title.appendChild(close);
    this.wrap.appendChild(title);

    const body = document.createElement('div');
    body.className = 'compare-dialog-body';

    const hint = document.createElement('p');
    hint.className = 'history-hint';
    hint.textContent =
      i18nText('dialog.compare.hint.text');
    body.appendChild(hint);

    const leftRow = document.createElement('div');
    leftRow.className = 'compare-row';
    const leftLabel = document.createElement('span');
    leftLabel.className = 'compare-label';
    leftLabel.textContent = i18nText('dialog.compare.leftLabel.text');
    const leftBtn = document.createElement('button');
    leftBtn.className = 'dialog-btn';
    leftBtn.textContent = i18nText('dialog.compare.leftBtn.text');
    this.leftFileNameEl = document.createElement('span');
    this.leftFileNameEl.className = 'compare-file';
    this.leftFileNameEl.textContent = i18nText('dialog.compare.leftFileNameEl.text');
    leftBtn.addEventListener('click', () => void this.pickFile('left'));
    leftRow.append(leftLabel, leftBtn, this.leftFileNameEl);
    body.appendChild(leftRow);

    const rightRow = document.createElement('div');
    rightRow.className = 'compare-row';
    const rightLabel = document.createElement('span');
    rightLabel.className = 'compare-label';
    rightLabel.textContent = i18nText('dialog.compare.rightLabel.text');
    const rightBtn = document.createElement('button');
    rightBtn.className = 'dialog-btn';
    rightBtn.textContent = i18nText('dialog.compare.rightBtn.text');
    this.rightFileNameEl = document.createElement('span');
    this.rightFileNameEl.className = 'compare-file';
    this.rightFileNameEl.textContent = i18nText('dialog.compare.rightFileNameEl.text');
    rightBtn.addEventListener('click', () => void this.pickFile('right'));
    rightRow.append(rightLabel, rightBtn, this.rightFileNameEl);
    body.appendChild(rightRow);

    const optWrap = document.createElement('div');
    optWrap.className = 'compare-options';
    const optRow = document.createElement('div');
    optRow.className = 'compare-strategy-row';
    const caseLabel = document.createElement('label');
    caseLabel.className = 'compare-checkbox';
    this.caseSensitiveCheck = document.createElement('input');
    this.caseSensitiveCheck.type = 'checkbox';
    this.caseSensitiveCheck.id = 'doc-compare-case-sensitive';
    this.caseSensitiveCheck.checked = DEFAULT_COMPARE_OPTS.caseSensitive;
    const caseSpan = document.createElement('span');
    caseSpan.textContent = i18nText('dialog.compare.caseSpan.text');
    caseLabel.append(this.caseSensitiveCheck, caseSpan);
    optRow.appendChild(caseLabel);
    optWrap.appendChild(optRow);
    body.appendChild(optWrap);

    const actions = document.createElement('div');
    actions.className = 'compare-actions';
    this.runBtn = document.createElement('button');
    this.runBtn.className = 'dialog-btn';
    this.runBtn.textContent = i18nText('dialog.compare.runBtn.text');
    this.runBtn.addEventListener('click', () => void this.onRunCompare());
    this.openTwoPaneBtn = document.createElement('button');
    this.openTwoPaneBtn.className = 'dialog-btn';
    this.openTwoPaneBtn.textContent = i18nText('dialog.compare.openTwoPaneBtn.text');
    this.openTwoPaneBtn.disabled = true;
    this.openTwoPaneBtn.addEventListener('click', () => this.openResultWindow());
    actions.append(this.runBtn, this.openTwoPaneBtn);
    body.appendChild(actions);

    const resultsWrap = document.createElement('div');
    resultsWrap.className = 'compare-results';

    const resultTitle = document.createElement('div');
    resultTitle.className = 'compare-kinds-title';
    resultTitle.textContent = i18nText('dialog.compare.resultTitle.text');

    this.resultMetaEl = document.createElement('span');
    this.resultMetaEl.className = 'compare-result-meta';
    this.resultMetaEl.textContent = i18nText('dialog.compare.resultMetaEl.text');
    this.resultListEl = document.createElement('ul');
    this.resultListEl.className = 'compare-result-list';

    resultsWrap.append(resultTitle, this.resultMetaEl, this.resultListEl);
    body.appendChild(resultsWrap);

    this.wrap.appendChild(body);
    this.prefillRightFromCurrentDocument();
  }

  /** 에디터에 열린 문서를 오른쪽 비교 대상으로 기본 설정한다. */
  private prefillRightFromCurrentDocument(): void {
    if (this.rightFile) return;
    const wasm = this.services.wasm;
    if (!wasm.hasLoadedDocument()) return;
    try {
      const fmt = wasm.getSourceFormat();
      const raw = fmt === 'hwpx' ? wasm.exportHwpx() : wasm.exportHwp();
      const bytes = new Uint8Array(raw);
      this.rightFile = { bytes, fileName: wasm.fileName };
      this.rightFileNameEl.textContent = wasm.fileName;
    } catch {
      /* 미로드·보내기 실패 시 무시 */
    }
  }

  private async pickFile(side: 'left' | 'right'): Promise<void> {
    const input = document.createElement('input');
    input.type = 'file';
    input.accept = '.hwp,.hwpx';
    input.style.display = 'none';
    document.body.appendChild(input);
    input.click();
    const selected = await new Promise<File | null>((resolve) => {
      input.onchange = () => resolve(input.files?.[0] ?? null);
    });
    input.remove();
    if (!selected) return;
    const name = selected.name.toLowerCase();
    if (!name.endsWith('.hwp') && !name.endsWith('.hwpx')) {
      this.resultMetaEl.textContent = i18nText('dialog.compare.resultMetaEl.text.xf8be59');
      return;
    }
    const bytes = new Uint8Array(await selected.arrayBuffer());
    const picked: CompareFile = { bytes, fileName: selected.name };
    if (side === 'left') {
      this.leftFile = picked;
      this.leftFileNameEl.textContent = selected.name;
    } else {
      this.rightFile = picked;
      this.rightFileNameEl.textContent = selected.name;
    }
  }

  private async onRunCompare(): Promise<void> {
    if (this.running) return;
    if (!this.leftFile || !this.rightFile) {
      this.resultMetaEl.textContent = i18nText('dialog.compare.resultMetaEl.text.x619641');
      return;
    }

    const ctx = this.services.getContext();
    if (ctx.hasDocument) {
      const detail = ctx.canUndo
        ? i18nText('dialog.compare.onRunCompare.text')
        : i18nText('dialog.compare.onRunCompare.text.xea9d7d');
      const ok = window.confirm(
        i18nText('dialog.compare.onRunCompare.message', { p1: detail }),
      );
      if (!ok) return;
    }

    this.running = true;
    this.runBtn.disabled = true;
    this.openTwoPaneBtn.disabled = true;
    this.runBtn.textContent = i18nText('dialog.compare.runBtn.text.xba14a1');
    this.resultMetaEl.textContent = i18nText('dialog.compare.resultMetaEl.text.x642b28');
    this.resultListEl.replaceChildren();

    try {
      const session = await compareDocuments(
        this.leftFile.bytes,
        this.leftFile.fileName,
        this.rightFile.bytes,
        this.rightFile.fileName,
        { ...DEFAULT_COMPARE_OPTS, caseSensitive: this.caseSensitiveCheck.checked },
      );

      await this.loadRightDocumentToEditor(this.rightFile);
      this.compareSessionStore.set(session);
      this.services.eventBus.emit('compare:mode-changed', true);

      const mode =
        session.textCompareStrategyUsed === 'identity' ? i18nText('dialog.compare.onRunCompare.text.x9cae02') : i18nText('dialog.compare.onRunCompare.text.x09d3e7');
      this.resultMetaEl.textContent =
        i18nText('dialog.compare.resultMetaEl.text.x13744b', { p1: session.diffItems.length, p2: mode, p3: this.leftFile.fileName, p4: this.rightFile.fileName });
      this.renderDiffList(session.diffItems);
      this.openTwoPaneBtn.disabled = session.diffItems.length === 0;
      if (session.diffItems.length > 0) {
        this.compareSessionStore.gotoDiff(0);
      }
    } catch (e) {
      this.resultMetaEl.textContent = describeFailure(i18nText('error.compare.failed'), e, openFailureReason(e));
    } finally {
      this.running = false;
      this.runBtn.disabled = false;
      this.runBtn.textContent = i18nText('dialog.compare.runBtn.text');
    }
  }

  private openResultWindow(): void {
    const sess = this.compareSessionStore.get();
    if (!sess || sess.diffItems.length === 0) {
      this.resultMetaEl.textContent = i18nText('dialog.compare.resultMetaEl.text.xcc13f6');
      return;
    }
    const idx = Math.max(0, sess.currentDiffIndex);
    this.resultWindow ??= new CompareResultWindow();
    if (!this.leftFile || !this.rightFile) return;
    this.resultWindow.show(sess, this.compareSessionStore, idx, {
      left: this.leftFile,
      right: this.rightFile,
    });
  }

  private async loadRightDocumentToEditor(file: CompareFile): Promise<void> {
    const requestId = `cmp_${Date.now()}_${Math.random().toString(36).slice(2, 8)}`;
    const done = new Promise<void>((resolve, reject) => {
      const off = this.services.eventBus.on('open-document-bytes:done', (payload) => {
        const p = payload as { requestId?: string; ok: boolean; error?: string };
        if (p.requestId !== requestId) return;
        off();
        if (p.ok) resolve();
        else reject(new UserError(p.error || i18nText('error.open.failed')));
      });
      setTimeout(() => {
        off();
        reject(new UserError(i18nText('error.open.failed')));
      }, 90_000);
    });
    this.services.eventBus.emit('open-document-bytes', {
      bytes: new Uint8Array(file.bytes),
      fileName: file.fileName,
      fileHandle: null,
      requestId,
    });
    await done;
  }

  private renderDiffList(items: DiffItem[]): void {
    this.resultListEl.replaceChildren();
    for (const [idx, item] of items.entries()) {
      const li = document.createElement('li');
      li.className = 'compare-result-item';
      li.dataset.diffId = item.id;
      li.innerHTML = diffItemHtml(item, formatDiffLocationCombined(item));
      li.addEventListener('click', () => {
        this.compareSessionStore.gotoDiff(idx);
        const sess = this.compareSessionStore.get();
        if (sess) {
          this.resultWindow ??= new CompareResultWindow();
          if (this.leftFile && this.rightFile) {
            this.resultWindow.show(sess, this.compareSessionStore, idx, {
              left: this.leftFile,
              right: this.rightFile,
            });
          } else {
            this.resultWindow.show(sess, this.compareSessionStore, idx);
          }
        }
        this.resultListEl.querySelectorAll('.compare-result-item.active').forEach((el) => el.classList.remove('active'));
        li.classList.add('active');
        li.scrollIntoView({ block: 'nearest' });
      });
      this.resultListEl.appendChild(li);
    }
  }
}
