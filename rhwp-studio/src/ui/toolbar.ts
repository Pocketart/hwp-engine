import { compareFontNames } from '../core/font-name-order.ts';
import type { WasmBridge } from '@/core/wasm-bridge';
import type { EventBus } from '@/core/event-bus';
import type { CharProperties, ParaProperties } from '@/core/types';
import type { CommandDispatcher } from '@/command/dispatcher';
import { userSettings } from '@/core/user-settings';
import type { FontSet } from '@/core/user-settings';
import { getLocalFonts } from '@/core/local-fonts';
import { placeAtStart } from './direction.ts';
import { DropDown } from './drop-down.ts';
import { fillPalette, HIGHLIGHT_COLORS, TEXT_COLORS } from './color-palette.ts';

import { t } from '../i18n/index.ts';
type FontMenuCategory = 'all' | 'current' | 'document' | 'fontSets' | 'system';

interface FontMenuEntry {
  value: string;
  label: string;
}

export const BASE_FONTS = ['함초롬바탕', '함초롬돋움', '맑은 고딕', '나눔고딕', '바탕', '돋움', '궁서'];

const FONT_MENU_CATEGORIES: ReadonlyArray<{ id: FontMenuCategory; label: string }> = [
  { id: 'all', label: t('dialog.toolbar.label') },
  { id: 'current', label: t('dialog.toolbar.label.xd6736f') },
  { id: 'document', label: t('dialog.toolbar.label.x59330b') },
  { id: 'fontSets', label: t('dialog.toolbar.label.xfef286') },
  { id: 'system', label: t('dialog.toolbar.label.x8a1767') },
];

const BULLETS = [
  '●', '■', '◆', '▶', '○', '□',
  '◇', '▷', '★', '☆', '♠', '♣',
  '♥', '♦', '✓', '→', '-', '·',
];

/**
 * The tools for letters and paragraphs, and the state that they show.
 *
 * main.ts sends each `data-cmd` of the toolbar to its command. This class has the controls that need more than a click.
 */
export class Toolbar {
  private styleName: HTMLSelectElement;
  private fontName: HTMLSelectElement;
  private fontSize: HTMLInputElement;
  private btnBold: HTMLButtonElement;
  private btnItalic: HTMLButtonElement;
  private btnUnderline: HTMLButtonElement;
  private btnStrike: HTMLButtonElement;
  private colorPicker: HTMLInputElement;
  private colorBar: HTMLElement;
  private btnHighlight: HTMLButtonElement;
  private highlightBar: HTMLElement;
  private btnSizeUp: HTMLButtonElement;
  private btnSizeDown: HTMLButtonElement;
  /** Superscript, subscript, outline, emboss and engrave */
  private effects: HTMLElement[];
  private lsSelect: HTMLSelectElement;
  private fontLang: HTMLSelectElement;
  private alignButtons: HTMLElement[];
  private alignCurrent: HTMLElement;
  private btnNumbering: HTMLElement;
  private btnBullet: HTMLElement;
  /** All that has no use without a document. A group can be in the row or in the panel "More tools". */
  private needDocument: HTMLElement[];

  /** The last line spacing in percent of a paragraph */
  private lineSpacing = '160';
  private hasStyles = false;
  private styleMenu: HTMLElement | null = null;
  private styleMenuIndex = 0;
  /** 한컴형 글꼴 메뉴. native select는 선택값/접근성 호환 상태로 유지한다. */
  private fontMenu: HTMLElement | null = null;
  private fontMenuCategory: FontMenuCategory = 'document';
  private fontMenuDocumentFonts: string[] = [];
  private fontMenuCleanup: (() => void) | null = null;
  /** 마지막으로 받은 fontFamilies (언어별 7개 배열) */
  private lastFontFamilies?: string[];

