/**
 * The properties of the selected picture, shape or table in the panel at the right, and of the cells at the caret.
 *
 * It has what a person changes often. The dialog 개체 속성 has the rest, and a button opens it.
 */
import type { CommandServices } from '@/command/types';
import type { CellPathEntry, CellProperties, TableProperties } from '@/core/types';
import type { WasmBridge } from '@/core/wasm-bridge';
import type { PluginSidePanelSpec } from '@/plugin/types';
import { captionPlaceOf, type CaptionPlaceName } from '@/command/caption-place';
import { readTableCellInfosByPath, withCellPathTarget } from '@/engine/cell-block-format';
import { getObjectProps, setObjectProps, type ObjectPropsRef } from '@/engine/object-props';
import { pictureWrap, setPictureWrap, type PictureWrap } from '@/engine/picture-wrap';
import { cellSizeUpdates } from '../core/cell-size.ts';
import { hwpunitToMm, mmToHwpunit } from '../core/paper.ts';
import { breakLineFields } from './break-line-fields.ts';
import { livePanel } from './live-panel.ts';
import { showToast } from './toast.ts';
import { checkField, choiceField, colorField, commandButtons, grid, lengthField, make, numberField, section, selectField, tabbed, textField, type NumberField } from './panel-controls.ts';
import { t } from '../i18n/index.ts';

export const OBJECT_PANEL_ID = 'object';

type Props = Record<string, any>;
interface TableTarget { sec: number; ppi: number; path: CellPathEntry[]; cells: number[] }
type Target = { kind: 'none' } | { kind: 'many' } | { kind: 'object'; type: string; ref: ObjectPropsRef } | ({ kind: 'table' } & TableTarget);

/** From this number, a cell is the caption of a table. */
const CAPTION_CELL = 65534;
const WRAPS = ['InText', 'Square', 'TopAndBottom', 'BehindText', 'InFrontOfText'] as const satisfies readonly PictureWrap[];
const HORIZONTAL = { from: ['Paper', 'Page', 'Column', 'Para'], align: ['Left', 'Center', 'Right', 'Inside', 'Outside'] } as const;
const VERTICAL = { from: ['Paper', 'Page', 'Para'], align: ['Top', 'Center', 'Bottom', 'Inside', 'Outside'] } as const;
const EFFECTS = ['RealPic', 'GrayScale', 'BlackWhite'] as const;
const CAPTIONS = ['none', 'top', 'bottom', 'lt', 'lm', 'lb', 'rt', 'rm', 'rb'] as const;
const SIDES = ['Left', 'Right', 'Top', 'Bottom'] as const;
const MAX_OFFSET_MM = 2000;

const colorOf = (value: number | undefined): string => `#${[0, 8, 16].map((shift) => (((value ?? 0) >> shift) & 0xff).toString(16).padStart(2, '0')).join('')}`;
const numberOf = (color: string): number => Number.parseInt(color.slice(5, 7) + color.slice(3, 5) + color.slice(1, 3), 16);

