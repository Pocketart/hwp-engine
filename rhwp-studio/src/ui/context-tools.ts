/**
 * Shows the tools of the place where a person works: a note, a header or footer, a picture, or a table.
 *
 * The toolbar has room for one group. A note and a header are modes with a button that ends them, so they go first. A
 * picture in a cell is a selection, so it goes before the table.
 */
import type { CommandDispatcher } from '@/command/dispatcher';
import type { EventBus } from '@/core/event-bus';
import { headerFooterApplyToLabel, parseHeaderFooterModeChanged } from '../engine/header-footer-mode.ts';
import { t } from '../i18n/index.ts';
import { DropDown } from './drop-down.ts';

export type ToolContext = 'note' | 'headerfooter' | 'rotate' | 'table';

export function toolContext(now: { note: boolean; headerFooter: boolean; picture: boolean; table: boolean }): ToolContext | null {
  if (now.note) return 'note';
  if (now.headerFooter) return 'headerfooter';
  if (now.picture) return 'rotate';
  return now.table ? 'table' : null;
}

export interface ContextToolsHost {
  eventBus: EventBus;
  dispatcher: CommandDispatcher;
  /** Is the caret in a cell, or is a table selected? A text box is not a table. */
  inTable(): boolean;
  /** A crop needs one picture. Shapes and charts can only turn. */
  canCrop(): boolean;
}

export function initContextTools(tools: HTMLElement | null, { eventBus, dispatcher, inTable, canCrop }: ContextToolsHost): void {
  if (!tools) return;
  const group = (name: ToolContext) => tools.querySelector<HTMLElement>(`.tb-${name}-group`)!;
  const groups = (['note', 'headerfooter', 'rotate', 'table'] as const).map((name) => ({ name, element: group(name) }));
  const tableTools = [...group('table').querySelectorAll<HTMLElement>('[data-cmd]')];
  const tablePanel = new DropDown(group('table').querySelector<HTMLElement>('.drop-down')!);
  const now = { note: false, headerFooter: false, picture: false, table: false };

  const show = (): void => {
    const context = toolContext(now);
    if (context !== 'table') tablePanel.close();
    for (const { name, element } of groups) if (element.hidden !== (name !== context)) element.hidden = name !== context;
  };

  // Some commands need a selection of cells, for example the one that merges cells.
  const updateTableTools = (): void => {
    for (const tool of tableTools) {
      const off = String(!dispatcher.isEnabled(tool.dataset.cmd!));
      if (tool.getAttribute('aria-disabled') !== off) tool.setAttribute('aria-disabled', off);
    }
  };
  tablePanel.onOpen = updateTableTools;
  // The caret moves with each letter. Only its first and its last step in a table change the toolbar.
  const followCaret = (): void => {
    const table = inTable();
    if (table === now.table) return;
    now.table = table;
    if (table) updateTableTools();
    show();
  };
  eventBus.on('cursor-rect-updated', followCaret);
  for (const name of ['command-state-changed', 'cell-selection-phase-changed', 'table-object-selection-changed', 'document-swapped']) {
    eventBus.on(name, () => {
      followCaret();
      if (now.table) updateTableTools();
    });
  }

  const pictureOnly = group('rotate').querySelectorAll<HTMLElement>('.tb-picture-only');
  eventBus.on('picture-object-selection-changed', (selected) => {
    now.picture = Boolean(selected);
    const crop = now.picture && canCrop();
    for (const button of pictureOnly) button.hidden = !crop;
    show();
  });
  eventBus.on('picture-crop-mode-changed', (active) => {
    tools.querySelector('[data-cmd="insert:picture-crop"]')?.setAttribute('aria-pressed', String(active));
  });

  const label = group('headerfooter').querySelector<HTMLElement>('.tb-hf-label')!;
  const spoken = document.getElementById('hf-edit-status-live');
  eventBus.on('headerFooterModeChanged', (payload) => {
    const state = parseHeaderFooterModeChanged(payload);
    now.headerFooter = state !== 'none';
    const kind = state === 'none' ? '' : state.mode === 'header' ? t('ui.tbHfLabel.header') : t('ui.tbHfLabel.footer');
    const target = state === 'none' ? '' : headerFooterApplyToLabel(state.applyTo);
    label.textContent = state === 'none' ? '' : t('ui.tbHfLabel.editing', { p1: kind, p2: target });
    label.dataset.mode = state === 'none' ? '' : state.mode;
    label.dataset.applyTo = state === 'none' ? '' : String(state.applyTo);
    if (spoken) {
      spoken.textContent = state === 'none'
        ? t('ui.hfLiveStatus.ended')
        : t('ui.hfLiveStatus.editing', { p1: kind, p2: target, p3: state.sectionIdx + 1 });
    }
    show();
  });

  eventBus.on('footnoteModeChanged', (active) => {
    now.note = Boolean(active);
    show();
  });
}
