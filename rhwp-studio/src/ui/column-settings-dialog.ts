import { ModalDialog } from './dialog';
import type { WasmBridge } from '@/core/wasm-bridge';
import type { EventBus } from '@/core/event-bus';
import type { CommandServices } from '@/command/types';
import { COLUMN_GAP, COLUMN_PRESETS, evenColumns, LEAST_COLUMN, mostColumns, presetColumns, presetOf, withGap, withSameWidth, withWidth,
  type ColumnLayout, type ColumnPreset } from '@/core/column-layout';
import { hwpunitToMm, mmToHwpunit } from '@/core/paper';
import { sectionsOf, type PageScope } from '@/core/page-scope';
import { applyThroughRouter } from './dialog-apply';
import { showToast } from './toast';
import { LINE_WIDTHS } from '@/core/line-choices';
import { checkField, choiceField, colorField, grid, lengthField, make, numberField, section, selectField } from './panel-controls';
import { t } from '../i18n/index.ts';

const PRESET_ICONS: Record<ColumnPreset, string> = { one: 'columns-1', two: 'columns-2', three: 'columns-3', left: 'columns-left', right: 'columns-right' };
const PRESET_NAMES = {
  one: 'command.page.col1.label', two: 'command.page.col2.label', three: 'command.page.col3.label', left: 'command.page.colLeft.label', right: 'command.page.colRight.label',
} as const;
/** Hancom's program offers these lines between columns. */
const LINE_KINDS = ['1', '2', '3', '4', '5', '6', '7', '8', '9', '10', '11'];
/** The line that a person gets first */
const FIRST_LINE = { separatorType: 1, separatorWidth: 1 };

/** 단 설정: number, widths, gaps, direction and the line of the columns. The document changes with OK. */
export class ColumnSettingsDialog extends ModalDialog {
  private layout!: ColumnLayout;
  private scope: PageScope = 'section';
  private opened = '';
  private refresh = (): void => {};
  private readonly message = make('p', 'form-dialog-error');

  constructor(private readonly wasm: WasmBridge, private readonly eventBus: EventBus, private readonly sectionIdx: number, private readonly services?: CommandServices) {
    super(t('command.page.colSettings.label').replace(/\.+$/, ''), 500);
  }

  /** The number of sections and the columns of this one. Another section can have this number after an edit. */
  private sections(): string {
    const count = this.wasm.getSectionCount();
    return JSON.stringify([count, this.sectionIdx < count ? this.wasm.getColumnDef(this.sectionIdx) : null]);
  }

