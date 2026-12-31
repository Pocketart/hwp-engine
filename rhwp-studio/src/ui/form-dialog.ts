import { ModalDialog } from './dialog';
import { make } from './panel-controls';

/** A small dialog with the fields of ui/panel-controls.ts. `confirm` runs with OK. If it returns false, the dialog stays. */
class FormDialog extends ModalDialog {
  constructor(title: string, private readonly parts: HTMLElement[], private readonly confirm: () => boolean | void, width: number) {
    super(title, width);
  }

  protected createBody(): HTMLElement {
    const body = make('div', 'form-dialog');
    body.append(...this.parts);
    return body;
  }

  show(): void {
    super.show();
    this.dialog.querySelector<HTMLElement>('.form-dialog :is(input:checked, select, input:not([type=radio]), textarea)')?.focus();
  }

  protected onConfirm(): boolean | void {
    return this.confirm();
  }
}

export function openFormDialog(options: { title: string; parts: HTMLElement[]; confirm: () => boolean | void; width?: number; onClose?: () => void }): void {
  const dialog = new FormDialog(options.title, options.parts, options.confirm, options.width ?? 360);
  dialog.afterClose = options.onClose;
  dialog.show();
}
