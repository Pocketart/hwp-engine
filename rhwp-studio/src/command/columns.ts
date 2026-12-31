/** The columns of a section that a person chooses with one click. */

/** The command of the choice that the section has now, or null if a person made other columns in the dialog. */
export function columnCommand(def: { columnCount: number; sameWidth: boolean }): string | null {
  const count = Math.max(1, def.columnCount);
  return (count === 1 || def.sameWidth) && count <= 3 ? `page:col-${count}` : null;
}
