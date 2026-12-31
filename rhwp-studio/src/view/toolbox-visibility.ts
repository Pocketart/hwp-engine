/**
 * Shows or hides the two rows of the toolbox (View > Toolbox > Basic / Format).
 *
 * `userSettings` keeps the choice in `view.toolbarBasic` and `view.toolbarFormat`. This module only writes it into the page:
 * an attribute of the root element and the marks in the menu. `public/theme-init.js` writes the same attribute before the
 * program loads, so that a hidden row never appears for a moment. The rules are in `src/style.css`.
 * The document is an argument, so that a test can use its own.
 */

import { keyLabel } from '../command/hancom-keys.ts';
import { formatShortcutLabel } from '../engine/navigation-keymap.ts';
import { keysInText } from '../ui/direction.ts';
import { t } from '../i18n/index.ts';

/** 도구 상자 표시 상태 (기본/서식) */
export interface ToolboxVisibility {
  basic: boolean;
  format: boolean;
}

/** 도구 상자 항목: 설정 키 ↔ 메뉴 커맨드 ↔ 루트 data 속성 ↔ 도구 모음 요소 id */
export const TOOLBOX_TARGETS = [
  {
    key: 'basic',
    cmd: 'view:toolbox-basic',
    nameKey: 'ui.toolbox.basic',
    shortcut: 'Ctrl+F1',
    datasetKey: 'toolboxBasic',
    attribute: 'data-toolbox-basic',
    elementId: 'icon-toolbar',
  },
  {
    key: 'format',
    cmd: 'view:toolbox-format',
    nameKey: 'ui.toolbox.format',
    shortcut: undefined,
    datasetKey: 'toolboxFormat',
    attribute: 'data-toolbox-format',
    elementId: 'style-bar',
  },
] as const satisfies ReadonlyArray<{
  key: keyof ToolboxVisibility;
  cmd: string;
  nameKey: string;
  shortcut?: string;
  datasetKey: string;
  attribute: string;
  elementId: string;
}>;

interface ToolboxMenuItem {
  classList: { toggle(token: string, force: boolean): void };
  getAttribute(name: string): string | null;
  setAttribute(name: string, value: string): void;
}

/** 이 모듈이 쓰는 `document` 표면만 좁혀 받는다. */
export interface ToolboxDom {
  documentElement: { dataset: Record<string, string | undefined> };
  querySelectorAll(selectors: string): Iterable<ToolboxMenuItem>;
}

/** 루트 data 속성 값 — CSS 는 'hidden' 일 때만 숨긴다. */
export function toolboxState(visible: boolean): 'shown' | 'hidden' {
  return visible ? 'shown' : 'hidden';
}

/** 도구 모음 표시 여부와 메뉴·버튼의 접근성 상태를 함께 맞춘다. */
export function applyToolboxVisibility(dom: ToolboxDom, visibility: ToolboxVisibility): void {
  for (const target of TOOLBOX_TARGETS) {
    const visible = visibility[target.key];
    dom.documentElement.dataset[target.datasetKey] = toolboxState(visible);
    for (const item of dom.querySelectorAll(`[data-cmd="${target.cmd}"]`)) {
      item.classList.toggle('active', visible);
      if (item.getAttribute('aria-controls') === target.elementId) {
        const label = visible
          ? t('ui.toolbox.collapseLabel', { p1: t(target.nameKey) })
          : t('ui.toolbox.expandLabel', { p1: t(target.nameKey) });
        item.setAttribute('aria-expanded', String(visible));
        item.setAttribute('aria-label', label);
        item.setAttribute('title', target.shortcut ? `${label} (${keysInText(formatShortcutLabel(keyLabel(target.cmd, target.shortcut)!))})` : label);
      } else {
        item.setAttribute('aria-checked', String(visible));
      }
    }
  }
}
