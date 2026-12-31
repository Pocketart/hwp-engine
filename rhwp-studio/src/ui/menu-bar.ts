import type { EventBus } from '@/core/event-bus';
import type { CommandDispatcher } from '@/command/dispatcher';
import type { CommandRegistry } from '@/command/registry';
import { syncMenuShortcutLabels } from './menu-shortcut-labels';
import { readingKey } from './direction';
import { placeMenu } from './menu-position';

/** MenuBar 옵션 */
export interface MenuBarOptions {
  /** 드롭다운 메뉴가 열릴 때 호출 (동적 하위 항목 렌더 등). menuName = data-menu 값. */
  onMenuOpen?: (menuName: string, menuEl: HTMLElement) => void;
}

const ITEMS = ':scope > .md-item, :scope > .md-sub';
/** A submenu stays open for this time after the pointer leaves it, so that a diagonal movement reaches it. */
const SUBMENU_DELAY = 160;

/**
 * The menus of the top bar. index.html declares them, and this class gives them their behavior:
 *
 * - The mouse opens a menu, and the pointer changes to the next one. The text keeps its focus and its selection.
 * - F10 goes to the menus. Arrow keys, Enter, Escape and the first letter of an item work as in a program of the system.
 *   While a menu is open, no key reaches the text.
 * - A command that is not possible now is gray.
 */
export class MenuBar {
  private readonly menus: HTMLElement[];
  private openMenu: HTMLElement | null = null;
  private returnFocus: HTMLElement | null = null;
  private submenuTimer = 0;

  constructor(
    private container: HTMLElement,
    private eventBus: EventBus,
    private dispatcher: CommandDispatcher,
    registry: CommandRegistry,
    private options: MenuBarOptions = {},
  ) {
    this.menus = Array.from(container.querySelectorAll<HTMLElement>('.menu-item'));
    syncMenuShortcutLabels(container, registry);
    this.setupRoles();
    this.setupPointer();
    document.addEventListener('keydown', (event) => this.onKeyDown(event), true);
    window.addEventListener('resize', () => this.closeAll());
  }

  private setupRoles(): void {
    this.container.querySelector('.menu-list')?.setAttribute('role', 'menubar');
    this.menus.forEach((menu, index) => {
      const title = titleOf(menu);
      title.setAttribute('role', 'menuitem');
      title.setAttribute('aria-haspopup', 'menu');
      title.setAttribute('aria-expanded', 'false');
      title.tabIndex = index === 0 ? 0 : -1;
      prepare(menu.querySelector<HTMLElement>('.menu-dropdown'), title.textContent);
    });
  }

  private setupPointer(): void {
    for (const menu of this.menus) {
      const title = titleOf(menu);
      title.addEventListener('mousedown', (event) => {
        event.preventDefault();
        if (this.openMenu === menu) this.closeAll();
        else this.open(menu);
      });
      title.addEventListener('mouseenter', () => {
        if (this.openMenu && this.openMenu !== menu) this.open(menu);
      });
    }
    // The text keeps the focus, also after a click on a line between two items.
    this.container.addEventListener('mousedown', (event) => event.preventDefault());
    this.container.addEventListener('pointerover', (event) => {
      if (event.pointerType !== 'mouse') return;
      const item = (event.target as Element).closest<HTMLElement>('.md-item, .md-sub');
      if (item) this.pointAt(item);
    });
    this.container.addEventListener('click', (event) => {
      const target = event.target as Element;
      const item = target.closest<HTMLElement>('.md-item');
      if (item) {
        if (item.dataset.cmd) this.run(item);
        return;
      }
      const sub = target.closest<HTMLElement>('.md-sub');
      if (!sub || target.closest('.md-sub-panel') !== sub.closest('.md-sub-panel')) return;
      const byMouse = (event as PointerEvent).pointerType === 'mouse';
      if (sub.classList.contains('open') && !byMouse) this.closeSubmenus(sub);
      else this.openSubmenu(sub);
    });
    document.addEventListener('mousedown', (event) => {
      if (this.openMenu && !this.container.contains(event.target as Node)) this.closeAll();
    });
  }

  /** Opens the submenu under the pointer, and closes the others of the same menu after a short time. */
  private pointAt(item: HTMLElement): void {
    window.clearTimeout(this.submenuTimer);
    if (item.classList.contains('md-sub') && !item.classList.contains('disabled')) {
      this.openSubmenu(item);
      return;
    }
    const others = item.parentElement?.querySelectorAll<HTMLElement>(':scope > .md-sub.open') ?? [];
    this.submenuTimer = window.setTimeout(() => others.forEach((sub) => this.closeSubmenus(sub)), SUBMENU_DELAY);
  }

