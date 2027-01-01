import { ModalDialog } from './dialog';
import type { WasmBridge } from '@/core/wasm-bridge';
import type { EventBus } from '@/core/event-bus';
import type { CommandServices } from '@/command/types';
import type { CellPathEntry } from '@/core/types';
import { keepPlaces } from '@/core/kept-place';
import { NEW_NUMBER_KINDS, type NewNumberKind } from '@/core/new-number-kinds';
import { applyThroughRouter } from './dialog-apply';
import { showToast } from './toast';
import { make, numberField, selectField } from './panel-controls';
import { t } from '../i18n/index.ts';

/** 새 번호로 시작: the numbers of one kind start again at the caret. */
export class NewNumberDialog extends ModalDialog {
  private kind: NewNumberKind = 'page';
  private number = 1;
  private flush = (): void => {};
  private readonly findPlace: () => number | null;

  /** For a table cell, `para` is the paragraph with the table, and `cellPath` is the way to the paragraph in the cell. */
  constructor(private readonly wasm: WasmBridge, private readonly eventBus: EventBus,
    private readonly place: { sec: number; para: number; offset: number; cellPath?: CellPathEntry[] }, private readonly services?: CommandServices) {
    super(t('dialog.newNumber.title'), 320);
    const path = (place.cellPath ?? []).map(({ controlIndex, cellIndex, cellParaIndex }): [number, number, number] => [controlIndex, cellIndex, cellParaIndex]);
    this.findPlace = keepPlaces(wasm, [{ section: place.sec, para: place.para, cellPath: path }]);
  }

  protected createBody(): HTMLElement {
    const kind = selectField<NewNumberKind>({
      label: t('dialog.newNumber.kind'),
      choices: NEW_NUMBER_KINDS.map((name) => [name, t(`dialog.newNumber.kind.${name}`)] as const),
      onChange: (value) => { this.kind = value; },
    });
    const start = numberField({ label: t('dialog.newNumber.start'), min: 1, max: 65535, step: 1, digits: 0, onChange: (value) => { this.number = Math.round(value); } });
    kind.set(this.kind);
    start.set(this.number);
    this.flush = start.flush;
    const body = make('div', 'form-dialog');
    // `Numéro de note de bas de page` needs the full width.
    body.append(kind.element, start.element);
    return body;
  }

  show(): void {
    super.show();
    this.dialog.querySelector('.dialog-btn-primary')!.textContent = t('dialog.newNumber.insert');
    this.dialog.querySelector<HTMLElement>('.form-dialog select')?.focus();
  }

  protected onConfirm(): boolean {
    this.flush();
    const { sec, para, offset, cellPath } = this.place;
    const by = this.findPlace();
    if (by === null) { showToast({ message: t('toast.documentChanged') }); return true; }
    const apply = () => this.wasm.insertNewNumberOfKind(sec, para + by, cellPath ?? [], offset, this.number, this.kind);
    return applyThroughRouter({
      services: this.services,
      label: 'NewNumberDialog',
      operationType: 'insertNewNumber',
      operation: (ih) => { apply(); return ih.getCursorPosition(); },
      fallback: () => { apply(); this.eventBus.emit('document-changed'); },
    });
  }
}
