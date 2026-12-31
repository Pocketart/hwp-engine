/**
 * 원본 오픈소스 대비 이력관리 UI 확장 (상세)
 *
 * [역할]
 * - 단순 비교 호출 UI가 아니라, "버전 스냅샷 저장소" 프론트 게이트 역할을 한다.
 * - 사용자 기준 액션: 저장 / 목록 조회 / 삭제 / 전체 비우기 / 선택 버전 vs 현재 비교.
 *
 * [저장 정책]
 * - 우선 저장 포맷: IR 스냅샷(JSON)
 *   -> 문단 stable_id를 보존하여 같은 문서의 시계열 비교에서 identity 모드를 유도한다.
 * - 레거시 포맷(bytes)도 읽을 수 있게 유지
 *   -> 기존 사용자 데이터 유실 방지(하위호환).
 *
 * [비교 실행 정책]
 * - IR 항목: `compareSnapshots(leftSnap, rightSnap, opts)` 사용
 * - legacy bytes 항목: `compareDocuments(...)`로 폴백
 * - 결과는 `CompareSessionStore.set(session)` 후 `gotoDiff(0)`로 즉시 탐색 가능하게 연결한다.
 *
 * [UI/탐색 연결]
 * - 이 다이얼로그는 자체 스크롤/렌더 목록만 담당하고,
 *   실제 문서 이동/하이라이트는 `compare:navigate-diff` 체인(main.ts)으로 위임한다.
 *
 * [유지보수 포인트]
 * - 결과 리스트 포맷(미리보기/위치 표기)은 사용성 이슈가 가장 잦다.
 * - 위치 표기는 `leftSectionPage/rightSectionPage` 우선, 없으면 anchor.pageIndex 폴백 순서 유지.
 */
import type { CommandServices } from '@/command/types';
import { formatDiffLocationCombined } from '@/compare/diff-location-label';
import { buildSnapshotFromWasm, compareDocuments, compareSnapshots } from '@/compare/diff-engine';
import { diffItemHtml, escapeHtml } from '@/compare/diff-text';
import type { CompareSessionStore } from '@/compare/session';
import type { CompareOptions, DiffItem, DiffKind } from '@/compare/types';
import { clearHistory, deleteHistorySnapshot, getHistoryPayload, listHistoryMeta, saveHistoryIrSnapshot } from '@/history/idb-store';
import type { DocHistoryEntryMeta } from '@/history/types';

import { getLocale, t } from '../i18n/index.ts';
const DEFAULT_KINDS: DiffKind[] = ['text', 'table', 'shape', 'image', 'chart', 'paragraphMeta'];

const HISTORY_COMPARE_OPTS: CompareOptions = {
  caseSensitive: true,
  ignoreWhitespace: true,
  kinds: DEFAULT_KINDS,
  // 이력 관리는 같은 문서 계통 비교가 목적이므로 stable_id(identity) 고정.
  strategy: 'identity',
  performanceTuning: {
    // identity는 O(N) 성격이므로 타임버짓을 넉넉히 유지(실질 영향 작음).
    maxComputeMs: 3000,
  },
};

export class HistoryDialog {
  private readonly services: CommandServices;
  private readonly compareSessionStore: CompareSessionStore;
  private _open = false;