  private open(menu: HTMLElement): void {
    this.closeAll();
    this.openMenu = menu;
    menu.classList.add('open');
    titleOf(menu).setAttribute('aria-expanded', 'true');
    this.updateMenuStates(menu);
    this.options.onMenuOpen?.(menu.dataset.menu ?? '', menu);
    titleOf(menu).scrollIntoView({ block: 'nearest', inline: 'nearest' });
    placeMenu(menu.querySelector<HTMLElement>('.menu-dropdown')!, titleOf(menu), 'below');
  }

  private openSubmenu(sub: HTMLElement): void {
    if (sub.classList.contains('disabled') || sub.classList.contains('open')) return;
    sub.parentElement?.querySelectorAll<HTMLElement>(':scope > .md-sub.open').forEach((other) => this.closeSubmenus(other));
    const panel = panelOf(sub);
    prepare(panel, sub.querySelector('.md-label')?.textContent);
    sub.classList.add('open');
    sub.setAttribute('aria-expanded', 'true');
    if (panel) placeMenu(panel, sub, 'beside');
  }

  private closeSubmenus(root: HTMLElement): void {
    for (const sub of [root, ...root.querySelectorAll<HTMLElement>('.md-sub.open')]) {
      if (!sub.classList.contains('md-sub')) continue;
      sub.classList.remove('open');
      sub.setAttribute('aria-expanded', 'false');
    }
  }

  private closeAll(): void {
    window.clearTimeout(this.submenuTimer);
    if (!this.openMenu) return;
    this.closeSubmenus(this.openMenu);
    this.openMenu.classList.remove('open');
    titleOf(this.openMenu).setAttribute('aria-expanded', 'false');
    this.openMenu = null;
  }

  private run(item: HTMLElement, byKey = false): void {
    if (item.classList.contains('disabled')) return;
    const { cmd, ...data } = item.dataset;
    if (byKey) this.leave();
    if (cmd) this.dispatcher.dispatch(cmd, { anchorEl: item, ...data });
    else item.click();
    this.closeAll();
  }

  /** Gives the focus back to the place that had it before F10, for example the text. */
  private leave(): void {
    if (this.container.contains(document.activeElement)) {
      if (this.returnFocus?.isConnected) this.returnFocus.focus({ preventScroll: true });
      else (document.activeElement as HTMLElement).blur();
    }
    this.returnFocus = null;
  }

  private focus(item: HTMLElement | null | undefined): void {
    if (!item) return;
    if (!this.container.contains(document.activeElement)) {
      this.returnFocus = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    }
    if (item.classList.contains('menu-title')) {
      for (const menu of this.menus) titleOf(menu).tabIndex = titleOf(menu) === item ? 0 : -1;
    }
    item.focus({ preventScroll: true });
    if (!item.classList.contains('menu-title')) item.scrollIntoView({ block: 'nearest' });
  }

  private onKeyDown(event: KeyboardEvent): void {
    const inBar = this.container.contains(document.activeElement);
    if (!this.openMenu && !inBar) {
      if (event.key !== 'F10' || event.ctrlKey || event.altKey || event.metaKey || event.shiftKey) return;
      if (document.querySelector('.modal-overlay') || this.container.offsetParent === null) return;
      event.preventDefault();
      event.stopPropagation();
      this.focus(titleOf(this.menus[0]));
      return;
    }
    if (event.isComposing || event.ctrlKey || event.altKey || event.metaKey) return;
    if (this.handleKey(readingKey(event.key))) {
      event.preventDefault();
      event.stopPropagation();
    }
  }

  /** Returns true if the menus used the key. */
  private handleKey(key: string): boolean {
    const active = document.activeElement as HTMLElement | null;
    const item = active?.closest<HTMLElement>('.md-item, .md-sub') ?? null;
    const panel = item?.parentElement ?? this.openMenu?.querySelector<HTMLElement>('.menu-dropdown') ?? null;
    const atTitle = this.menus.find((menu) => titleOf(menu) === active);
    const current = this.openMenu ?? atTitle ?? this.menus[0];

    if (key === 'Tab') {
      this.closeAll();
      this.leave();
      return true;
    }
    if (key === 'Escape' || key === 'F10') {
      const sub = item?.closest<HTMLElement>('.md-sub-panel')?.closest<HTMLElement>('.md-sub');
      if (sub && key === 'Escape') {
        this.closeSubmenus(sub);
        this.focus(sub);
      } else {
        this.closeAll();
        this.leave();
      }
      return true;
    }
    if (!this.openMenu) {
      if (key === 'ArrowRight' || key === 'ArrowLeft') this.focus(titleOf(this.neighbor(current, key === 'ArrowRight' ? 1 : -1)));
      else if (key === 'Home') this.focus(titleOf(this.menus[0]));
      else if (key === 'End') this.focus(titleOf(this.menus[this.menus.length - 1]));
      else if (key === 'ArrowDown' || key === 'Enter' || key === ' ') this.openWithFocus(current, 0);
      else if (key === 'ArrowUp') this.openWithFocus(current, -1);
      else return false;
      return true;
    }

    const items = panel ? usableItems(panel) : [];
    const index = item ? items.indexOf(item) : -1;
    if (key === 'ArrowDown') this.focus(items[(index + 1) % items.length]);
    else if (key === 'ArrowUp') this.focus(items.at(Math.max(index, 0) - 1));
    else if (key === 'Home') this.focus(items[0]);
    else if (key === 'End') this.focus(items[items.length - 1]);
    else if (key === 'ArrowRight') {
      if (item?.classList.contains('md-sub')) this.enterSubmenu(item);
      else this.openWithFocus(this.neighbor(current, 1), item ? 0 : null);
    } else if (key === 'ArrowLeft') {
      const sub = panel?.closest<HTMLElement>('.md-sub');
      if (sub) {
        this.closeSubmenus(sub);
        this.focus(sub);
      } else this.openWithFocus(this.neighbor(current, -1), item ? 0 : null);
    } else if (key === 'Enter' || key === ' ') {
      if (!item) return false;
      if (item.classList.contains('md-sub')) this.enterSubmenu(item);
      else this.run(item, true);
    } else if (key.length === 1) return this.handleLetter(key, items, index);
    else return false;
    return true;
  }

