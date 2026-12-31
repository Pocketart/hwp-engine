import { ModalDialog } from './dialog';
import type { PdfImportLayout } from '../core/pdf-import-layout';
import { preparePdfForEditor, type PdfInputSource, type PreparedPdfDocument, type PdfImportPolicy } from '../core/pdf-open';
import type { PdfImportOptions, PdfPageProgress } from '../../../rhwp-shared/pdf/import-session.js';
import { describeFailure } from '../core/user-error';
import { getLocale, t } from '../i18n/index.ts';

/** The codes of the converter that help a user. */
function importFailureReason(message: string): string {
  if (/TIMEOUT|timed out/i.test(message)) return t('error.pdf.timeout');
  if (/PDF_RESOURCE|PDF_WORKER_MEMORY|OUTPUT_LIMIT/.test(message)) return t('error.pdf.limit');
  if (/PDF_PARSE_FAILED|PDF_INVALID_INPUT/.test(message)) return t('error.pdf.damaged');
  if (/PDF_IMPORT_DISABLED/.test(message)) return t('error.open.pdfDisabled');
  return '';
}

/** Read options before File.arrayBuffer; cancellation never publishes a candidate. */
class PdfImportDialog extends ModalDialog {
  private body!: HTMLDivElement;
  private limitActions: HTMLButtonElement[] = [];
  private profile!: HTMLSelectElement;
  private limits!: HTMLTextAreaElement;
  private timeout!: HTMLInputElement;
  private password!: HTMLInputElement;
  private passwordArea!: HTMLDivElement;
  private details!: HTMLPreElement;
  private summary!: HTMLParagraphElement;
  private status!: HTMLParagraphElement;
  private error!: HTMLParagraphElement;
  private progress!: HTMLProgressElement;
  private policySummary!: HTMLDListElement;
  private controller: AbortController | null = null;
  private settled = false;
  private resolve!: (value: PreparedPdfDocument) => void;
  private reject!: (error: unknown) => void;

  constructor(private readonly source: PdfInputSource, private readonly fileName: string,
    private readonly policy: (options: PdfImportOptions) => PdfImportPolicy,
    private readonly onPrepared?: (result: PreparedPdfDocument, signal: AbortSignal) => Promise<void>,
    private readonly layout: PdfImportLayout = 'fidelity') {
    super(t('dialog.pdfImport.title'), 520);
  }

