import type { HmlOpenMetadata } from '../core/wasm-bridge';
import { showToast } from './toast';
import { buildHmlImportWarningMessage } from './hml-import-warning-message';

import { t } from '../i18n/index.ts';
export { buildHmlImportWarningMessage } from './hml-import-warning-message';

export function showHmlImportWarning(metadata: HmlOpenMetadata): void {
  // The path in the file is for the user. The text of the engine is in Korean and for developers.
  if (metadata.warnings.length > 0) console.warn('[hml] The import changed or left out parts', metadata.warnings);
  showToast({
    message: buildHmlImportWarningMessage(metadata),
    durationMs: 0,
    confirmLabel: t('dialog.hmlImportWarning.message'),
  });
}
