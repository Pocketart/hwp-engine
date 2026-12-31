import { getLocale, t } from '../i18n/index.ts';
import type { AutosaveDraft } from './autosave-store.ts';

function baseNameWithoutKnownExtension(fileName: string): string {
  const trimmed = fileName.trim() || t('file.name.document');
  const dot = trimmed.lastIndexOf('.');
  if (dot <= 0) return trimmed;

  const ext = trimmed.slice(dot).toLowerCase();
  if (ext === '.hwp' || ext === '.hwpx' || ext === '.hml') {
    return trimmed.slice(0, dot);
  }
  return trimmed;
}

export function recoveryFileName(fileName: string): string {
  // Each recovery copy is an HWP file, also the copy of an HWPX or HML document.
  return `${t('file.name.recovered', { p1: baseNameWithoutKnownExtension(fileName) })}.hwp`;
}

export function formatDraftSavedAt(timestamp: number): string {
  if (!Number.isFinite(timestamp) || timestamp <= 0) return t('dialog.recovery.unknownTime');
  return new Date(timestamp).toLocaleString(getLocale());
}

export function formatDraftSize(byteLength: number): string {
  if (!Number.isFinite(byteLength) || byteLength < 0) return t('dialog.recovery.unknownSize');
  if (byteLength < 1024) return `${byteLength} B`;
  const kb = byteLength / 1024;
  if (kb < 1024) return `${kb.toFixed(1)} KB`;
  return `${(kb / 1024).toFixed(1)} MB`;
}

export function describeDraft(draft: AutosaveDraft): string {
  const format = draft.sourceFormat.toUpperCase();
  const suffix = ['hwpx', 'hml'].includes(draft.sourceFormat.toLowerCase()) ? ` → ${t('dialog.recovery.asHwp')}` : '';
  return [
    ...(draft.protection ? [t('dialog.recovery.encrypted')] : []),
    formatDraftSavedAt(draft.savedAt), formatDraftSize(draft.byteLength), `${format}${suffix}`,
  ].join(' · ');
}
