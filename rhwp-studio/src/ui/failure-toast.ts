import { StudioCommandError } from '../core/command-error.ts';
import { describeReason } from '../core/user-error.ts';
import { showToast } from './toast.ts';
import { t } from '../i18n/core.ts';

/**
 * Tells the user which action did not work. `action` is a complete sentence.
 *
 * The editor reports a `StudioCommandError` itself, because it also knows if the document is as it was before.
 */
export function showFailure(action: string, error: unknown): void {
  if (error instanceof StudioCommandError) console.error(action, error.cause);
  else showToast({ message: describeReason(action, error), durationMs: 6000 });
}

/** The same for a command. The three points at the end of its name mean that it opens a dialog, so they go away here. */
export function showCommandFailure(label: string, error: unknown): void {
  showFailure(t('error.action.failed', { p1: label.replace(/\s*(\.\.\.|…)$/, '') }), error);
}
