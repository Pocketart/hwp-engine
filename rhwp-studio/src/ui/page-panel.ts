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
import { LINE_KINDS, LINE_WIDTHS } from '../core/line-choices.ts';
import { planPageBorder, planPageDef, sectionsOf, type PageChange, type PageScope } from '../core/page-scope.ts';
import { livePanel } from './live-panel.ts';
import { checkField, choiceField, colorField, grid, lengthField, make, section, selectField, switchRow, tabbed } from './panel-controls.ts';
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
export const PAGE_LINES = LINE_KINDS;
export const PAGE_PATTERNS = [['-1', 'none'], ['0', 'horizontal'], ['1', 'vertical'], ['2', 'backslash'], ['3', 'slash'], ['4', 'cross'], ['5', 'diagonalCross']] as const;
const MAX_SPACING_MM = 25;

export const PAGE_PANEL_ID = 'page';

export function pagePanel(services: CommandServices, dispatch: (command: string) => void): PluginSidePanelSpec {
  const { wasm, eventBus } = services;
  let scope: PageScope = 'section';
  let current = 0;
  let total = 1;
  /** The kind of line for the next side that a person switches on. */
  let line: BorderLineProps = { type: 1, width: 0, color: '#000000' };
  let border: PageBorderFillSettings | undefined;
  let page: PageDef | undefined;
  let refresh = (): void => {};
  let message: HTMLElement;

  const run = (operationType: string, plan: (sections: number[]) => PageChange): void => {
    const input = services.getInputHandler();
    if (!input || !services.getContext().hasDocument) return;
    // After an edit, another section can have this number.
    if (wasm.getSectionCount() !== total) {
      refresh();
      message.textContent = t('toast.objectChanged');
      return;
    }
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

    const visibleLine = () => ({ ...line, type: line.type || 1 });
    const sides = switchRow(t('ui.pagePanel.sides'), ['all', 'none', 'top', 'bottom', 'left', 'right'].map((name) =>
      ({ name, text: t(`ui.pagePanel.sides.${name}`), icon: `border-${name}` })), (name) => {
      const side = SIDES.find((one) => one.toLowerCase() === name);
      if (side) setSides([side], isOn(side) ? { ...present(side), type: 0 } : visibleLine());
      else setSides(SIDES, name === 'all' ? visibleLine() : { ...line, type: 0 });
    });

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
        section(t('ui.pagePanel.line'), sides.element, kind.element, grid(thickness.element, color.element)),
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
        sides.set(new Set([...on.map((side) => side.toLowerCase()), ...(on.length === SIDES.length ? ['all'] : on.length === 0 ? ['none'] : [])]));
        basis.set(now.basis);
        for (const side of SIDES) spacing[side].set(hwpunitToMm(now[`spacing${side}`]));
        header.set(now.headerInside);
        footer.set(now.footerInside);
        pages.set(now.hideBorder ? 'exceptFirst' : 'all');
      },
      flush: () => { for (const side of SIDES) spacing[side].flush(); },
    };
  };

  return livePanel(services, dispatch, {
    id: PAGE_PANEL_ID,
    title: t('dialog.pageSetup.matchesPaperPreset.title'),
    events: ['page-panel-section'],
    build: (update) => {
      refresh = update;
      const contents = { paper: paperTab(), fill: fillTab(), border: borderTab() };
      message = make('p', 'sp-message');
      message.setAttribute('role', 'alert');
      const tabs = tabbed('page', Object.entries(contents).map(([name, { parts }]) => ({ name, title: t(`ui.pagePanel.tab.${name}`), parts })),
        () => { message.textContent = ''; });
      const where = selectField({
        label: t('ui.pagePanel.scope'),
        choices: [['section', ''] as const, ['document', t('ui.pagePanel.scope.document')] as const],
        onChange: (value) => { scope = value; },
      });
      where.element.classList.add('sp-scope');
      const flush = (): void => { for (const content of Object.values(contents)) content.flush(); };

      for (const name of ['document-changed', 'history-jumped', 'document-swapped']) eventBus.on(name, () => { message.textContent = ''; });
      eventBus.on('cursor-rect-updated', () => {
        if (services.getInputHandler()?.getCursorPosition().sectionIndex === current) return;
        flush();
        eventBus.emit('page-panel-section');
      });
      return {
        parts: [...tabs.parts, message, where.element],
        flush,
        refresh: () => {
          total = wasm.getSectionCount();
          current = Math.min(services.getInputHandler()?.getCursorPosition().sectionIndex ?? 0, total - 1);
          page = wasm.getPageDef(current);
          border = wasm.getPageBorderFill(current);
          where.element.hidden = total < 2;
          where.select.options[0].textContent = t('ui.pagePanel.scope.section', { p1: current + 1, p2: total });
          where.set(scope);
          for (const content of Object.values(contents)) content.show();
        },
      };
    },
  });
}