  constructor(
    private container: HTMLElement,
    private wasm: WasmBridge,
    private eventBus: EventBus,
    private dispatcher: CommandDispatcher,
  ) {
    const styleBar = container.querySelector<HTMLElement>('#style-bar')!;
    this.needDocument = [...styleBar.children, ...container.querySelectorAll('[data-needs-document]')] as HTMLElement[];
    this.styleName = container.querySelector('#style-name')!;
    this.fontName = container.querySelector('#font-name')!;
    this.fontSize = container.querySelector('#font-size')!;
    this.btnBold = container.querySelector('#btn-bold')!;
    this.btnItalic = container.querySelector('#btn-italic')!;
    this.btnUnderline = container.querySelector('#btn-underline')!;
    this.btnStrike = container.querySelector('#btn-strike')!;
    this.colorPicker = container.querySelector('#text-color-picker')!;
    this.colorBar = container.querySelector('#color-bar')!;
    this.btnHighlight = container.querySelector('#btn-highlight')!;
    this.highlightBar = container.querySelector('#highlight-bar')!;
    this.btnSizeUp = container.querySelector('#btn-size-up')!;
    this.btnSizeDown = container.querySelector('#btn-size-down')!;
    this.effects = [...container.querySelectorAll<HTMLElement>('.tb-btn[data-format]')];
    this.lsSelect = container.querySelector('#linespacing-select')!;
    this.fontLang = container.querySelector('#font-lang')!;
    this.alignButtons = [...container.querySelectorAll<HTMLElement>('#align-panel [data-cmd]')];
    this.alignCurrent = container.querySelector('#align-current')!;
    this.btnNumbering = container.querySelector('#tb-numbering')!;
    this.btnBullet = container.querySelector('#tb-bullet')!;

    this.setupLineSpacingDropdown();
    this.setupFontControls();
    this.setupColors();
    new DropDown(container.querySelector('#align-dropdown')!);
    this.setupBulletPopup();
    this.setupStyleDropdown();

    eventBus.on('cursor-format-changed', (props) => {
      this.updateState(props as CharProperties);
    });

    eventBus.on('cursor-para-changed', (props) => {
      this.updateParaState(props as ParaProperties);
    });

    eventBus.on('cursor-style-changed', (info) => {
      this.updateStyleState(info as { id: number; name: string });
    });

    eventBus.on('local-fonts-changed', () => {
      this.refreshFontDropdown();
    });
  }

  /** Line spacing in percent. "Other..." and a double click open a field for any value. */
  private setupLineSpacingDropdown(): void {
    this.lsSelect.addEventListener('change', () => {
      if (this.lsSelect.value === 'custom') {
        this.lsSelect.value = this.lineSpacing;
        this.typeLineSpacing();
        return;
      }
      const val = Number(this.lsSelect.value);
      if (val > 0) this.dispatcher.dispatch('format:line-spacing', { value: val });
    });

    this.lsSelect.addEventListener('dblclick', (event) => {
      event.preventDefault();
      this.typeLineSpacing();
    });
  }

  /** Puts a text field in the place of the list. Enter applies the number, and Escape keeps the old one. */
  private typeLineSpacing(): void {
    const input = document.createElement('input');
    input.type = 'text';
    input.inputMode = 'numeric';
    input.className = 'sb-combo sb-ls-select';
    input.setAttribute('aria-label', t('ui.linespacingSelect.tooltip'));
    input.value = this.lsSelect.value;
    this.lsSelect.style.display = 'none';
    this.lsSelect.parentElement!.insertBefore(input, this.lsSelect);
    input.focus();
    input.select();

    // The browser sends `blur` when the field goes away. Then it must not apply the number.
    let open = true;
    const end = () => {
      open = false;
      input.remove();
      this.lsSelect.style.display = '';
    };
    const commit = () => {
      if (!open) return;
      const num = parseInt(input.value, 10);
      end();
      // The same limit as the command format:line-spacing-increase
      if (!(num > 0)) return;
      const clamped = Math.min(500, num);
      this.ensureLsOption(clamped);
      this.lsSelect.value = String(clamped);
      this.dispatcher.dispatch('format:line-spacing', { value: clamped });
    };
    input.addEventListener('keydown', (event) => {
      if (event.key === 'Enter') { event.preventDefault(); commit(); }
      else if (event.key === 'Escape') { event.stopPropagation(); end(); }
    });
    input.addEventListener('blur', commit);
  }

