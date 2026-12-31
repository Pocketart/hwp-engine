import { StudioCommandError } from '../core/command-error.ts';
import { describeReason } from '../core/user-error.ts';
import { showToast } from './toast.ts';

/**
 * Tells the user which action did not work. `action` is a complete sentence.
 *
 * The editor reports a `StudioCommandError` itself, because it also knows if the document is as it was before.
 */
export function showFailure(action: string, error: unknown): void {
  if (error instanceof StudioCommandError) console.error(action, error.cause);
  else showToast({ message: describeReason(action, error), durationMs: 6000 });
}