  /** A letter that is the shortcut of an item runs it (S divides a cell). Another letter goes to the next item with it. */
  private handleLetter(key: string, items: HTMLElement[], index: number): boolean {
    const letter = key.toUpperCase();
    const all = this.openMenu!.querySelectorAll<HTMLElement>('.md-item[data-cmd]:not(.disabled)');
    const byShortcut = Array.from(all).find((item) => item.querySelector('.md-shortcut')?.textContent?.toUpperCase() === letter);
    if (byShortcut) {
      this.run(byShortcut, true);
      return true;
    }
    if (index < 0) return false;
    const after = [...items.slice(index + 1), ...items.slice(0, index + 1)];
    this.focus(after.find((item) => {
      const label = item.querySelector('.md-label')?.textContent?.trim().toUpperCase() ?? '';
      return label.startsWith(letter) || label.includes(`(${letter})`);
    }));
    return true;
  }

  private neighbor(menu: HTMLElement, step: number): HTMLElement {
    return this.menus[(this.menus.indexOf(menu) + step + this.menus.length) % this.menus.length];
  }

  private openWithFocus(menu: HTMLElement, position: number | null): void {
    this.open(menu);
    if (position === null) return;
    this.focus(titleOf(menu));
    this.focus(usableItems(menu.querySelector<HTMLElement>('.menu-dropdown')!).at(position));
  }

  private enterSubmenu(sub: HTMLElement): void {
    this.openSubmenu(sub);
    const panel = panelOf(sub);
    if (panel) this.focus(usableItems(panel)[0]);
  }

  /** 드롭다운 열릴 때 항목별 활성/비활성 상태를 컨텍스트 기반으로 갱신 */
  private updateMenuStates(menu: HTMLElement): void {
    prepare(menu.querySelector<HTMLElement>('.menu-dropdown'), titleOf(menu).textContent);
    for (const item of menu.querySelectorAll<HTMLElement>('.md-item[data-cmd]')) {
      setEnabled(item, this.dispatcher.isEnabled(item.dataset.cmd!));
    }
    // 서브메뉴 컨테이너: 하위 항목 중 활성이 하나라도 있으면 서브메뉴도 활성
    for (const sub of menu.querySelectorAll<HTMLElement>('.md-sub')) {
      setEnabled(sub, sub.querySelector('.md-item[data-cmd]:not(.disabled)') !== null);
    }
  }
}

function titleOf(menu: HTMLElement): HTMLElement {
  return menu.querySelector<HTMLElement>('.menu-title')!;
}

function panelOf(sub: HTMLElement): HTMLElement | null {
  return sub.querySelector<HTMLElement>(':scope > .md-sub-panel');
}

function usableItems(panel: HTMLElement): HTMLElement[] {
  return Array.from(panel.querySelectorAll<HTMLElement>(ITEMS)).filter((item) => !item.classList.contains('disabled'));
}

function setEnabled(item: HTMLElement, enabled: boolean): void {
  item.classList.toggle('disabled', !enabled);
  item.setAttribute('aria-disabled', String(!enabled));
}

/** Roles for assistive technology. The code can add items later, so each open does this again. */
function prepare(panel: HTMLElement | null, name: string | null | undefined): void {
  if (!panel) return;
  panel.setAttribute('role', 'menu');
  if (name) panel.setAttribute('aria-label', name.trim());
  for (const item of panel.querySelectorAll<HTMLElement>(ITEMS)) {
    if (!item.hasAttribute('role')) item.setAttribute('role', 'menuitem');
    item.tabIndex = -1;
    if (!item.classList.contains('md-sub')) continue;
    item.setAttribute('aria-haspopup', 'menu');
    if (!item.hasAttribute('aria-expanded')) item.setAttribute('aria-expanded', 'false');
  }
  panel.querySelectorAll(':scope > .md-sep').forEach((line) => line.setAttribute('role', 'separator'));
}