  /** 프리셋에 없는 줄간격 값이면 option을 동적 추가한다 */
  private ensureLsOption(val: number): void {
    const str = String(val);
    if (!this.lsSelect.querySelector(`option[value="${str}"]`)) {
      const opt = document.createElement('option');
      opt.value = str;
      opt.textContent = `${val} %`;
      // 올바른 위치에 삽입 (정렬 순서)
      let inserted = false;
      for (const existing of this.lsSelect.options) {
        if (!(Number(existing.value) <= val)) {
          this.lsSelect.insertBefore(opt, existing);
          inserted = true;
          break;
        }
      }
      if (!inserted) this.lsSelect.appendChild(opt);
    }
  }

  /** 글꼴 선택 + 크기 변경 이벤트 */
  private setupFontControls(): void {
    this.populateFontSetOptions();

    // native select는 선택값과 기존 자동화 호환에만 사용한다. 실제 목록은 범주형 메뉴로 연다.
    this.fontName.addEventListener('pointerdown', (event) => {
      event.preventDefault();
      this.toggleFontMenu();
    });
    this.fontName.addEventListener('keydown', (event) => {
      if (event.key === 'ArrowDown' || event.key === 'ArrowUp' || event.key === 'Enter' || event.key === ' ') {
        event.preventDefault();
        this.openFontMenu();
      } else if (event.key === 'Escape') {
        this.closeFontMenu();
      }
    });

    this.fontName.addEventListener('change', () => {
      const name = this.fontName.value;
      if (!name) return;

      // 대표 글꼴 세트 선택인지 확인
      const fontSet = this.findFontSetByName(name);
      if (fontSet) {
        this.applyFontSet(fontSet);
        return;
      }

      const langVal = this.fontLang.value;
      const families = Array.from({ length: 7 }, (_, slot) => langVal === 'all' || slot === Number(langVal) ? name : null);
      const fontSlotIds = this.wasm.resolveFontSlotIds(families);
      if (fontSlotIds) this.eventBus.emit('format-char', { fontSlotIds } as CharProperties);
    });

    // 언어 선택 변경 시 해당 언어의 글꼴명을 드롭다운에 표시
    this.fontLang.addEventListener('change', () => {
      this.updateFontNameByLang();
    });

    // 크기 입력 (Enter 키로 확정)
    this.fontSize.addEventListener('keydown', (e) => {
      if (e.key === 'Enter') {
        e.preventDefault();
        const pt = parseFloat(this.fontSize.value);
        if (!isNaN(pt) && pt > 0) {
          const clampedPt = Math.min(4096, Math.max(1, pt));
          this.fontSize.value = String(clampedPt);
          this.eventBus.emit('format-char', { fontSize: Math.round(clampedPt * 100) } as CharProperties);
        }
      }
    });

    // The limits are those of the dialog for letters: 1 to 4096 pt.
    const step = (button: HTMLButtonElement, change: number): void => {
      button.addEventListener('mousedown', (event) => event.preventDefault());
      button.addEventListener('click', () => {
        const pt = Math.min(4096, Math.max(1, (parseFloat(this.fontSize.value) || 10) + change));
        this.fontSize.value = pt.toFixed(1);
        this.eventBus.emit('format-char', { fontSize: Math.round(pt * 100) } as CharProperties);
      });
    };
    step(this.btnSizeUp, 1);
    step(this.btnSizeDown, -1);
  }

  /** The palettes of the letters and of the highlighter */
  private setupColors(): void {
    const text = new DropDown(this.container.querySelector('#text-color-dropdown')!);
    fillPalette(text.panel, this.colorPicker, {
      colors: TEXT_COLORS,
      plain: { label: t('ui.textColorPicker.black'), color: '#000000' },
      onPick: (color) => {
        this.showTextColor(color);
        text.close();
        this.eventBus.emit('format-char', { textColor: color } as CharProperties);
      },
    });

    const highlight = new DropDown(this.container.querySelector('#highlight-dropdown')!, () => {
      // While the highlighter is on, a click on its button puts it away.
      if (!this.btnHighlight.classList.contains('active')) return true;
      this.eventBus.emit('highlight-pen-exit');
      return false;
    });
    const picker = document.createElement('input');
    picker.type = 'color';
    picker.tabIndex = -1;
    picker.value = '#ffff00';
    picker.setAttribute('aria-label', t('dialog.toolbar.setupHighlightPicker.label'));
    highlight.panel.append(picker);
    fillPalette(highlight.panel, picker, {
      colors: HIGHLIGHT_COLORS,
      plain: { label: t('dialog.toolbar.btnNone.text'), color: '#ffffff' },
      onPick: (color) => {
        this.highlightBar.style.background = color;
        highlight.close();
        this.eventBus.emit('highlight-pick', color);
      },
    });
    this.eventBus.on('highlight-pen-changed', (color) => this.setActive(this.btnHighlight, color != null));
  }