  protected createBody(): HTMLElement {
    this.layout = this.wasm.getColumnDef(this.sectionIdx);
    this.opened = this.sections();
    this.message.setAttribute('role', 'alert');
    const change = (values: Partial<ColumnLayout>): void => {
      Object.assign(this.layout, values);
      this.layout.columnCount = this.layout.columns.length;
      this.message.textContent = '';
      this.refresh();
    };

    const preset = choiceField<ColumnPreset>({
      label: t('dialog.columnSettings.presets'),
      choices: COLUMN_PRESETS.map((value) => ({ value, text: t(PRESET_NAMES[value]), icon: PRESET_ICONS[value] })),
      onChange: (value) => change(presetColumns(value, this.layout.bodyWidth)),
    });
    const count = numberField({
      label: t('dialog.columnSettings.count'), min: 1, max: mostColumns(this.layout.bodyWidth), step: 1, digits: 0,
      onChange: (value) => change({ columns: evenColumns(Math.round(value), this.layout.columns[0].gap || COLUMN_GAP, this.layout.bodyWidth), sameWidth: true }),
    });
    const kind = selectField({
      label: t('dialog.columnSettings.type'),
      choices: (['normal', 'balanced', 'parallel'] as const).map((name, index) => [String(index), t(`dialog.columnSettings.type.${name}`)] as const),
      onChange: (value) => change({ columnType: Number(value) }),
    });
    const direction = selectField({
      label: t('dialog.columnSettings.direction'),
      choices: (['left', 'right', 'mirror'] as const).map((name, index) => [String(index), t(`dialog.columnSettings.direction.${name}`)] as const),
      onChange: (value) => change({ direction: Number(value) }),
    });

    const line = checkField({
      label: t('dialog.columnSettings.separator'),
      onChange: (on) => change(on ? FIRST_LINE : { separatorType: 0 }),
    });
    const lineKind = selectField({
      label: t('ui.pagePanel.line.kind'),
      choices: LINE_KINDS.map((value) => [value, t(`option.diagonalLineTypeOptions.${value}`)] as const),
      onChange: (value) => change({ separatorType: Number(value) }),
    });
    const lineWidth = selectField({
      label: t('ui.pagePanel.line.width'),
      choices: LINE_WIDTHS.map((mm, index) => [String(index), `${mm} mm`] as const),
      onChange: (value) => change({ separatorWidth: Number(value) }),
    });
    const lineColor = colorField({ label: t('ui.pagePanel.line.color'), onChange: (color) => change({ separatorColor: color ?? '#000000' }) });
    const lineParts = grid(lineKind.element, lineWidth.element, lineColor.element);

    const same = checkField({
      label: t('dialog.columnSettings.sameWidth'),
      onChange: (on) => change(on
        ? { sameWidth: true, columns: evenColumns(this.layout.columnCount, this.layout.columns[0].gap, this.layout.bodyWidth) }
        : { sameWidth: false }),
    });
    const sizes = make('div', 'column-sizes');
    const showSizes = (): void => {
      const { columns, sameWidth } = this.layout;
      const rows = sameWidth ? 1 : columns.length;
      if (sizes.childElementCount !== rows || sizes.dataset.same !== String(sameWidth)) {
        sizes.dataset.same = String(sameWidth);
        sizes.replaceChildren(...Array.from({ length: rows }, (_, index) => this.sizeRow(index, change)));
      }
      for (const field of this.sizeFields) field();
    };

    const preview = make('div', 'column-preview');
    preview.setAttribute('aria-hidden', 'true');
    const showPreview = (): void => {
      const { columns, separatorType, separatorColor } = this.layout;
      preview.replaceChildren(...columns.flatMap(({ width, gap }) => {
        const text = make('span', 'column-preview-text');
        text.style.flexGrow = String(width);
        const space = make('span', 'column-preview-gap');
        space.style.flexGrow = String(gap);
        if (separatorType !== 0) {
          const between = make('span', 'column-preview-line');
          between.style.background = separatorColor;
          space.append(between);
        }
        return gap || separatorType !== 0 ? [text, space] : [text];
      }));
      if (columns.length > 0 && preview.lastElementChild?.className === 'column-preview-gap') preview.lastElementChild.remove();
    };

    const sections = this.wasm.getSectionCount();
    const scope = selectField<PageScope>({
      label: t('ui.pagePanel.scope'),
      choices: [
        ['section', t('ui.pagePanel.scope.section', { p1: this.sectionIdx + 1, p2: sections })],
        ['document', t('ui.pagePanel.scope.document')],
      ],
      onChange: (value) => { this.scope = value; },
    });
    scope.set(this.scope);

    this.refresh = () => {
      const { layout } = this;
      const single = layout.columnCount < 2;
      preset.set(presetOf(layout) as ColumnPreset);
      count.set(layout.columnCount);
      kind.set(String(layout.columnType));
      direction.set(String(layout.direction));
      line.set(layout.separatorType !== 0);
      lineKind.set(String(layout.separatorType || FIRST_LINE.separatorType));
      lineWidth.set(String(layout.separatorWidth));
      lineColor.set(layout.separatorColor);
      same.set(layout.sameWidth);
      lineParts.hidden = layout.separatorType === 0;
      for (const { select } of [kind, direction]) select.disabled = single;
      for (const { element } of [line, same]) element.querySelector('input')!.disabled = single;
      sizes.hidden = single;
      showSizes();
      showPreview();
    };
    this.refresh();

    const body = make('div', 'form-dialog column-dialog');
    body.append(
      section(t('dialog.columnSettings.presets'), preset.element, preview),
      grid(count.element, kind.element, direction.element),
      section(t('dialog.columnSettings.sizes'), same.element, sizes),
      section(t('dialog.columnSettings.separatorPart'), line.element, lineParts),
      ...(sections > 1 ? [scope.element] : []),
      this.message,
    );
    return body;
  }

