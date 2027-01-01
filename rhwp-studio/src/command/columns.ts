/** The columns of a section that a person chooses with one click. */
import { presetOf, type ColumnLayout, type ColumnPreset } from '../core/column-layout.ts';

export const COLUMN_COMMANDS: Record<ColumnPreset, string> = {
  one: 'page:col-1', two: 'page:col-2', three: 'page:col-3', left: 'page:col-left', right: 'page:col-right',
};

/** The command of the choice that the section has now, or null if a person made other columns in the dialog. */
export function columnCommand(layout: Pick<ColumnLayout, 'columnCount' | 'sameWidth' | 'columns'>): string | null {
  const preset = presetOf(layout);
  return preset && COLUMN_COMMANDS[preset];
}