  private showTextColor(color: string): void {
    this.colorBar.style.background = color;
    this.colorPicker.value = color;
  }

  /** The 18 signs for a list */
  private setupBulletPopup(): void {
    const { panel } = new DropDown(this.container.querySelector('#bullet-dropdown')!);
    for (const sign of BULLETS) {
      const button = document.createElement('button');
      button.type = 'button';
      button.textContent = sign;
      button.title = sign;
      button.dataset.closes = '';
      button.addEventListener('mousedown', (event) => event.preventDefault());
      button.addEventListener('click', () => this.dispatcher.dispatch('format:apply-bullet', { bulletChar: sign }));
      panel.append(button);
    }
  }

  /** 스타일 콤보의 목록 표시와 기존 스타일 적용 경로를 연결한다. */
  private setupStyleDropdown(): void {
    const select = this.styleName;
    select.setAttribute('aria-controls', 'style-picker-list');
    select.setAttribute('aria-expanded', 'false');
    select.addEventListener('pointerdown', (event) => {
      if (event.button !== 0) return;
      event.preventDefault();
      if (this.styleMenu) this.closeStyleMenu();
      else this.openStyleMenu();
    });
    select.addEventListener('keydown', (event) => {
      const { key } = event;
      const menu = this.styleMenu;
      if (!menu) {
        if (['ArrowDown', 'ArrowUp', 'Enter', ' ', 'F4'].includes(key)) {
          event.preventDefault();
          this.openStyleMenu();
        }
        return;
      }
      if (key === 'Tab') {
        this.closeStyleMenu();
        return;
      }
      const page = Math.max(1, Math.floor(menu.clientHeight / (menu.firstElementChild as HTMLElement).offsetHeight));
      const positions: Record<string, number> = {
        ArrowDown: this.styleMenuIndex + 1,
        ArrowUp: this.styleMenuIndex - 1,
        PageDown: this.styleMenuIndex + page,
        PageUp: this.styleMenuIndex - page,
        Home: 0,
        End: menu.children.length - 1,
      };
      if (Object.hasOwn(positions, key)) {
        this.highlightStyle(positions[key]);
      } else if (key === 'Escape' || key === 'F4') {
        this.closeStyleMenu();
      } else if (key === 'Enter' || key === ' ') {
        this.chooseStyle(this.styleMenuIndex);
      } else if (key.length !== 1 || event.ctrlKey || event.metaKey) {
        return;
      }
      event.preventDefault();
      event.stopPropagation();
    });
    document.addEventListener('pointerdown', (event) => {
      const target = event.target;
      if (target instanceof Node && !select.contains(target) && !this.styleMenu?.contains(target)) {
        this.closeStyleMenu();
      }
    }, true);
    window.addEventListener('resize', () => this.closeStyleMenu());
    this.styleName.addEventListener('change', () => {
      const styleId = parseInt(this.styleName.value);
      if (!isNaN(styleId)) {
        this.dispatcher.dispatch('format:apply-style', { styleId });
      }
    });
  }

  private openStyleMenu(): void {
    const select = this.styleName;
    if (select.disabled || select.length === 0) return;
    const menu = document.createElement('div');
    menu.id = 'style-picker-list';
    menu.className = 'style-picker-list';
    menu.setAttribute('role', 'listbox');
    menu.setAttribute('aria-label', select.title);
    const rect = select.getBoundingClientRect();
    const start = placeAtStart(menu, rect, rect.width, 4);
    menu.style.top = `${rect.bottom + 2}px`;
    menu.style.minWidth = `${rect.width}px`;
    menu.style.maxWidth = `${window.innerWidth - start - 4}px`;
    menu.style.maxHeight = `min(26rem, ${window.innerHeight - rect.bottom - 6}px)`;
    Array.from(select.options).forEach((option, index) => {
      const item = document.createElement('button');
      item.type = 'button';
      item.id = `style-picker-option-${index}`;
      item.tabIndex = -1;
      item.setAttribute('role', 'option');
      item.setAttribute('aria-selected', String(option.selected));
      item.textContent = option.text;
      item.addEventListener('mousedown', (event) => event.preventDefault());
      item.addEventListener('click', () => this.chooseStyle(index));
      menu.appendChild(item);
    });
    document.body.appendChild(menu);
    this.styleMenu = menu;
    select.setAttribute('aria-expanded', 'true');
    select.focus({ preventScroll: true });
    this.highlightStyle(select.selectedIndex);
  }