  private wrap!: HTMLDivElement;
  private labelInput!: HTMLInputElement;
  private listEl!: HTMLUListElement;
  private resultMetaEl!: HTMLSpanElement;
  private resultListEl!: HTMLUListElement;
  private selectedId: string | null = null;
  private entries: DocHistoryEntryMeta[] = [];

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
    void this.refreshList();
  }

  hide(): void {
    this._open = false;
    this.wrap?.remove();
  }

  private build(): void {
    this.wrap = document.createElement('div');
    this.wrap.className = 'compare-dialog history-dialog';

    const title = document.createElement('div');
    title.className = 'compare-dialog-title';
    const titleText = document.createElement('span');
    titleText.textContent = t('command.edit.documentHistory.label');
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
      t('dialog.history.hint.text');
    body.appendChild(hint);

    const saveRow = document.createElement('div');
    saveRow.className = 'compare-row';
    const lab = document.createElement('label');
    lab.className = 'compare-label';
    lab.textContent = t('dialog.history.lab.text');
    lab.htmlFor = 'history-snap-label';
    this.labelInput = document.createElement('input');
    this.labelInput.id = 'history-snap-label';
    this.labelInput.type = 'text';
    this.labelInput.className = 'history-label-input';
    this.labelInput.placeholder = t('dialog.history.labelInput.placeholder');
    this.labelInput.value = '';
    const saveBtn = document.createElement('button');
    saveBtn.className = 'dialog-btn';
    saveBtn.textContent = t('dialog.history.saveBtn.text');
    saveBtn.addEventListener('click', () => void this.onSaveSnapshot());
    saveRow.append(lab, this.labelInput, saveBtn);
    body.appendChild(saveRow);

    const listTitle = document.createElement('div');
    listTitle.className = 'compare-kinds-title';
    listTitle.textContent = t('dialog.history.listTitle.text');
    body.appendChild(listTitle);
    this.listEl = document.createElement('ul');
    this.listEl.className = 'history-list';
    body.appendChild(this.listEl);

    const actions = document.createElement('div');
    actions.className = 'compare-actions';
    const delBtn = document.createElement('button');
    delBtn.className = 'dialog-btn';
    delBtn.textContent = t('dialog.history.delBtn.text');
    delBtn.addEventListener('click', () => void this.onDeleteSelected());
    const clrBtn = document.createElement('button');
    clrBtn.className = 'dialog-btn';
    clrBtn.textContent = t('dialog.history.clrBtn.text');
    clrBtn.addEventListener('click', () => void this.onClearAll());
    const cmpBtn = document.createElement('button');
    cmpBtn.className = 'dialog-btn';
    cmpBtn.textContent = t('dialog.history.cmpBtn.text');
    cmpBtn.addEventListener('click', () => void this.onCompareWithCurrent());
    actions.append(delBtn, clrBtn, cmpBtn);
    body.appendChild(actions);

    const resTitle = document.createElement('div');
    resTitle.className = 'compare-kinds-title';
    resTitle.textContent = t('dialog.history.resTitle.text');
    body.appendChild(resTitle);
    this.resultMetaEl = document.createElement('span');
    this.resultMetaEl.className = 'compare-result-meta';
    this.resultMetaEl.textContent = t('dialog.history.resultMetaEl.text');
    this.resultListEl = document.createElement('ul');
    this.resultListEl.className = 'compare-result-list';
    body.appendChild(this.resultMetaEl);
    body.appendChild(this.resultListEl);

    this.wrap.appendChild(body);
  }

  private async refreshList(): Promise<void> {
    this.entries = await listHistoryMeta();
    this.listEl.replaceChildren();
    for (const e of this.entries) {
      const li = document.createElement('li');
      li.className = 'history-entry';
      if (e.id === this.selectedId) li.classList.add('selected');
      li.dataset.id = e.id;
      const dt = new Date(e.createdAt).toLocaleString(getLocale());
      const kindNote = e.storageKind === 'legacy' ? t('dialog.history.refreshList.text') : '';
      li.innerHTML = `<strong>${escapeHtml(e.label)}</strong><div class="history-entry-meta">${escapeHtml(e.sourceFileName)} · ${(e.byteLength / 1024).toFixed(1)} KB${kindNote} · ${dt}</div>`;
      li.addEventListener('click', () => {
        this.selectedId = e.id;
        this.listEl.querySelectorAll('.history-entry').forEach((el) => el.classList.remove('selected'));
        li.classList.add('selected');
      });
      this.listEl.appendChild(li);
    }
    if (!this.entries.find((x) => x.id === this.selectedId)) this.selectedId = null;
  }

  private async onSaveSnapshot(): Promise<void> {
    const { wasm } = this.services;
    try {
      const label = this.labelInput.value.trim() || new Date().toLocaleString(getLocale());
      const snap = buildSnapshotFromWasm(wasm, label, HISTORY_COMPARE_OPTS);
      await saveHistoryIrSnapshot(label, wasm.fileName, snap);
      this.labelInput.value = '';
      await this.refreshList();
      this.resultMetaEl.textContent = t('dialog.history.resultMetaEl.text.xf2c8ca');
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      this.resultMetaEl.textContent = t('dialog.history.resultMetaEl.text.xa25915', { p1: msg });
    }
  }

  private async onDeleteSelected(): Promise<void> {
    if (!this.selectedId) {
      this.resultMetaEl.textContent = t('dialog.history.resultMetaEl.text.x907c5c');
      return;
    }
    await deleteHistorySnapshot(this.selectedId);
    this.selectedId = null;
    await this.refreshList();
    this.resultMetaEl.textContent = t('dialog.history.resultMetaEl.text.xcb9669');
    this.resultListEl.replaceChildren();
  }

  private async onClearAll(): Promise<void> {
    if (!window.confirm(t('dialog.history.onClearAll.message'))) return;
    await clearHistory();
    this.selectedId = null;
    await this.refreshList();
    this.resultMetaEl.textContent = t('dialog.history.resultMetaEl.text.xfa846c');
    this.resultListEl.replaceChildren();
  }

  private async onCompareWithCurrent(): Promise<void> {
    const { wasm } = this.services;
    if (!this.selectedId) {
      this.resultMetaEl.textContent = t('dialog.history.resultMetaEl.text.x63539d');
      return;
    }
    const payload = await getHistoryPayload(this.selectedId);
    if (!payload) {
      this.resultMetaEl.textContent = t('dialog.history.resultMetaEl.text.xe65823');
      return;
    }
    const meta = this.entries.find((x) => x.id === this.selectedId);
    const leftName = meta?.label ?? t('dialog.history.onCompareWithCurrent.text');
    const rightName = wasm.fileName || t('dialog.history.onCompareWithCurrent.text.xa1da18');
    this.resultMetaEl.textContent = t('dialog.history.resultMetaEl.text.xba14a1');
    this.resultListEl.replaceChildren();
    try {
      let session;
      if (payload.kind === 'ir') {
        const rightSnap = buildSnapshotFromWasm(wasm, rightName, HISTORY_COMPARE_OPTS);
        session = compareSnapshots(payload.snapshot, rightSnap, HISTORY_COMPARE_OPTS);
      } else {
        let cur: Uint8Array;
        try {
          cur = wasm.exportHwp();
        } catch {
          this.resultMetaEl.textContent = t('dialog.history.resultMetaEl.text.x3aca78');
          return;
        }
        session = await compareDocuments(payload.bytes, leftName, cur, rightName, HISTORY_COMPARE_OPTS);
      }
      console.log('[rhwp:history] 최종 Diff 배열', session.diffItems);
      this.compareSessionStore.set(session);
      const mode =
        session.textCompareStrategyUsed === 'identity' ? t('dialog.history.onCompareWithCurrent.text.x9cae02') : t('dialog.history.onCompareWithCurrent.text.x09d3e7');
      this.resultMetaEl.textContent = t('dialog.history.resultMetaEl.text.x13744b', { p1: session.diffItems.length, p2: mode, p3: leftName, p4: rightName });
      this.renderDiffList(session.diffItems);
      this.services.eventBus.emit('compare:mode-changed', true);
      if (session.diffItems.length > 0) {
        this.compareSessionStore.gotoDiff(0);
      }
    } catch (e) {
      const msg = e instanceof Error ? e.message : String(e);
      this.resultMetaEl.textContent = t('dialog.history.resultMetaEl.text.xb10c5b', { p1: msg });
    }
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
        this.resultListEl.querySelectorAll('.compare-result-item.active').forEach((el) => el.classList.remove('active'));
        li.classList.add('active');
        li.scrollIntoView({ block: 'nearest' });
      });
      this.resultListEl.appendChild(li);
    }
  }
}