  protected createBody(): HTMLElement {
    const body = this.body = document.createElement('div');
    body.className = 'dialog-pdf-import-body';
    const file = document.createElement('div'); file.className = 'dialog-pdf-import-file';
    const name = document.createElement('strong'); name.textContent = this.fileName;
    const description = document.createElement('p');
    description.textContent = t('dialog.pdfImport.description');
    file.append(name, description); body.append(file);

    const field = (text: string, control: HTMLElement, id: string, container: HTMLElement) => {
      const row = document.createElement('div'); row.className = 'dialog-pdf-import-field';
      const label = document.createElement('label'); label.textContent = text; label.htmlFor = id;
      control.id = id; row.append(label, control); container.append(row);
    };
    this.profile = document.createElement('select'); this.profile.dataset.pdfProfile = '';
    this.profile.className = 'dialog-select';
    for (const [value, text] of [['standard', t('dialog.pdfImport.profileStandard')], ['constrained', t('dialog.pdfImport.profileConstrained')]]) {
      const option = document.createElement('option'); option.value = value; option.textContent = text; this.profile.append(option);
    }
    field(t('dialog.pdfImport.profile'), this.profile, 'pdf-import-profile', body);
    this.summary = document.createElement('p'); this.summary.id = 'pdf-import-profile-help';
    this.summary.className = 'dialog-pdf-import-help'; body.append(this.summary);
    this.profile.setAttribute('aria-describedby', this.summary.id);

    const advanced = document.createElement('details'); advanced.className = 'dialog-pdf-import-advanced';
    const heading = document.createElement('summary'); heading.textContent = t('dialog.pdfImport.advanced');
    const settings = document.createElement('div'); settings.className = 'dialog-pdf-import-settings';
    advanced.append(heading, settings); body.append(advanced);
    this.passwordArea = document.createElement('div'); this.passwordArea.hidden = true;
    this.password = document.createElement('input'); this.password.type = 'password';
    this.password.autocomplete = 'off'; this.password.maxLength = 1024;
    this.password.className = 'dialog-input'; this.password.oninput = () => this.clearError();
    field(t('dialog.pdfImport.password'), this.password, 'pdf-import-password', this.passwordArea);
    body.append(this.passwordArea);
    this.timeout = document.createElement('input'); this.timeout.type = 'number'; this.timeout.min = '1';
    this.timeout.max = '300'; this.timeout.value = '30'; this.timeout.className = 'dialog-input';
    field(t('dialog.pdfImport.timeout'), this.timeout, 'pdf-import-timeout', settings);
    const timeHelp = document.createElement('p'); timeHelp.id = 'pdf-import-timeout-help';
    timeHelp.className = 'dialog-pdf-import-help';
    timeHelp.textContent = t('dialog.pdfImport.timeoutHelp');
    settings.append(timeHelp); this.timeout.setAttribute('aria-describedby', timeHelp.id);
    const policyTitle = document.createElement('h3'); policyTitle.textContent = t('dialog.pdfImport.limits');
    this.policySummary = document.createElement('dl'); this.policySummary.className = 'dialog-pdf-import-policy';
    settings.append(policyTitle, this.policySummary);

    const expert = document.createElement('details'); expert.className = 'dialog-pdf-import-expert';
    const expertHeading = document.createElement('summary'); expertHeading.textContent = t('dialog.pdfImport.expert');
    const expertBody = document.createElement('div'); expertBody.className = 'dialog-pdf-import-settings';
    expert.append(expertHeading, expertBody); settings.append(expert);
    const limitsHelp = document.createElement('p'); limitsHelp.id = 'pdf-import-limits-help';
    limitsHelp.className = 'dialog-pdf-import-help';
    limitsHelp.textContent = t('dialog.pdfImport.ownLimitsHelp');
    this.limits = document.createElement('textarea'); this.limits.rows = 4; this.limits.maxLength = 8192;
    this.limits.placeholder = '{}'; this.limits.className = 'dialog-pdf-import-json'; this.limits.spellcheck = false;
    this.limits.setAttribute('aria-describedby', limitsHelp.id);
    field(t('dialog.pdfImport.ownLimits'), this.limits, 'pdf-import-limits', expertBody); expertBody.append(limitsHelp);
    const help = document.createElement('p'); help.className = 'dialog-pdf-import-help';
    help.textContent = t('dialog.pdfImport.ownLimitsNames');
    const example = { maxSelectedPages: 8, backend: { inputBytes: 8388608 } };
    const exampleText = document.createElement('p'); exampleText.className = 'dialog-pdf-import-help';
    exampleText.textContent = t('dialog.pdfImport.ownLimitsExample');
    const exampleCode = document.createElement('code'); exampleCode.className = 'dialog-pdf-import-example';
    exampleCode.textContent = JSON.stringify(example);
    const actions = document.createElement('div'); actions.className = 'dialog-pdf-import-actions';
    for (const [label, value] of [[t('dialog.pdfImport.insertExample'), JSON.stringify(example, null, 2)], [t('dialog.pdfImport.useDefaults'), '']]) {
      const action = document.createElement('button'); action.type = 'button'; action.className = 'dialog-btn';
      action.textContent = label;
      action.onclick = () => { this.limits.value = value; this.refreshPolicy(); this.limits.focus(); };
      this.limitActions.push(action); actions.append(action);
    }
    expertBody.append(help, exampleText, exampleCode, actions);
    const detailsLabel = document.createElement('h3'); detailsLabel.textContent = t('dialog.pdfImport.allLimits');
    this.details = document.createElement('pre'); this.details.className = 'dialog-pdf-import-json';
    this.details.tabIndex = 0; this.details.setAttribute('aria-label', t('dialog.pdfImport.allLimits'));
    expertBody.append(detailsLabel, this.details);

    this.status = document.createElement('p'); this.status.setAttribute('role', 'status'); this.status.hidden = true;
    this.progress = document.createElement('progress'); this.progress.hidden = true;
    this.progress.max = 100; this.progress.value = 0;
    this.progress.setAttribute('aria-label', t('dialog.pdfImport.progress'));
    this.error = document.createElement('p'); this.error.id = 'pdf-import-error';
    this.error.setAttribute('role', 'alert'); this.error.hidden = true;
    this.error.className = 'dialog-pdf-import-error';
    body.append(this.progress, this.status, this.error);
    this.profile.onchange = this.limits.oninput = () => this.refreshPolicy();
    this.timeout.oninput = () => this.clearError();
    this.refreshPolicy();
    return body;
  }