  private highlightStyle(index: number): void {
    const menu = this.styleMenu!;
    this.styleMenuIndex = Math.min(Math.max(0, index), menu.children.length - 1);
    menu.querySelector('.active')?.classList.remove('active');
    const item = menu.children[this.styleMenuIndex];
    item.classList.add('active');
    this.styleName.setAttribute('aria-activedescendant', item.id);
    item.scrollIntoView({ block: 'nearest' });
  }

  private chooseStyle(index: number): void {
    this.closeStyleMenu();
    if (this.styleName.selectedIndex === index) return;
    this.styleName.selectedIndex = index;
    this.styleName.dispatchEvent(new Event('change', { bubbles: true }));
  }

  private closeStyleMenu(): void {
    if (!this.styleMenu) return;
    this.styleMenu.remove();
    this.styleMenu = null;
    this.styleName.setAttribute('aria-expanded', 'false');
    this.styleName.removeAttribute('aria-activedescendant');
  }

  /** 문서 로드 시 글꼴 드롭다운을 초기화한다 (기본 글꼴 + 문서 글꼴 + 대표/로컬) */
  initFontDropdown(docFonts?: string[]): void {
    this.lastFontFamilies = docFonts ? [...docFonts] : undefined;
    this.fontMenuDocumentFonts = this.normalizeFontNames(docFonts ?? []).sort(compareFontNames);
    this.fontMenuCategory = this.fontMenuDocumentFonts.length > 0 ? 'document' : 'current';
    this.closeFontMenu();
    this.fontName.replaceChildren();
    for (const name of BASE_FONTS) {
      this.ensureFontOption(name);
    }
    if (docFonts?.length) {
      for (const name of docFonts) {
        this.ensureFontOption(name);
      }
    }
    this.populateFontSetOptions();
  }

  private refreshFontDropdown(): void {
    const previousValue = this.fontName.value;
    // 재감지는 현재 캐럿의 7개 언어 글꼴이 아니라 문서 전체 글꼴 목록을 유지해야 한다.
    this.initFontDropdown(this.fontMenuDocumentFonts);
    if (previousValue && this.fontName.querySelector(`option[value="${CSS.escape(previousValue)}"]`)) {
      this.fontName.value = previousValue;
    }
  }

  /** 문서 로드 시 스타일 목록으로 드롭다운을 채운다 */
  initStyleDropdown(): void {
    this.closeStyleMenu();
    try {
      const styles = this.wasm.getStyleList();
      this.styleName.replaceChildren();
      for (const style of styles) {
        const opt = document.createElement('option');
        opt.value = String(style.id);
        opt.textContent = style.name;
        this.styleName.appendChild(opt);
      }
      this.hasStyles = true;
    } catch {
      // 문서 미로드 시 무시
    }
  }

  /** 커서 위치의 문단 속성(줄간격 등)을 도구 모음에 반영한다 */
  private updateParaState(props: ParaProperties): void {
    const alignment = props.alignment ?? 'justify';
    for (const button of this.alignButtons) this.setActive(button, button.dataset.cmd === `format:align-${alignment}`);
    this.alignCurrent.className = `icon icon-align-${alignment}`;
    this.setActive(this.btnNumbering, props.headType === 'Number');
    this.setActive(this.btnBullet, props.headType === 'Bullet');

    if (props.lineSpacingType === 'Percent' && props.lineSpacing !== undefined) {
      const val = Math.round(props.lineSpacing);
      this.ensureLsOption(val);
      this.lsSelect.value = String(val);
      this.lineSpacing = String(val);
      return;
    }
    // 백분율이 아닌 줄 간격(고정 값/최소/여백만 지정)은 이 백분율 목록으로 표현할 수 없다.
    // 직전 문단의 값을 남겨 두면 두 가지가 함께 깨진다 — 표시가 실제와 어긋나고, 사용자가
    // 그 표시값과 같은 항목을 고르면 select 의 change 가 발화하지 않아(핸들러가 change 에
    // 달려 있다) "눌러도 안 먹고 여러 번 눌러야 반영되는" 상태가 된다. 비워서 둘 다 막는다.
    this.lsSelect.selectedIndex = -1;
  }

