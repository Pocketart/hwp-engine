/**
 * What a user reads when an action does not work: which action failed, in the language of the interface.
 *
 * The engine reports in Korean and for developers, so its text goes to the console. A `UserError` has a sentence that tells
 * the user the reason or what to do. The program shows it after the name of the action.
 */
import { t } from '../i18n/index.ts';
import { StudioCommandError } from './command-error.ts';

/** An error whose message is for the user, and already in the language of the interface. */
export class UserError extends Error {
  override name = 'UserError';
}

/** The message for the user, also if the editor took the document back to its former state after the error. */
function messageForUser(error: unknown): string {
  const cause = error instanceof StudioCommandError ? error.cause : error;
  return cause instanceof UserError ? cause.message : '';
}

/** `action` is a complete sentence, for example `t('error.open.failed')`. */
export function describeFailure(action: string, error: unknown, reason = ''): string {
  console.error(action, error);
  const detail = messageForUser(error) || reason;
  return detail ? `${action}\n${detail}` : action;
}

/** For a place where the user knows the action, for example a dialog: only the reason, if there is one for the user. */
export function describeReason(action: string, error: unknown): string {
  return messageForUser(error) || describeFailure(action, error);
}

/** The reasons of the engine that help a user. Each one is a code or a fixed part of its text. */
const OPEN_REASONS = [
  [/DRM_PROTECTED/, 'error.open.drm'],
  [/HWPX_DISTRIBUTION_UNSUPPORTED/, 'error.open.distribution'],
  [/EMPTY_FILE/, 'error.open.empty'],
  [/UNSUPPORTED_FILE_FORMAT/, 'error.open.format'],
  [/PDF_IMPORT_DISABLED/, 'error.open.pdfDisabled'],
  [/자원 상한 초과|RESOURCE_LIMIT/, 'error.open.tooLarge'],
  [/유효하지 않은 파일/, 'error.open.damaged'],
  [/^HTTP \d|Failed to fetch|NetworkError|Load failed/, 'error.open.download'],
] as const;

/** The reason why a document does not open, or an empty text if the engine gives no reason for a user. */
export function openFailureReason(error: unknown): string {
  if (error instanceof UserError) return error.message;
  const text = error instanceof Error ? error.message : String(error);
  const version = /HWPML 버전입니다: ([\w.]+)/.exec(text)?.[1];
  if (version) return t('error.open.hwpmlVersion', { p1: version });
  const reason = OPEN_REASONS.find(([pattern]) => pattern.test(text));
  return reason ? t(reason[1]) : '';
}

export function describeOpenFailure(error: unknown): string {
  return describeFailure(t('error.open.failed'), error, openFailureReason(error));
}
