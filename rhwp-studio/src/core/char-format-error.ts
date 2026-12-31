import { t } from '../i18n/index.ts';

/** An error of the character formatting, with a text for the user. Other errors of the editor go on. */
export class CharFormatError extends Error {}

export class CharFormatRecoveryError extends AggregateError {
  constructor(errors: unknown[]) {
    super(errors, t('error.charFormat.partlyRestored'));
  }
}

export function isCharFormatError(error: unknown): error is CharFormatError | CharFormatRecoveryError {
  return error instanceof CharFormatError || error instanceof CharFormatRecoveryError;
}