  /** 커서 위치의 스타일을 드롭다운에 반영한다 */
  private updateStyleState(info: { id: number; name: string }): void {
    if (!this.hasStyles) return;
    this.styleName.value = String(info.id);
    if (this.styleMenu) {
      for (const [index, item] of Array.from(this.styleMenu.children).entries()) {
        item.setAttribute('aria-selected', String(index === this.styleName.selectedIndex));
      }
    }
  }

  /** 커서 위치의 서식을 도구 모음에 반영한다 */
  updateState(props: CharProperties): void {
    // B/I/U/S + 양각/음각/외곽선/위첨/아래첨 토글 상태
    this.setActive(this.btnBold, !!props.bold);
    this.setActive(this.btnItalic, !!props.italic);
    this.setActive(this.btnUnderline, !!props.underline);
    this.setActive(this.btnStrike, !!props.strikethrough);
    const fxState: Record<string, boolean> = {
      emboss: !!props.emboss,
      engrave: !!props.engrave,
      outline: !!(props.outlineType),
      superscript: !!props.superscript,
      subscript: !!props.subscript,
    };
    for (const button of this.effects) this.setActive(button, fxState[button.dataset.format!] ?? false);

    // fontFamilies 배열 저장 (언어별 글꼴 선택용)
    if (props.fontFamilies) {
      this.lastFontFamilies = props.fontFamilies;
    }

    // 글꼴명 — 선택된 언어 카테고리에 따라 표시
    const displayFont = this.getDisplayFontFamily(props);
    if (displayFont) {
      this.ensureFontOption(displayFont);
      this.fontName.value = displayFont;
    }

    // 글자 크기 (HWPUNIT → pt, 1pt = 100 HWPUNIT)
    if (props.fontSize !== undefined) {
      const pt = props.fontSize / 100;
      this.fontSize.value = pt.toFixed(1);
    }

    // 글자색
    if (props.textColor) {
      this.showTextColor(props.textColor);
    }

    // 형광펜 색상 표시
    if (props.shadeColor) {
      this.highlightBar.style.background = props.shadeColor;
    }
  }

  /** Without a document, the tools are gray and get no key. */
  setEnabled(enabled: boolean): void {
    if (!enabled) this.closeStyleMenu();
    this.container.querySelector('#style-bar')!.setAttribute('aria-disabled', String(!enabled));
    for (const element of this.needDocument) element.inert = !enabled;
  }

  /** 선택된 언어 카테고리에 해당하는 글꼴명을 반환한다 */
  private getDisplayFontFamily(props: CharProperties): string | undefined {
    const langVal = this.fontLang.value;
    if (langVal !== 'all' && props.fontFamilies) {
      const idx = parseInt(langVal, 10);
      if (idx >= 0 && idx < props.fontFamilies.length) {
        return props.fontFamilies[idx];
      }
    }
    return props.fontFamily;
  }

  /** 언어 콤보 변경 시 해당 언어의 글꼴명을 드롭다운에 표시한다 */
  private updateFontNameByLang(): void {
    if (!this.lastFontFamilies) return;
    const langVal = this.fontLang.value;
    let displayFont: string | undefined;
    if (langVal === 'all') {
      displayFont = this.lastFontFamilies[0]; // 한글 기준
    } else {
      const idx = parseInt(langVal, 10);
      if (idx >= 0 && idx < this.lastFontFamilies.length) {
        displayFont = this.lastFontFamilies[idx];
      }
    }
    if (displayFont) {
      this.ensureFontOption(displayFont);
      this.fontName.value = displayFont;
    }
  }

  private setActive(btn: HTMLElement, active: boolean): void {
    btn.classList.toggle('active', active);
    if (btn.hasAttribute('aria-pressed')) btn.setAttribute('aria-pressed', String(active));
  }

