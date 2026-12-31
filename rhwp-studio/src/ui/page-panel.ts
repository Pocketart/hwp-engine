/**
 * The page setup in the panel at the right: the paper, the background and the border of the page.
 *
 * Each change goes to the document at once and is one step of the undo list. The scope is this section or the whole
 * document. The dialogs of the menu "Page" stay.
 */
import type { CommandServices } from '@/command/types';
import type { BorderLineProps, PageBorderFillSettings, PageDef } from '@/core/types';
import type { PluginSidePanelSpec } from '@/plugin/types';
import { hwpunitToMm, mmToHwpunit, PAPER_SIZES, paperOf } from '../core/paper.ts';
import { planPageBorder, planPageDef, sectionsOf, type PageChange, type PageScope } from '../core/page-scope.ts';
import { checkField, choiceField, colorField, grid, lengthField, make, section, selectField } from './panel-controls.ts';
import { readingKey } from './direction.ts';
import { t } from '../i18n/index.ts';

const MARGINS = ['marginLeft', 'marginRight', 'marginTop', 'marginBottom', 'marginHeader', 'marginFooter', 'marginGutter'] as const;
type Margin = (typeof MARGINS)[number];
/** Left, right, top, bottom, header, footer and gutter in mm. The first set is that of a new document in Hancom's program. */
const MARGIN_SETS: Record<string, readonly number[]> = {
  normal: [30, 30, 20, 15, 15, 15, 0],
  narrow: [15, 15, 10, 10, 10, 10, 0],
  wide: [40, 40, 30, 25, 15, 15, 0],
};
const SIDES = ['Left', 'Right', 'Top', 'Bottom'] as const;
type Side = (typeof SIDES)[number];
/** The number of a line in the document, and its name. The dialog of the page border has the same choices. */
export const PAGE_LINES = [['0', 'none'], ['1', 'solid'], ['2', 'dash'], ['3', 'dot'], ['4', 'dashDot'], ['5', 'dashDotDot'], ['6', 'longDash'], ['8', 'double'], ['12', 'wave']] as const;
const LINE_WIDTHS = [0.1, 0.12, 0.15, 0.2, 0.25, 0.3, 0.4, 0.5, 0.6, 0.7, 1, 1.5, 2, 3, 4, 5];
export const PAGE_PATTERNS = [['-1', 'none'], ['0', 'horizontal'], ['1', 'vertical'], ['2', 'backslash'], ['3', 'slash'], ['4', 'cross'], ['5', 'diagonalCross']] as const;
const MAX_SPACING_MM = 25;

export const PAGE_PANEL_ID = 'page';

