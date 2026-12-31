import type { CommandDispatcher } from '@/command/dispatcher';
import type { CommandRegistry } from '@/command/registry';
import { formatShortcutLabel } from '@/engine/navigation-keymap';
import { isRightToLeft } from './direction';
import { placeMenu } from './menu-position';

/** 컨텍스트 메뉴 항목 정의 */
export interface ContextMenuItem {
  type: 'command' | 'separator' | 'submenu';
  commandId?: string;
  params?: Record<string, unknown>;
  label?: string;
  /** The entries of a submenu. */
  items?: ContextMenuItem[];
  /** Shows a check mark. This is the present value of a group. */
  checked?: boolean;
  /** Disables the entry, also if its command is available. */
  disabled?: boolean;
}

/**
 * 우클릭 컨텍스트 메뉴
 *
 * - show()로 화면 좌표에 메뉴 표시
 * - CommandDispatcher 연동: canExecute 체크로 비활성 항목 표시
 * - ESC / 외부 클릭으로 닫기
 */
export class ContextMenu {
  private el: HTMLDivElement | null = null;
  private escHandler: ((e: KeyboardEvent) => void) | null = null;
  private outsideHandler: ((e: MouseEvent) => void) | null = null;

  constructor(
    private dispatcher: CommandDispatcher,
    private registry: CommandRegistry,
  ) {}

  /** clientX/Y에 메뉴를 표시한다 */
  show(x: number, y: number, items: ContextMenuItem[]): void {
    this.hide();

    const menu = document.createElement('div');
    menu.className = 'context-menu';

    this.addItems(menu, items);

    document.body.appendChild(menu);
    this.el = menu;

    // 화면 경계 보정
    const rect = menu.getBoundingClientRect();
    const vw = window.innerWidth;
    const vh = window.innerHeight;
    if (isRightToLeft()) x -= rect.width;
    if (x + rect.width > vw) x = vw - rect.width - 2;
    if (y + rect.height > vh) y = vh - rect.height - 2;
    if (x < 0) x = 0;
    if (y < 0) y = 0;
    menu.style.left = `${x}px`;
    menu.style.top = `${y}px`;

    // Escape closes only the menu. The selected object stays selected.
    this.escHandler = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.preventDefault();
        e.stopPropagation();
        this.hide();
      }
    };
    document.addEventListener('keydown', this.escHandler, true);

    // 외부 클릭 닫기 (다음 이벤트 루프에서 등록)
    requestAnimationFrame(() => {
      this.outsideHandler = (e: MouseEvent) => {
        if (this.el && !this.el.contains(e.target as Node)) {
          this.hide();
        }
      };
      document.addEventListener('mousedown', this.outsideHandler, true);
    });
  }

  private addItems(menu: HTMLElement, items: ContextMenuItem[]): void {
    for (const item of items) {
      if (item.type === 'separator') {
        const line = document.createElement('div');
        line.className = 'md-sep';
        menu.appendChild(line);
        continue;
      }
      const def = item.commandId ? this.registry.get(item.commandId) : undefined;
      if (item.type === 'command' && !def) continue;

      const row = document.createElement('div');
      const label = document.createElement('span');
      label.className = 'md-label';
      label.textContent = item.label ?? def?.label ?? '';
      const disabled = item.disabled || (def && !this.dispatcher.isEnabled(def.id));
      row.classList.toggle('disabled', !!disabled);
      // The check mark takes the place of the icon.
      const icon = document.createElement('span');
      icon.className = def?.icon && !item.checked ? `md-icon ${def.icon}` : 'md-icon';
      row.append(label, icon);
      menu.appendChild(row);
      if (item.type === 'submenu') {
        this.addSubmenu(row, item.items ?? []);
        continue;
      }

      row.classList.add('md-item');
      row.classList.toggle('checked', !!item.checked);
      row.dataset.cmd = def!.id;
      if (def!.shortcutLabel) {
        const shortcut = document.createElement('span');
        shortcut.className = 'md-shortcut';
        shortcut.textContent = formatShortcutLabel(def!.shortcutLabel);
        row.appendChild(shortcut);
      }
      row.addEventListener('click', (e) => {
        e.stopPropagation();
        if (disabled) return;
        this.dispatcher.dispatch(def!.id, item.params);
        this.hide();
      });
    }
  }

  /** The submenu opens if the pointer is on its row, or after a click. It opens to the side that has room. */
  private addSubmenu(row: HTMLElement, items: ContextMenuItem[]): void {
    row.classList.add('md-sub');
    const arrow = document.createElement('span');
    arrow.className = 'md-arrow';
    const panel = document.createElement('div');
    panel.className = 'md-sub-panel';
    this.addItems(panel, items);
    row.append(arrow, panel);

    const open = (): void => {
      if (row.classList.contains('disabled')) return;
      row.classList.add('open');
      placeMenu(panel, row, 'beside');
    };
    row.addEventListener('mouseenter', open);
    row.addEventListener('mouseleave', () => row.classList.remove('open'));
    row.addEventListener('click', (e) => { e.stopPropagation(); open(); });
  }

  /** 메뉴를 닫는다 */
  hide(): void {
    if (this.escHandler) {
      document.removeEventListener('keydown', this.escHandler, true);
      this.escHandler = null;
    }
    if (this.outsideHandler) {
      document.removeEventListener('mousedown', this.outsideHandler, true);
      this.outsideHandler = null;
    }
    this.el?.remove();
    this.el = null;
  }

  /** 메뉴가 열려있는가? */
  get isOpen(): boolean {
    return this.el !== null;
  }

  dispose(): void {
    this.hide();
  }
}