  /** 대표 글꼴 optgroup을 #font-name 드롭다운에 추가 */
  private populateFontSetOptions(): void {
    const fontSets = userSettings.getAllFontSets().sort((left, right) => compareFontNames(left.name, right.name));
    if (fontSets.length === 0) return;

    // 기존 optgroup 제거 (재호출 대비)
    this.fontName.querySelectorAll('optgroup[data-font-sets]').forEach(g => g.remove());

    const group = document.createElement('optgroup');
    group.dataset.fontSets = '';
    group.label = t('dialog.toolbar.label.xfef286');

    for (const fs of fontSets) {
      const opt = document.createElement('option');
      opt.value = `__fontset__${fs.name}`;
      opt.textContent = `◆ ${fs.name}`;
      group.appendChild(opt);
    }

    this.fontName.insertBefore(group, this.fontName.firstChild);
  }

  /** native select에 없는 글꼴은 상태 동기화용 option만 추가한다. */
  private ensureFontOption(name: string): void {
    const normalized = name.trim();
    if (!normalized || Array.from(this.fontName.options).some(option => option.value === normalized)) return;
    const opt = document.createElement('option');
    opt.value = normalized;
    opt.textContent = normalized;
    this.fontName.appendChild(opt);
  }

  private normalizeFontNames(names: readonly string[]): string[] {
    const seen = new Set<string>();
    const normalized: string[] = [];
    for (const candidate of names) {
      const name = candidate.trim();
      if (!name || seen.has(name)) continue;
      seen.add(name);
      normalized.push(name);
    }
    return normalized;
  }

  private toggleFontMenu(): void {
    if (this.fontMenu) {
      this.closeFontMenu();
    } else {
      this.openFontMenu();
    }
  }

  /** 한컴처럼 범주를 먼저 고르는 글꼴 메뉴를 연다. */
  private openFontMenu(): void {
    if (this.fontMenu) return;
    const menu = document.createElement('div');
    menu.className = 'font-picker-menu';
    menu.setAttribute('role', 'dialog');
    menu.setAttribute('aria-label', t('dialog.toolbar.openFontMenu.label'));

    const categories = document.createElement('div');
    categories.className = 'font-picker-categories';
    categories.setAttribute('role', 'tablist');
    for (const category of FONT_MENU_CATEGORIES) {
      const button = document.createElement('button');
      button.type = 'button';
      button.className = 'font-picker-category';
      button.dataset.category = category.id;
      button.textContent = category.label;
      button.setAttribute('role', 'tab');
      button.addEventListener('click', () => {
        this.fontMenuCategory = category.id;
        this.renderFontMenu(menu);
      });
      categories.appendChild(button);
    }

    const content = document.createElement('div');
    content.className = 'font-picker-content';
    const heading = document.createElement('div');
    heading.className = 'font-picker-heading';
    heading.dataset.role = 'heading';
    const list = document.createElement('div');
    list.className = 'font-picker-list';
    list.dataset.role = 'list';
    list.setAttribute('role', 'listbox');
    content.append(heading, list);
    menu.append(categories, content);

    const rect = this.fontName.getBoundingClientRect();
    placeAtStart(menu, rect, 506, 4);
    menu.style.top = `${Math.min(rect.bottom + 2, window.innerHeight - 360)}px`;
    document.body.appendChild(menu);
    this.fontMenu = menu;
    this.fontName.setAttribute('aria-expanded', 'true');
    this.renderFontMenu(menu);

    const closeOnPointerDown = (event: PointerEvent) => {
      const target = event.target;
      if (target instanceof Node && (menu.contains(target) || this.fontName.contains(target))) return;
      this.closeFontMenu();
    };
    const closeOnKeyDown = (event: KeyboardEvent) => {
      if (event.key === 'Escape') this.closeFontMenu();
    };
    document.addEventListener('pointerdown', closeOnPointerDown, true);
    window.addEventListener('keydown', closeOnKeyDown, true);
    window.addEventListener('resize', this.closeFontMenu);
    this.fontMenuCleanup = () => {
      document.removeEventListener('pointerdown', closeOnPointerDown, true);
      window.removeEventListener('keydown', closeOnKeyDown, true);
      window.removeEventListener('resize', this.closeFontMenu);
    };
  }