export function pagePanel(services: CommandServices, dispatch: (command: string) => void): PluginSidePanelSpec {
  const { wasm, eventBus } = services;
  let visible = false;
  let root: HTMLElement;
  let scope: PageScope = 'section';
  let current = 0;
  /** The kind of line for the next side that a person switches on. */
  let line: BorderLineProps = { type: 1, width: 0, color: '#000000' };
  let border: PageBorderFillSettings | undefined;
  let page: PageDef | undefined;
  let refresh = (): void => {};
  let flush = (): void => {};
  let message: HTMLElement;

  const run = (operationType: string, plan: (sections: number[]) => PageChange): void => {
    const input = services.getInputHandler();
    if (!input || !services.getContext().hasDocument) return;
    const change = plan(sectionsOf(wasm, current, scope));
    message.textContent = change.refused ?? '';
    if (change.needed) {
      input.executeOperation({
        kind: 'snapshot',
        operationType,
        operation: () => { change.apply(); return input.getCursorPosition(); },
      });
    }
    refresh();
  };
  const setPage = (fields: Partial<PageDef>): void => run('pageSetup', (sections) => planPageDef(wasm, sections, fields));
  const setBorder = (fields: Partial<PageBorderFillSettings>): void => run('pageBorder', (sections) => planPageBorder(wasm, sections, fields));

  /** The paper: size, direction, binding and margins. */
  const paperTab = (): { parts: HTMLElement[]; show(): void; flush(): void } => {
    const paper = selectField({
      label: t('ui.pagePanel.paper.size'),
      choices: [...PAPER_SIZES.map(({ name, mm }) => [name, `${name} (${mm} mm)`] as const), ['custom', t('ui.pagePanel.custom')] as const],
      onChange: (name) => {
        const size = PAPER_SIZES.find((one) => one.name === name);
        if (size) setPage({ width: size.width, height: size.height });
      },
    });
    // The document has the size of the upright paper. The fields show the paper as it is on the screen.
    const width = lengthField({ label: t('ui.pagePanel.paper.width'), onChange: (mm) => setPage({ [page?.landscape ? 'height' : 'width']: mmToHwpunit(mm) }) });
    const height = lengthField({ label: t('ui.pagePanel.paper.height'), onChange: (mm) => setPage({ [page?.landscape ? 'width' : 'height']: mmToHwpunit(mm) }) });
    const direction = choiceField({
      label: t('ui.pagePanel.direction'),
      choices: [
        { value: 'portrait', text: t('ui.pagePanel.direction.portrait'), icon: 'page-portrait' },
        { value: 'landscape', text: t('ui.pagePanel.direction.landscape'), icon: 'page-landscape' },
      ],
      onChange: (value) => setPage({ landscape: value === 'landscape' }),
    });
    const binding = choiceField<string>({
      label: t('ui.pagePanel.binding'),
      choices: [
        { value: '0', text: t('ui.pagePanel.binding.single'), icon: 'binding-single' },
        { value: '1', text: t('ui.pagePanel.binding.facing'), icon: 'binding-facing' },
        { value: '2', text: t('ui.pagePanel.binding.top'), icon: 'binding-top' },
      ],
      onChange: (value) => setPage({ binding: Number(value) }),
    });
    const sets = selectField({
      label: t('ui.pagePanel.margins.set'),
      choices: [...Object.keys(MARGIN_SETS).map((name) => [name, t(`ui.pagePanel.margins.${name}`)] as const), ['custom', t('ui.pagePanel.custom')] as const],
      onChange: (name) => {
        const values = MARGIN_SETS[name];
        if (values) setPage(Object.fromEntries(MARGINS.map((margin, index) => [margin, mmToHwpunit(values[index])])));
      },
    });
    const margins = Object.fromEntries(MARGINS.map((name) => [name, lengthField({
      label: t(`ui.pagePanel.${name}`),
      onChange: (mm) => setPage({ [name]: mmToHwpunit(mm) }),
    })])) as Record<Margin, ReturnType<typeof lengthField>>;
    const lengths = [width, height, ...Object.values(margins)];
    return {
      parts: [
        section(t('ui.pagePanel.paper'), paper.element, grid(width.element, height.element)),
        section(t('ui.pagePanel.direction'), direction.element),
        section(t('ui.pagePanel.binding'), binding.element),
        section(t('ui.pagePanel.margins'), sets.element, grid(...MARGINS.map((name) => margins[name].element))),
      ],
      show: () => {
        const def = page!;
        paper.set(paperOf(def)?.name ?? 'custom');
        width.set(hwpunitToMm(def.landscape ? def.height : def.width));
        height.set(hwpunitToMm(def.landscape ? def.width : def.height));
        direction.set(def.landscape ? 'landscape' : 'portrait');
        binding.set(String(Math.min(def.binding, 2)));
        for (const name of MARGINS) margins[name].set(hwpunitToMm(def[name]));
        sets.set(Object.keys(MARGIN_SETS).find((set) =>
          MARGINS.every((name, index) => hwpunitToMm(def[name]) === MARGIN_SETS[set][index])) ?? 'custom');
      },
      flush: () => { for (const field of lengths) field.flush(); },
    };
  };

  const pagesField = (field: 'hideBorder' | 'hideFill') => choiceField({
    label: t('ui.pagePanel.pages'),
    choices: [{ value: 'all', text: t('ui.pagePanel.pages.all') }, { value: 'exceptFirst', text: t('ui.pagePanel.pages.exceptFirst') }],
    onChange: (value) => setBorder({ [field]: value === 'exceptFirst' }),
  });

  const fillTab = () => {
    const color = colorField({
      label: t('ui.pagePanel.fill.color'),
      none: t('ui.pagePanel.fill.none'),
      onChange: (value) => setBorder(value ? { fillType: 'solid', fillColor: value } : { fillType: 'none', patternType: -1 }),
    });
    const pattern = selectField<string>({
      label: t('ui.pagePanel.fill.pattern'),
      choices: PAGE_PATTERNS.map(([value, name]) => [value, t(`ui.pagePanel.pattern.${name}`)] as const),
      // A pattern is on a color. Without a color it is on white.
      onChange: (value) => setBorder({ patternType: Number(value), ...(border?.fillType === 'solid' ? {} : { fillType: 'solid', fillColor: '#ffffff' }) }),
    });
    const ink = colorField({ label: t('ui.pagePanel.fill.patternColor'), onChange: (value) => setBorder({ patternColor: value ?? '#000000' }) });
    const area = choiceField({
      label: t('ui.pagePanel.fill.area'),
      choices: (['paper', 'page', 'border'] as const).map((value) => ({ value, text: t(`ui.pagePanel.area.${value}`) })),
      onChange: (value) => setBorder({ fillArea: value }),
    });
    const pages = pagesField('hideFill');
    const other = make('p', 'sp-note');
    return {
      parts: [
        section(t('ui.pagePanel.fill'), color.element, other, grid(pattern.element, ink.element)),
        section(t('ui.pagePanel.fill.area'), area.element),
        section(t('ui.pagePanel.pages'), pages.element),
      ],
      show: () => {
        const now = border!;
        const solid = now.fillType === 'solid';
        color.set(solid ? now.fillColor : null);
        other.textContent = now.fillType === 'gradient' ? t('ui.pagePanel.fill.gradient') : now.fillType === 'image' ? t('ui.pagePanel.fill.image') : '';
        pattern.set(String(solid ? now.patternType : -1));
        ink.element.toggleAttribute('inert', !solid || now.patternType < 0);
        ink.set(now.patternColor);
        area.set(now.fillArea);
        pages.set(now.hideFill ? 'exceptFirst' : 'all');
      },
      flush: () => {},
    };
  };

  const borderTab = () => {
    const present = (side: Side): BorderLineProps => border![`border${side}`];
    const isOn = (side: Side): boolean => present(side).type !== 0;
    const setSides = (sides: readonly Side[], value: BorderLineProps): void =>
      setBorder(Object.fromEntries(sides.map((side) => [`border${side}`, { ...value }])));
    /** A new kind of line goes to the sides that have a line. */
    const setLine = (fields: Partial<BorderLineProps>): void => {
      const on = SIDES.filter(isOn);
      if (fields.type === 0) return setSides(SIDES, { ...line, type: 0 });
      line = { ...line, ...fields };
      if (on.length > 0) setSides(on, line);
      else if (fields.type) setSides(SIDES, line);
      else refresh();
    };
    const kind = selectField<string>({
      label: t('ui.pagePanel.line.kind'),
      choices: PAGE_LINES.map(([value, name]) => [value, t(`ui.pagePanel.line.${name}`)] as const),
      onChange: (value) => setLine({ type: Number(value) }),
    });
    const thickness = selectField({
      label: t('ui.pagePanel.line.width'),
      choices: LINE_WIDTHS.map((mm, index) => [String(index), `${mm} mm`] as const),
      onChange: (value) => setLine({ width: Number(value) }),
    });
    const color = colorField({ label: t('ui.pagePanel.line.color'), onChange: (value) => setLine({ color: value ?? '#000000' }) });

    const sides = make('div', 'sp-sides');
    sides.setAttribute('role', 'group');
    sides.setAttribute('aria-label', t('ui.pagePanel.sides'));
    const sideButton = (icon: string, onClick: () => void): HTMLButtonElement => {
      const button = make('button', 'tb-btn');
      button.type = 'button';
      button.title = t(`ui.pagePanel.sides.${icon}`);
      button.setAttribute('aria-label', button.title);
      const picture = make('span', `icon icon-border-${icon}`);
      picture.setAttribute('aria-hidden', 'true');
      button.append(picture);
      button.addEventListener('click', onClick);
      sides.append(button);
      return button;
    };
    const visibleLine = () => ({ ...line, type: line.type || 1 });
    const allSides = sideButton('all', () => setSides(SIDES, visibleLine()));
    const noSides = sideButton('none', () => setSides(SIDES, { ...line, type: 0 }));
    const oneSide = Object.fromEntries((['Top', 'Bottom', 'Left', 'Right'] as const).map((side) => [side,
      sideButton(side.toLowerCase(), () => setSides([side], isOn(side) ? { ...present(side), type: 0 } : visibleLine()))])) as Record<Side, HTMLButtonElement>;

    const basis = choiceField({
      label: t('ui.pagePanel.basis'),
      choices: [{ value: 'page', text: t('ui.pagePanel.basis.page') }, { value: 'paper', text: t('ui.pagePanel.basis.paper') }],
      onChange: (value) => setBorder({ basis: value }),
    });
    const spacing = Object.fromEntries(SIDES.map((side) => [side, lengthField({
      label: t(`ui.pagePanel.margin${side}`),
      max: MAX_SPACING_MM,
      onChange: (mm) => setBorder({ [`spacing${side}`]: mmToHwpunit(mm) }),
    })])) as Record<Side, ReturnType<typeof lengthField>>;
    const header = checkField({ label: t('ui.pagePanel.headerInside'), onChange: (on) => setBorder({ headerInside: on }) });
    const footer = checkField({ label: t('ui.pagePanel.footerInside'), onChange: (on) => setBorder({ footerInside: on }) });
    const pages = pagesField('hideBorder');
    return {
      parts: [
        section(t('ui.pagePanel.line'), sides, kind.element, grid(thickness.element, color.element)),
        section(t('ui.pagePanel.basis'), basis.element, grid(...SIDES.map((side) => spacing[side].element)), header.element, footer.element),
        section(t('ui.pagePanel.pages'), pages.element),
      ],
      show: () => {
        const now = border!;
        const on = SIDES.filter(isOn);
        if (on.length > 0) line = { ...present(on[0]) };
        kind.set(String(on.length > 0 ? line.type : 0));
        thickness.set(String(line.width));
        color.set(line.color);
        allSides.setAttribute('aria-pressed', String(on.length === SIDES.length));
        noSides.setAttribute('aria-pressed', String(on.length === 0));
        for (const side of SIDES) oneSide[side].setAttribute('aria-pressed', String(isOn(side)));
        basis.set(now.basis);
        for (const side of SIDES) spacing[side].set(hwpunitToMm(now[`spacing${side}`]));
        header.set(now.headerInside);
        footer.set(now.footerInside);
        pages.set(now.hideBorder ? 'exceptFirst' : 'all');
      },
      flush: () => { for (const side of SIDES) spacing[side].flush(); },
    };
  };

  const mount = (container: HTMLElement): void => {
    root = container;
    root.classList.add('page-panel');
    const tabs = make('div', 'sp-tabs');
    tabs.setAttribute('role', 'tablist');
    const body = make('div', 'sp-body');
    const pages = ([['paper', paperTab()], ['fill', fillTab()], ['border', borderTab()]] as const).map(([name, content], index) => {
      const tab = make('button', 'sp-tab', t(`ui.pagePanel.tab.${name}`));
      tab.type = 'button';
      tab.id = `page-tab-${name}`;
      tab.setAttribute('role', 'tab');
      tab.setAttribute('aria-controls', `page-panel-${name}`);
      const panel = make('div');
      panel.id = `page-panel-${name}`;
      panel.setAttribute('role', 'tabpanel');
      panel.setAttribute('aria-labelledby', tab.id);
      panel.append(...content.parts);
      tab.addEventListener('click', () => select(index));
      tabs.append(tab);
      body.append(panel);
      return { tab, panel, content };
    });
    const select = (chosen: number): void => {
      message.textContent = '';
      for (const [index, { tab, panel }] of pages.entries()) {
        tab.setAttribute('aria-selected', String(index === chosen));
        tab.tabIndex = index === chosen ? 0 : -1;
        panel.hidden = index !== chosen;
      }
      body.scrollTop = 0;
    };
    tabs.addEventListener('keydown', (event) => {
      const key = readingKey(event.key);
      const step = key === 'ArrowRight' ? 1 : key === 'ArrowLeft' ? -1 : 0;
      if (step === 0) return;
      event.preventDefault();
      const next = (pages.findIndex(({ tab }) => tab === document.activeElement) + step + pages.length) % pages.length;
      select(next);
      pages[next].tab.focus();
    });

    const where = selectField({
      label: t('ui.pagePanel.scope'),
      choices: [['section', ''] as const, ['document', t('ui.pagePanel.scope.document')] as const],
      onChange: (value) => { scope = value; },
    });
    where.element.classList.add('sp-scope');
    message = make('p', 'sp-message');
    message.setAttribute('role', 'alert');
    root.append(tabs, body, message, where.element);
    select(0);

    refresh = () => {
      if (!visible) return;
      const ready = services.getContext().hasDocument;
      body.toggleAttribute('inert', !ready);
      if (!ready) return;
      const total = wasm.getSectionCount();
      current = Math.min(services.getInputHandler()?.getCursorPosition().sectionIndex ?? 0, total - 1);
      page = wasm.getPageDef(current);
      border = wasm.getPageBorderFill(current);
      where.element.hidden = total < 2;
      where.select.options[0].textContent = t('ui.pagePanel.scope.section', { p1: current + 1, p2: total });
      where.set(scope);
      for (const { content } of pages) content.show();
    };
    flush = () => { for (const { content } of pages) content.flush(); };

    // The fields are no part of the text, but undo is for the whole document.
    root.addEventListener('keydown', (event) => {
      if (!(event.metaKey || event.ctrlKey) || event.altKey || !['z', 'y'].includes(event.key.toLowerCase())) return;
      event.preventDefault();
      event.stopPropagation();
      flush();
      dispatch(event.key.toLowerCase() === 'y' || event.shiftKey ? 'edit:redo' : 'edit:undo');
    });
    let frame = 0;
    const later = (): void => {
      if (!visible || frame) return;
      frame = requestAnimationFrame(() => { frame = 0; refresh(); });
    };
    for (const name of ['document-changed', 'history-jumped', 'document-swapped']) {
      eventBus.on(name, () => { message.textContent = ''; later(); });
    }
    eventBus.on('cursor-rect-updated', () => {
      if (visible && services.getInputHandler()?.getCursorPosition().sectionIndex !== current) { flush(); later(); }
    });
  };

  return {
    id: PAGE_PANEL_ID,
    title: t('dialog.pageSetup.matchesPaperPreset.title'),
    defaultWidth: 300,
    mount,
    onVisibilityChange: (open) => {
      if (!open) flush();
      visible = open;
      if (open) refresh();
    },
  };
}