  /** Each entry shows one value of the document in its field. */
  private sizeFields: (() => void)[] = [];

  /** Width and gap of one column, or of all columns if they have the same width. */
  private sizeRow(index: number, change: (values: Partial<ColumnLayout>) => void): HTMLElement {
    if (index === 0) this.sizeFields = [];
    const { layout } = this;
    const row = make('div', 'column-size');
    if (!layout.sameWidth) row.append(make('span', 'column-size-name', t('dialog.columnSettings.column', { p1: index + 1 })));
    const most = hwpunitToMm(layout.bodyWidth);
    const width = lengthField({
      label: t('dialog.columnSettings.width'), max: most,
      onChange: (mm) => change({
        columns: layout.sameWidth
          ? withSameWidth(layout.columnCount, mmToHwpunit(mm), layout.bodyWidth)
          : withWidth(layout.columns, index, mmToHwpunit(mm)),
      }),
    });
    this.sizeFields.push(() => width.set(hwpunitToMm(layout.columns[index].width)));
    row.append(width.element);
    if (index < layout.columns.length - 1) {
      const gap = lengthField({
        label: t('dialog.columnSettings.gap'), max: most,
        onChange: (mm) => change({
          columns: layout.sameWidth
            ? evenColumns(layout.columnCount, mmToHwpunit(mm), layout.bodyWidth)
            : withGap(layout.columns, index, mmToHwpunit(mm)),
        }),
      });
      this.sizeFields.push(() => gap.set(hwpunitToMm(layout.columns[index].gap)));
      row.append(gap.element);
    }
    return row;
  }

  protected onConfirm(): boolean {
    const { columns, sameWidth, columnCount, columnType, direction, separatorType, separatorWidth, separatorColor } = this.layout;
    if (this.scope === 'section' && this.sections() !== this.opened) {
      showToast({ message: t('toast.documentChanged') });
      return true;
    }
    const single = columnCount < 2;
    const targets = sectionsOf(this.wasm, this.sectionIdx, this.scope);
    const spacing = single ? this.layout.spacing : columns[0].gap;
    const whole = columns.reduce((sum, column) => sum + column.width + column.gap, 0);
    const narrow = targets.find((target) => {
      const { bodyWidth } = this.wasm.getColumnDef(target);
      const least = sameWidth
        ? (bodyWidth - spacing * (columnCount - 1)) / columnCount
        : Math.min(...columns.map(({ width }) => width * bodyWidth / whole));
      return !single && least < LEAST_COLUMN;
    });
    if (narrow !== undefined) {
      this.message.textContent = t('dialog.columnSettings.tooNarrow', { p1: narrow + 1 });
      return false;
    }
    const settings = {
      columnCount, columnType, direction, spacing, separatorColor, separatorWidth,
      separatorType: single ? 0 : separatorType,
      ...(sameWidth || single ? {} : { columns }),
    };
    const apply = () => this.wasm.runInBatch(() => { for (const target of targets) this.wasm.setColumnLayout(target, settings); });
    return applyThroughRouter({
      services: this.services,
      label: 'ColumnSettingsDialog',
      operationType: 'columnSettings',
      operation: (ih) => { apply(); return ih.getCursorPosition(); },
      fallback: () => { apply(); this.eventBus.emit('document-changed'); },
    });
  }
}