  private closeFontMenu = (): void => {
    this.fontMenuCleanup?.();
    this.fontMenuCleanup = null;
    this.fontMenu?.remove();
    this.fontMenu = null;
    this.fontName.setAttribute('aria-expanded', 'false');
  };

  private renderFontMenu(menu: HTMLElement): void {
    const heading = menu.querySelector<HTMLElement>('[data-role="heading"]');
    const list = menu.querySelector<HTMLElement>('[data-role="list"]');
    if (!heading || !list) return;
    const category = FONT_MENU_CATEGORIES.find(item => item.id === this.fontMenuCategory)!;
    const entries = this.getFontMenuEntries(this.fontMenuCategory)
      .sort((left, right) => compareFontNames(left.label, right.label));
    heading.textContent = `${category.label} (${entries.length})`;
    for (const button of menu.querySelectorAll<HTMLButtonElement>('.font-picker-category')) {
      const active = button.dataset.category === this.fontMenuCategory;
      button.classList.toggle('active', active);
      button.setAttribute('aria-selected', String(active));
    }

    const fragment = document.createDocumentFragment();
    if (entries.length === 0) {
      const empty = document.createElement('div');
      empty.className = 'font-picker-empty';
      empty.textContent = t('dialog.toolbar.empty.text');
      fragment.appendChild(empty);
    } else {
      for (const entry of entries) {
        const button = document.createElement('button');
        button.type = 'button';
        button.className = 'font-picker-option';
        button.setAttribute('role', 'option');
        button.setAttribute('aria-selected', String(entry.value === this.fontName.value));
        button.textContent = entry.label;
        button.title = entry.label;
        button.addEventListener('click', () => this.selectFontMenuEntry(entry.value));
        fragment.appendChild(button);
      }
    }
    list.replaceChildren(fragment);
  }

  private getFontMenuEntries(category: FontMenuCategory): FontMenuEntry[] {
    const current = this.fontName.value && !this.fontName.value.startsWith('__fontset__')
      ? [{ value: this.fontName.value, label: this.fontName.value }]
      : [];
    const documentFonts = this.fontMenuDocumentFonts.map(name => ({ value: name, label: name }));
    const baseFonts = BASE_FONTS.map(name => ({ value: name, label: name }));
    const fontSets = userSettings.getAllFontSets().map(fontSet => ({
      value: `__fontset__${fontSet.name}`,
      label: `◆ ${fontSet.name}`,
    }));
    switch (category) {
      case 'current':
        return current;
      case 'document':
        return documentFonts;
      case 'fontSets':
        return fontSets;
      case 'system':
        return getLocalFonts().map(name => ({ value: name, label: name }));
      case 'all':
        return this.uniqueFontMenuEntries([
          ...current,
          ...documentFonts,
          ...baseFonts,
          ...fontSets,
          ...getLocalFonts().map(name => ({ value: name, label: name })),
        ]);
    }
  }

  private uniqueFontMenuEntries(entries: readonly FontMenuEntry[]): FontMenuEntry[] {
    const seen = new Set<string>();
    return entries.filter((entry) => {
      if (seen.has(entry.value)) return false;
      seen.add(entry.value);
      return true;
    });
  }

  private selectFontMenuEntry(value: string): void {
    if (!value) return;
    this.ensureFontOption(value);
    this.fontName.value = value;
    this.fontName.dispatchEvent(new Event('change', { bubbles: true }));
    this.closeFontMenu();
  }

  /** 대표 글꼴 세트 이름으로 FontSet 검색 */
  private findFontSetByName(value: string): FontSet | undefined {
    if (!value.startsWith('__fontset__')) return undefined;
    const name = value.slice('__fontset__'.length);
    return userSettings.getAllFontSets().find(fs => fs.name === name);
  }

  /** 대표 글꼴 세트를 7개 언어에 일괄 적용 */
  private applyFontSet(fs: FontSet): void {
    const langKeys: (keyof Omit<FontSet, 'name'>)[] = [
      'korean', 'english', 'chinese', 'japanese', 'other', 'symbol', 'user',
    ];
    const ids: number[] = [];
    for (let i = 0; i < 7; i++) {
      const fontName = fs[langKeys[i]];
      ids.push(this.wasm.findOrCreateFontIdForLang(i, fontName));
    }
    this.eventBus.emit('format-char', { fontIds: ids } as CharProperties);
  }
}