  private clearError(): void {
    this.error.hidden = true; this.error.textContent = '';
    for (const control of [this.limits, this.timeout, this.password]) {
      control.removeAttribute('aria-invalid'); control.removeAttribute('aria-errormessage');
    }
  }

  private showError(message: string, control?: HTMLElement, focus = false): void {
    (control?.parentElement ?? this.body).append(this.error);
    this.error.textContent = message; this.error.hidden = false;
    if (control) {
      control.setAttribute('aria-invalid', 'true'); control.setAttribute('aria-errormessage', this.error.id);
      if (focus) {
        for (let parent = control.parentElement; parent; parent = parent.parentElement) {
          if (parent instanceof HTMLDetailsElement) parent.open = true;
        }
        control.focus();
      }
    }
    if (this.dialog.isConnected) this.error.scrollIntoView({ block: 'nearest' });
  }

  private showStatus(text: string): void {
    this.status.textContent = text; this.status.hidden = !text;
    if (text && this.dialog.isConnected) this.status.scrollIntoView({ block: 'nearest' });
  }

  protected override onTabKey(event: KeyboardEvent): boolean {
    const controls = [...this.dialog.querySelectorAll<HTMLElement>(
      'button:not(:disabled), input:not(:disabled), select:not(:disabled), textarea:not(:disabled), summary, [tabindex="0"]',
    )].filter(control => control.checkVisibility({ checkVisibilityCSS: true }));
    if (!controls.length) return false;
    const index = controls.indexOf(document.activeElement as HTMLElement);
    const next = index < 0 ? (event.shiftKey ? controls.length - 1 : 0)
      : (index + (event.shiftKey ? -1 : 1) + controls.length) % controls.length;
    controls[next].focus();
    return true;
  }

  private options(): PdfImportOptions {
    if (this.limits.value.length > 8192) throw new Error('PDF_RESOURCE_POLICY: the JSON of the limits is too long');
    return { ...(this.password.value ? { password: this.password.value } : {}), ...(this.layout === 'editable' ? { layout: this.layout } : {}), resourceProfile: this.profile.value as 'standard' | 'constrained',
      ...(this.limits.value.trim() ? { resourceLimits: JSON.parse(this.limits.value) } : {}) };
  }
  private refreshPolicy(): void {
    this.clearError();
    try {
      const policy = this.policy(this.options());
      const bytes = policy.backend.inputBytes;
      const unit = bytes >= 1048576 ? 'MiB' : bytes >= 1024 ? 'KiB' : 'B';
      const size = `${Number((bytes / (unit === 'MiB' ? 1048576 : unit === 'KiB' ? 1024 : 1)).toFixed(2)).toLocaleString(getLocale())} ${unit}`;
      const pages = Number(policy.maxSelectedPages).toLocaleString(getLocale());
      this.summary.textContent = t(this.profile.value === 'constrained'
        ? 'dialog.pdfImport.summaryConstrained' : 'dialog.pdfImport.summaryStandard', { p1: size, p2: pages });
      this.policySummary.replaceChildren();
      for (const [name, value] of [[t('dialog.pdfImport.fileSize'), size], [t('dialog.pdfImport.pages'), pages]]) {
        const term = document.createElement('dt'); term.textContent = name;
        const detail = document.createElement('dd'); detail.textContent = value;
        this.policySummary.append(term, detail);
      }
      this.details.textContent = JSON.stringify(policy, null, 2);
    } catch {
      this.details.textContent = ''; this.policySummary.replaceChildren();
      this.summary.textContent = t('dialog.pdfImport.summaryInvalid');
      this.showError(t('dialog.pdfImport.ownLimitsInvalid'), this.limits);
    }
  }
  protected override shouldConfirmOnEnter(target: HTMLElement): boolean {
    return target === this.password;
  }

