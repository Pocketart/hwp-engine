import { t } from '../i18n/index.ts';
import type { HmlOpenMetadata } from '../core/wasm-bridge.ts';

const MAX_WARNING_PATHS = 3;

export function buildHmlImportWarningMessage(metadata: HmlOpenMetadata): string {
  const version = metadata.hwpmlVersion ? ` ${metadata.hwpmlVersion}` : '';
  const lines = [t(metadata.hmlSavable === true ? 'dialog.hml.openedSavable' : 'dialog.hml.openedNotSavable', { p1: version })];
  if (metadata.warnings.length === 0) return lines.join('\n');

  lines.push(t('dialog.hml.warnings', { p1: metadata.warnings.length }));
  for (const warning of metadata.warnings.slice(0, MAX_WARNING_PATHS)) {
    lines.push(warning.xmlPath);
  }
  if (metadata.warnings.length > MAX_WARNING_PATHS) {
    lines.push(t('dialog.hml.more', { p1: metadata.warnings.length - MAX_WARNING_PATHS }));
  }
  return lines.join('\n');
}
