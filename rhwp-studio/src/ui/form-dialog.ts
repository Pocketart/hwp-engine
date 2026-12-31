import { ModalDialog } from './dialog';
import { make } from './panel-controls';

interface FormDialogOptions {
  title: string;
  parts: HTMLElement[];
  /** It runs with OK. If it returns false, the dialog stays. */
  confirm: () => boolean | void;
  /** The text of the button, if it is not OK. */
  confirmText?: string;
  width?: number;
  /** The dialog only shows something, thus it needs no second button. */
  only?: boolean;
  onClose?: () => void;
}

/** A small dialog with the fields of ui/panel-controls.ts. */
class FormDialog extends ModalDialog {
  constructor(private readonly options: FormDialogOptions) {
    super(options.title, options.width ?? 360);
    this.afterClose = options.onClose;
  }

  protected createBody(): HTMLElement {
    const body = make('div', 'form-dialog');
    body.append(...this.options.parts);
    return body;
  }

  show(): void {
    super.show();
    if (this.options.confirmText) this.dialog.querySelector('.dialog-btn-primary')!.textContent = this.options.confirmText;
    if (this.options.only) this.dialog.querySelector('.dialog-footer .dialog-btn:not(.dialog-btn-primary)')?.remove();
    this.dialog.querySelector<HTMLElement>('.form-dialog :is(input:checked, select, input:not([type=radio]), textarea)')?.focus();
  }

  protected onConfirm(): boolean | void {
    return this.options.confirm();
  }
}

export function openFormDialog(options: FormDialogOptions): void {
  new FormDialog(options).show();
}