export function objectPanel(services: CommandServices, dispatch: (command: string) => void, enabled: (command: string) => boolean): PluginSidePanelSpec {
  const { wasm } = services;
  let target: Target = { kind: 'none' };
  let props: Props = {};
  let update = (): void => {};

  const propsOf = (one: Target): Props => {
    if (one.kind === 'object') return one.ref.type === 'equation' ? {} : getObjectProps(wasm, one.ref);
    if (one.kind !== 'table') return {};
    const head = withCellPathTarget(one.path, one.cells[0] ?? 0);
    return { ...wasm.getTablePropertiesByPath(one.sec, one.ppi, head), cell: one.cells.length > 0 ? wasm.getCellPropertiesByPath(one.sec, one.ppi, JSON.stringify(head), one.cells[0]) : undefined };
  };

  const read = (): void => {
    target = { kind: 'none' };
    const input = services.getInputHandler();
    if (!input) return;
    if (input.isMultiPictureSelection()) { target = { kind: 'many' }; return; }
    const picture = input.getSelectedPictureRef();
    if (picture) {
      // A line, a group and an embedded object have the properties of a shape.
      const shape = ['line', 'group', 'ole'].includes(picture.type);
      target = { kind: 'object', type: picture.type, ref: { ...picture, type: shape ? 'shape' : picture.type } as ObjectPropsRef };
      props = propsOf(target);
      return;
    }
    const table = input.getSelectedTableRef();
    const caret = input.getCursorPosition();
    if (!table && (caret.isTextBox || caret.parentParaIndex === undefined || caret.controlIndex === undefined || caret.cellIndex === undefined)) return;
    const flat = [{ controlIndex: table?.ci ?? caret.controlIndex!, cellIndex: table ? 0 : caret.cellIndex!, cellParaIndex: 0 }];
    const own = table ? table.cellPath : caret.cellPath;
    const path = own?.length ? own : flat;
    const cell = path[path.length - 1].cellIndex;
    const cells = table || cell >= CAPTION_CELL ? [] : input.getResolvedCellSelection()?.cellIndices ?? [cell];
    target = { kind: 'table', sec: table?.sec ?? caret.sectionIndex, ppi: table?.ppi ?? caret.parentParaIndex!, path, cells };
    props = propsOf(target);
  };

  /** If an edit moved the object, another one can be at its old place. */
  const isSame = (): boolean => {
    try { return JSON.stringify(propsOf(target)) === JSON.stringify(props); } catch { return false; }
  };
  const refuse = (): void => {
    update();
    showToast({ message: t('toast.objectChanged') });
  };
  /** One change is one step of undo. */
  const change = (operationType: string, apply: (wasm: WasmBridge) => void): void => {
    const input = services.getInputHandler();
    if (!input) return;
    if (!isSame()) { refuse(); return; }
    const caret = input.getPositionOutsideSelectedPicture() ?? input.getCursorPosition();
    try {
      input.executeOperation({ kind: 'snapshot', operationType, operation: (wasm) => { apply(wasm); return caret; } });
    } catch (error) { console.warn('[object-panel]', error); }
    update();
  };
  const set = (values: Props): void => {
    const now = target;
    if (now.kind === 'object') change('objectProps', (wasm) => { setObjectProps(wasm, now.ref, values); });
    if (now.kind === 'table') change('objectProps', (wasm) => { wasm.setTablePropertiesByPath(now.sec, now.ppi, now.path, values as Partial<TableProperties>); });
  };
  const setCells = (values: Partial<CellProperties>): void => {
    const now = target;
    if (now.kind !== 'table' || now.cells.length === 0) return;
    change('cellProps', (wasm) => { for (const cell of now.cells) wasm.setCellPropertiesByPath(now.sec, now.ppi, withCellPathTarget(now.path, cell), cell, values); });
  };
  const resizeCells = (size: { width?: number; height?: number }): void => {
    const now = target;
    if (now.kind !== 'table') return;
    if (!isSame()) { refuse(); return; }
    const boxes = readTableCellInfosByPath(wasm, now.sec, now.ppi, now.path).map((info, cell) => {
      const { width, height } = wasm.getCellPropertiesByPath(now.sec, now.ppi, JSON.stringify(withCellPathTarget(now.path, cell)), cell);
      return { ...info, width, height };
    });
    const updates = cellSizeUpdates(boxes, now.cells, size);
    if (updates.length > 0) change('resizeCells', (wasm) => { wasm.resizeTableCellsByPath(now.sec, now.ppi, JSON.stringify(now.path), updates); });
  };

  /** Where the object is: in the text or beside it, and its distance from the paper, the page, the column or the paragraph. */
  const placeSection = () => {
    const wrap = selectField<PictureWrap>({
      label: t('ui.objectPanel.wrap'),
      choices: WRAPS.map((name) => [name, t(`menu.context.pictureWrap.${name}`)] as const),
      onChange: (value) => {
        const now = target;
        if (now.kind === 'object') change('wrapPicture', (wasm) => { setPictureWrap(wasm, now.ref, value, () => services.getInputHandler()?.getObjectBox({ ...now.ref, type: now.type }) ?? null); });
        else set(value === 'InText' ? { treatAsChar: true } : { treatAsChar: false, textWrap: value });
      },
    });
    const axis = (side: 'horz' | 'vert', { from, align }: typeof HORIZONTAL | typeof VERTICAL) => {
      const relative = selectField<string>({
        label: t(`ui.objectPanel.${side}From`), choices: from.map((name) => [name, t(`ui.objectPanel.from.${name}`)] as const), onChange: (value) => set({ [`${side}RelTo`]: value }),
      });
      const edge = selectField<string>({
        label: t(`ui.objectPanel.${side}Align`), choices: align.map((name) => [name, t(`ui.objectPanel.align.${name}`)] as const), onChange: (value) => set({ [`${side}Align`]: value }),
      });
      const offset = numberField({
        label: t(`ui.objectPanel.${side}Offset`), unit: 'mm', min: -MAX_OFFSET_MM, max: MAX_OFFSET_MM, onChange: (mm) => set({ [`${side}Offset`]: mmToHwpunit(mm) }),
      });
      return {
        fields: [relative.element, edge.element, offset.element],
        offset,
        show: () => { relative.set(props[`${side}RelTo`]); edge.set(props[`${side}Align`]); offset.set(hwpunitToMm(props[`${side}Offset`] ?? 0)); },
      };
    };
    const axes = [axis('horz', HORIZONTAL), axis('vert', VERTICAL)];
    const places = axes.map(({ fields }) => grid(...fields));
    const inPage = checkField({ label: t('ui.objectPanel.inPage'), onChange: (on) => set({ restrictInPage: on }) });
    const overlap = checkField({ label: t('ui.objectPanel.overlap'), onChange: (on) => set({ allowOverlap: on }) });
    return {
      element: section(t('ui.objectPanel.place'), wrap.element, ...places, inPage.element, overlap.element),
      show: () => {
        const now = pictureWrap(props);
        wrap.set(now);
        for (const one of [...places, inPage.element, overlap.element]) one.hidden = now === 'InText';
        for (const one of axes) one.show();
        inPage.set(!!props.restrictInPage);
        overlap.set(!!props.allowOverlap);
      },
      fields: axes.map(({ offset }) => offset),
    };
  };

  const captionSection = () => {
    const place = selectField<string>({
      label: t('ui.objectPanel.captionPlace'),
      choices: CAPTIONS.map((name) => [name, t(`ui.objectPanel.caption.${name}`)] as const),
      onChange: (name) => dispatch(`insert:caption-${name}`),
    });
    return {
      element: section(t('ui.objectPanel.caption'), place.element),
      show: () => { place.set(captionPlaceOf(props) satisfies CaptionPlaceName | 'none'); place.select.disabled = !enabled('insert:caption-none'); },
    };
  };

  /** The page of a picture, a shape and the like */
  const objectPage = () => {
    let keepRatio = true;
    const resize = (side: 'width' | 'height', mm: number): void => {
      const other = side === 'width' ? 'height' : 'width';
      const value = mmToHwpunit(mm);
      set({ [side]: value, ...(keepRatio && props[side] > 0 ? { [other]: Math.max(1, Math.round((props[other] * value) / props[side])) } : {}) });
    };
    const width = numberField({ label: t('ui.objectPanel.width'), unit: 'mm', min: 0.1, onChange: (mm) => resize('width', mm) });
    const height = numberField({ label: t('ui.objectPanel.height'), unit: 'mm', min: 0.1, onChange: (mm) => resize('height', mm) });
    const ratio = checkField({ label: t('ui.objectPanel.ratio'), onChange: (on) => { keepRatio = on; } });
    const fixed = checkField({ label: t('ui.objectPanel.fixed'), onChange: (on) => set({ sizeProtect: on }) });
    const angle = numberField({ label: t('ui.objectPanel.angle'), unit: '°', min: -360, max: 360, step: 1, digits: 0, onChange: (value) => set({ rotationAngle: value }) });
    const turn = commandButtons(['rotate-ccw', 'rotate-cw', 'flip-horz', 'flip-vert'].map((name) => ({ id: `insert:${name}`, text: t(`ui.objectPanel.${name}`) })), dispatch);
    const place = placeSection();
    const order = commandButtons(['front', 'forward', 'backward', 'back'].map((name) => ({ id: `insert:arrange-${name}`, text: t(`ui.objectPanel.${name}`) })), dispatch);
    const orderSection = section(t('menu.context.pictureOrder'), order);

    const percent = (name: 'brightness' | 'contrast' | 'transparency', min: number) => numberField({
      label: t(`ui.objectPanel.${name}`), unit: '%', min, max: 100, step: 5, digits: 0, onChange: (value) => set({ [name]: value }),
    });
    const [brightness, contrast, transparency] = [percent('brightness', -100), percent('contrast', -100), percent('transparency', 0)];
    const effect = selectField<string>({
      label: t('ui.objectPanel.effect'), choices: EFFECTS.map((name) => [name, t(`ui.objectPanel.effect.${name}`)] as const), onChange: (value) => set({ effect: value }),
    });
    const pictureTools = commandButtons([
      { id: 'insert:picture-crop', text: t('command.insert.pictureCrop.label') }, { id: 'insert:picture-replace', text: t('command.insert.pictureReplace.label') },
      { id: 'insert:picture-save', text: t('command.insert.pictureSave.label') },
    ], dispatch);
    const pictureSection = section(t('ui.objectPanel.picture'), grid(effect.element, transparency.element, brightness.element, contrast.element), pictureTools);

    const line = colorField({ label: t('ui.objectPanel.lineColor'), none: t('ui.objectPanel.noLine'), onChange: (color) => set(color ? { borderColor: numberOf(color), lineType: props.lineType || 1 } : { lineType: 0 }) });
    const thickness = numberField({ label: t('ui.objectPanel.lineWidth'), unit: 'mm', min: 0.1, max: 20, step: 0.1, onChange: (mm) => set({ borderWidth: mmToHwpunit(mm) }) });
    const fill = colorField({ label: t('ui.objectPanel.fill'), none: t('ui.pagePanel.fill.none'), onChange: (color) => set(color ? { fillType: 'solid', fillBgColor: numberOf(color) } : { fillType: 'none' }) });
    const shapeSection = section(t('ui.objectPanel.lineAndFill'), grid(line.element, thickness.element), fill.element);

    const caption = captionSection();
    const description = textField({ label: t('ui.objectPanel.description'), lines: 2, onCommit: (text) => set({ description: text }) });
    const descriptionSection = section(t('ui.objectPanel.information'), description.element);
    const equation = commandButtons([{ id: 'insert:equation-edit', text: t('menu.context.equationEdit') }], dispatch);
    const chart = commandButtons([{ id: 'insert:chart-data-edit', text: t('menu.context.chartDataEdit') }], dispatch);
    const more = commandButtons([{ id: 'format:object-properties', text: t('command.format.objectProperties.label') }, { id: 'insert:picture-delete', text: t('command.insert.pictureDelete.label') }], dispatch);
    const sizeSection = section(t('ui.objectPanel.size'), grid(width.element, height.element), ratio.element, fixed.element);
    const turnSection = section(t('menu.context.pictureTurn'), angle.element, turn);
    const root = make('div');
    root.append(equation, chart, sizeSection, turnSection, place.element, orderSection, pictureSection, shapeSection, caption.element, descriptionSection, section(t('ui.panels.more'), more));
    const lengths: NumberField[] = [width, height, angle, ...place.fields, brightness, contrast, transparency, thickness];
    return {
      root,
      flush: () => { for (const field of lengths) field.flush(); },
      show: (type: string) => {
        const image = type === 'image';
        const shape = type === 'shape' || type === 'line';
        const known = type !== 'equation';
        equation.hidden = type !== 'equation';
        chart.hidden = !enabled('insert:chart-data-edit');
        for (const one of [sizeSection, place.element, descriptionSection]) one.hidden = !known;
        turnSection.hidden = !image && type !== 'shape';
        orderSection.hidden = !known || !!props.treatAsChar;
        pictureSection.hidden = !image;
        shapeSection.hidden = !shape;
        caption.element.hidden = !known || type === 'group';
        fill.element.hidden = type === 'line';
        for (const buttons of [equation, turn, order, pictureTools, more]) buttons.refresh(enabled);
        if (!known) return;
        width.set(hwpunitToMm(props.width ?? 0));
        height.set(hwpunitToMm(props.height ?? 0));
        for (const field of [width, height, angle]) field.disable(!!props.sizeProtect);
        ratio.set(keepRatio);
        fixed.set(!!props.sizeProtect);
        angle.set(props.rotationAngle ?? 0);
        place.show();
        caption.show();
        description.set(props.description ?? '');
        if (image) {
          brightness.set(props.brightness ?? 0);
          contrast.set(props.contrast ?? 0);
          transparency.set(props.transparency ?? 0);
          effect.set(props.effect ?? 'RealPic');
        }
        if (shape) {
          line.set(props.lineType ? colorOf(props.borderColor) : null);
          thickness.set(hwpunitToMm(props.borderWidth ?? 0));
          fill.set(props.fillType === 'solid' ? colorOf(props.fillBgColor) : null);
        }
      },
    };
  };

  const tableParts = () => {
    const place = placeSection();
    const split = selectField<string>({
      label: t('ui.objectPanel.pageBreak'),
      choices: ['2', '1', '0'].map((value) => [value, t(`ui.objectPanel.pageBreak.${value}`)] as const),
      onChange: (value) => set({ pageBreak: Number(value) }),
    });
    const repeat = checkField({ label: t('ui.objectPanel.repeatHeader'), onChange: (on) => set({ repeatHeader: on }) });
    const breakLine = breakLineFields((line) => set({ breakLine: line }));
    const fixed = checkField({ label: t('ui.objectPanel.fixed'), onChange: (on) => set({ sizeProtect: on }) });
    const caption = captionSection();
    const rows = commandButtons([
      { id: 'table:insert-row-col', text: t('command.table.insertRowCol.label') }, { id: 'table:delete-row-col', text: t('command.table.deleteRowCol.label') },
      { id: 'table:split', text: t('command.table.split.registryLabel') }, { id: 'table:attach', text: t('command.table.attach.registryLabel') },
    ], dispatch);
    const more = commandButtons([{ id: 'table:cell-props', text: t('command.table.cellProps.label') }, { id: 'table:delete', text: t('command.table.delete.registryLabel') }], dispatch);
    return {
      parts: [
        section(t('ui.objectPanel.rows'), rows),
        section(t('ui.objectPanel.pages'), split.element, repeat.element, breakLine.element),
        place.element,
        caption.element,
        section(t('ui.panels.more'), fixed.element, more),
      ],
      flush: () => { for (const field of place.fields) field.flush(); },
      show: () => {
        place.show();
        caption.show();
        split.set(String(props.pageBreak ?? 0));
        repeat.set(!!props.repeatHeader);
        breakLine.set(props.breakLine ?? null);
        fixed.set(!!props.sizeProtect);
        rows.refresh(enabled);
        more.refresh(enabled);
      },
    };
  };

  const cellParts = () => {
    const width = numberField({ label: t('ui.objectPanel.width'), unit: 'mm', min: 0.5, onChange: (mm) => resizeCells({ width: mmToHwpunit(mm) }) });
    const height = numberField({ label: t('ui.objectPanel.height'), unit: 'mm', min: 0.5, onChange: (mm) => resizeCells({ height: mmToHwpunit(mm) }) });
    const equal = commandButtons(['table:cell-width-equal', 'table:cell-height-equal'].map((id) => ({ id, text: t(`command.table.${id === 'table:cell-width-equal' ? 'cellWidthEqual' : 'cellHeightEqual'}.label`) })), dispatch);
    const align = choiceField<string>({
      label: t('ui.objectPanel.cellAlign'),
      choices: ['Top', 'Center', 'Bottom'].map((name, index) => ({ value: String(index), text: t(`ui.objectPanel.align.${name}`) })),
      onChange: (value) => setCells({ verticalAlign: Number(value) }),
    });
    const vertical = checkField({ label: t('ui.objectPanel.verticalText'), onChange: (on) => setCells({ textDirection: on ? 1 : 0 }) });
    const inner = checkField({ label: t('ui.objectPanel.innerMargin'), onChange: (on) => setCells({ applyInnerMargin: on }) });
    const paddings = SIDES.map((side) => ({ side, field: lengthField({ label: t(`ui.objectPanel.side.${side}`), max: 100, onChange: (mm) => setCells({ applyInnerMargin: true, [`padding${side}`]: mmToHwpunit(mm) }) }) }));
    const sides = grid(...paddings.map(({ field }) => field.element));
    const fill = colorField({
      label: t('ui.objectPanel.cellFill'), none: t('ui.pagePanel.fill.none'),
      onChange: (color) => setCells(color ? { fillType: 'solid', fillColor: color, patternColor: '#000000', patternType: -1 } : { fillType: 'none' }),
    });
    const border = commandButtons([{ id: 'table:border-each', text: t('command.table.borderEach.registryLabel') }], dispatch);
    const header = checkField({ label: t('ui.objectPanel.headerCell'), onChange: (on) => setCells({ isHeader: on }) });
    const protect = checkField({ label: t('ui.objectPanel.protect'), onChange: (on) => setCells({ cellProtect: on }) });
    const join = commandButtons([{ id: 'table:cell-merge', text: t('command.table.cellMerge.label') }, { id: 'table:cell-split', text: t('command.table.cellSplit.label') }], dispatch);
    return {
      parts: [
        section(t('ui.objectPanel.size'), grid(width.element, height.element), equal, join),
        section(t('ui.objectPanel.cellAlign'), align.element, vertical.element),
        section(t('ui.objectPanel.cellFill'), fill.element, border),
        section(t('ui.objectPanel.innerMargins'), inner.element, sides),
        section(t('ui.objectPanel.attributes'), header.element, protect.element),
      ],
      flush: () => { for (const field of [width, height, ...paddings.map((one) => one.field)]) field.flush(); },
      show: (cell: CellProperties) => {
        width.set(hwpunitToMm(cell.width));
        height.set(hwpunitToMm(cell.height));
        for (const field of [width, height]) field.disable(!!props.sizeProtect);
        align.set(String(cell.verticalAlign));
        vertical.set(cell.textDirection !== 0);
        inner.set(cell.applyInnerMargin);
        sides.hidden = !cell.applyInnerMargin;
        for (const { side, field } of paddings) field.set(hwpunitToMm(cell[`padding${side}`]));
        fill.set(cell.fillType === 'solid' ? cell.fillColor ?? null : null);
        header.set(cell.isHeader);
        protect.set(!!cell.cellProtect);
        for (const buttons of [equal, border, join]) buttons.refresh(enabled);
      },
    };
  };

  return livePanel(services, dispatch, {
    id: OBJECT_PANEL_ID,
    title: t('ui.panels.object'),
    events: ['picture-object-selection-changed', 'table-object-selection-changed', 'cursor-cell-changed', 'cell-selection-phase-changed', 'cursor-rect-updated'],
    build: (refresh) => {
      update = refresh;
      const empty = make('p', 'sp-note sp-empty');
      const object = objectPage();
      const table = tableParts();
      const cell = cellParts();
      const tabs = tabbed('object', [
        { name: 'cell', title: t('ui.objectPanel.tab.cell'), parts: cell.parts },
        { name: 'table', title: t('ui.objectPanel.tab.table'), parts: table.parts },
      ]);
      const [bar, body] = tabs.parts;
      const objectBody = make('div', 'sp-body');
      objectBody.append(object.root);
      let hadCells = false;
      return {
        parts: [empty, bar, body, objectBody],
        flush: () => {
          if (target.kind === 'object') object.flush();
          if (target.kind === 'table') { table.flush(); if (target.cells.length > 0) cell.flush(); }
        },
        refresh: () => {
          try { read(); } catch (error) { console.warn('[object-panel]', error); target = { kind: 'none' }; }
          const isTable = target.kind === 'table';
          bar.hidden = body.hidden = !isTable;
          objectBody.hidden = target.kind !== 'object';
          empty.hidden = isTable || target.kind === 'object';
          empty.textContent = t(target.kind === 'many' ? 'ui.objectPanel.many' : 'ui.objectPanel.none');
          if (target.kind === 'object') object.show(target.type);
          if (target.kind !== 'table') { hadCells = false; return; }
          const cells = props.cell !== undefined;
          bar.querySelector<HTMLButtonElement>('#object-tab-cell')!.disabled = !cells;
          // A selected table has no cells to change. The caret in a cell starts with the cells.
          if (cells !== hadCells) tabs.select(cells ? 'cell' : 'table');
          hadCells = cells;
          table.show();
          if (cells) cell.show(props.cell);
        },
      };
    },
  });
}
