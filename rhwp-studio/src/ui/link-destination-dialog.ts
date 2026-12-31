import { ModalDialog } from './dialog';
import type { LinkDestination } from '../core/link-navigation';
import { t } from '../i18n/index.ts';

class LinkDestinationDialog extends ModalDialog {
  constructor(private readonly target: LinkDestination) { super(t('dialog.linkDestination.title'), 500); }
  protected createBody(): HTMLElement {
    const body = document.createElement('div');
    const help = document.createElement('p');
    help.textContent = this.target.kind === 'registeredApplication'
      ? t('dialog.linkDestination.appHelp')
      : t('dialog.linkDestination.fileHelp');
    const uri = document.createElement('textarea'); uri.readOnly = true; uri.value = this.target.uri; uri.rows = 3;
    uri.style.width = '100%'; uri.setAttribute('aria-label', t('dialog.linkDestination.address'));
    const copy = document.createElement('button'); copy.textContent = t('dialog.linkDestination.copyAddress'); copy.className = 'dialog-btn';
    copy.onclick = () => { void navigator.clipboard.writeText(this.target.uri).catch(() => { uri.focus(); uri.select(); }); };
    body.append(help, uri, copy); return body;
  }
  protected onConfirm(): boolean {
    if (this.target.kind === 'registeredApplication') window.location.assign(this.target.uri);
    else document.getElementById('file-input')?.click();
    return true;
  }
  override show(): void {
    super.show(); this.dialog.classList.add('dialog-link-destination');
    this.dialog.querySelector('.dialog-btn-primary')!.textContent = this.target.kind === 'registeredApplication' ? t('dialog.linkDestination.openApp') : t('dialog.linkDestination.chooseFile');
  }
}
export function showLinkDestinationDialog(target: LinkDestination): void { new LinkDestinationDialog(target).show(); }
