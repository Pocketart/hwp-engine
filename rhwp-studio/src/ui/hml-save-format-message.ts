import { t } from '../i18n/index.ts';
import {
  normalizeHmlSaveState,
  resolveHmlSaveCapability,
  type HmlSaveBlocker,
} from '../core/hml-save-capability.ts';

const MAX_BLOCKER_PATHS = 3;

interface HmlSaveMessageMetadata {
  hmlSavable?: unknown;
  saveBlockers: HmlSaveBlocker[];
}

export function buildHmlSaveFormatMessage(
  metadata: HmlSaveMessageMetadata | null,
  exporterAvailable: boolean,
): string {
  const capability = resolveHmlSaveCapability(metadata, exporterAvailable);
  if (capability.hmlEnabled) {
    return t('dialog.hml.saveAsHml');
  }

  const lines = [capability.diagnostic ?? t('dialog.hml.unknown'), t('dialog.hml.saveAsOther')];
  const blockers = normalizeHmlSaveState(metadata)?.saveBlockers ?? [];
  for (const blocker of blockers.slice(0, MAX_BLOCKER_PATHS)) {
    lines.push(blocker.xmlPath);
  }
  if (blockers.length > MAX_BLOCKER_PATHS) {
    lines.push(t('dialog.hml.more', { p1: blockers.length - MAX_BLOCKER_PATHS }));
  }
  return lines.join('\n');
}