  protected onConfirm(): boolean {
    if (this.controller) return false;
    this.clearError();
    let options: PdfImportOptions, policy: PdfImportPolicy;
    if (new TextEncoder().encode(this.password.value).length > 1024) {
      this.passwordArea.hidden = false;
      this.showError(t('dialog.pdfImport.passwordTooLong'), this.password, true);
      return false;
    }
    const seconds = Number(this.timeout.value);
    if (!Number.isFinite(seconds) || seconds < 1 || seconds > 300) {
      this.showError(t('dialog.pdfImport.timeoutInvalid'), this.timeout, true); return false;
    }
    try { options = this.options(); policy = this.policy(options); }
    catch {
      this.showError(t('dialog.pdfImport.ownLimitsInvalid'), this.limits, true);
      return false;
    }
    this.controller = new AbortController();
    this.password.disabled = this.profile.disabled = this.limits.disabled = this.timeout.disabled = true;
    for (const action of this.limitActions) action.disabled = true;
    const button = this.dialog.querySelector<HTMLButtonElement>('.dialog-btn-primary')!;
    button.disabled = true;
    const phaseText = (phase: string) => t(`dialog.pdfImport.phase.${phase}`);
    this.progress.hidden = false; this.progress.value = 0;
    this.progress.removeAttribute('aria-valuetext');
    let pageProgress: PdfPageProgress | undefined;
    this.showStatus(`${t('dialog.pdfImport.phase.reading')} · 0%`);
    void preparePdfForEditor(this.source, options, policy, { signal: this.controller.signal,
      timeoutMs: seconds * 1000, onProgress: (phase, update) => {
        if (this.settled || this.controller?.signal.aborted) return;
        if (update) pageProgress = update;
        if (pageProgress) {
          const p = pageProgress;
          const percent = Math.floor(p.completedPages * 100 / p.totalPages);
          this.progress.value = percent;
          const message = phase === 'importing'
            ? `${t('dialog.pdfImport.pageProgress', { p1: p.sourcePage, p2: p.sourcePageCount, p3: p.completedPages, p4: p.totalPages })} · ${percent}%`
            : `${t('dialog.pdfImport.pagesDone', { p1: p.totalPages })} · 100% · ${phaseText(phase)}`;
          this.progress.setAttribute('aria-valuetext', message);
          this.showStatus(message);
        } else {
          this.showStatus(`${phaseText(phase)} · ${t('dialog.pdfImport.phase.counting')} · 0%`);
        }
      },
    }).then(async result => {
      if (this.settled) return;
      this.progress.value = 100;
      const message = `${t('dialog.pdfImport.pagesDone', { p1: result.pageCount })} · 100% · ${phaseText('opening')}`;
      this.progress.setAttribute('aria-valuetext', message); this.showStatus(message);
      await this.onPrepared?.(result, this.controller!.signal);
      return result;
    }).then(result => {
      if (this.settled || !result) return;
      this.password.value = ''; this.settled = true; this.resolve(result); super.hide();
    }, error => {
      if (this.settled) return;
      this.progress.hidden = true; this.showStatus('');
      this.controller = null; this.password.disabled = this.profile.disabled = this.limits.disabled = this.timeout.disabled = false;
      const message = String(error);
      if (/PDF_PASSWORD_(REQUIRED|INVALID)/.test(message)) {
        this.passwordArea.hidden = false; this.password.value = '';
        this.showError(message.includes('PDF_PASSWORD_INVALID')
          ? t('dialog.pdfImport.passwordInvalid')
          : t('dialog.pdfImport.passwordRequired'), this.password, true);
      } else {
        this.password.value = '';
        this.showError(describeFailure(t('dialog.pdfImport.failed'), error, importFailureReason(message)));
      }
      for (const action of this.limitActions) action.disabled = false;
      button.disabled = false; button.textContent = t('dialog.pdfImport.retry');
    });
    return false;
  }
  override hide(): void {
    this.controller?.abort();
    if (this.password) this.password.value = '';
    if (!this.settled) {
      this.settled = true;
      this.reject(Object.assign(new Error('PDF_IMPORT_CANCELLED'), { code: 'PDF_IMPORT_CANCELLED' }));
    }
    super.hide();
  }
  showAsync(): Promise<PreparedPdfDocument> {
    return new Promise((resolve, reject) => {
      this.resolve = resolve; this.reject = reject; super.show();
      this.dialog.classList.add('dialog-pdf-import');
      this.dialog.querySelector('.dialog-btn-primary')!.textContent = t('dialog.pdfImport.import');
    });
  }
}

let active: PdfImportDialog | null = null;
export function cancelPdfImport(): void { active?.hide(); active = null; }
export async function showPdfImportDialog(source: PdfInputSource, fileName: string,
  policy: (options: PdfImportOptions) => PdfImportPolicy,
  onPrepared?: (result: PreparedPdfDocument, signal: AbortSignal) => Promise<void>,
  layout: PdfImportLayout = 'fidelity'): Promise<PreparedPdfDocument> {
  cancelPdfImport();
  const dialog = new PdfImportDialog(source, fileName, policy, onPrepared, layout); active = dialog;
  try { return await dialog.showAsync(); }
  finally { if (active === dialog) active = null; }
}
