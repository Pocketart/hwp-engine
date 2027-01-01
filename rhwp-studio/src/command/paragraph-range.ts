/** The selected lines and the table of the caret, for the commands that make one from the other. */
import type { CommandServices } from './types';
import type { ControlPlace } from '@/core/types';
import type { ParagraphRange } from '@/core/table-text';
import { hyperlinkTarget } from '@/core/hyperlink';
import { keepPlaces } from '@/core/kept-place';

/** A table in the paragraph of `place`. */
export interface TablePlace { place: ControlPlace; control: number }

const at = (place: ControlPlace, para: number): ControlPlace => (place.cellPath.length
  ? { ...place, cellPath: [...place.cellPath.slice(0, -1), [place.cellPath.at(-1)![0], place.cellPath.at(-1)![1], para]] }
  : { ...place, para });
const paraOf = (place: ControlPlace): number => place.cellPath.at(-1)?.[2] ?? place.para;

/** The selected text in one list of paragraphs: the body text of a section, a cell or a text box. Null for all other selections. */
function selectedParagraphs(services: CommandServices): ParagraphRange | null {
  const ih = services.getInputHandler();
  if (!ih?.canEditHyperlink() || !ih.hasSelection()) return null;
  const selection = ih.getSelection();
  if (!selection) return null;
  try {
    const place = hyperlinkTarget(selection.start);
    const end = hyperlinkTarget(selection.end);
    if (JSON.stringify(at(place, 0)) !== JSON.stringify(at(end, 0))) return null;
    return { place, start: selection.start.charOffset, endPara: paraOf(end), end: selection.end.charOffset };
  } catch {
    return null;
  }
}

/** For a dialog: call the result just before the change. It is null if an edit changed one of the lines. */
export function keptParagraphs(services: CommandServices): (() => ParagraphRange | null) | null {
  const range = selectedParagraphs(services);
  if (!range) return null;
  const first = paraOf(range.place);
  const find = keepPlaces(services.wasm, Array.from({ length: range.endPara - first + 1 }, (_, line) => at(range.place, first + line)));
  return () => {
    const by = find();
    if (by === null) return null;
    const place = { ...range.place, para: range.place.para + by };
    return { ...range, place, endPara: range.place.cellPath.length ? range.endPara : range.endPara + by };
  };
}

/** The table that contains the caret, or the selected one. */
export function tableAtCaret(services: CommandServices): TablePlace | null {
  const ih = services.getInputHandler();
  if (!ih) return null;
  const selected = ih.getSelectedTableRef();
  if (selected) {
    const path = selected.cellPath?.map((step): [number, number, number] => [step.controlIndex, step.cellIndex, step.cellParaIndex]) ?? [];
    const outer = path.slice(0, -1);
    return { place: { section: selected.sec, para: selected.ppi, cellPath: outer }, control: path.at(-1)?.[0] ?? selected.ci };
  }
  try {
    const { cellPath, ...place } = hyperlinkTarget(ih.getCursorPosition());
    const inner = cellPath.at(-1);
    return inner ? { place: { ...place, cellPath: cellPath.slice(0, -1) }, control: inner[0] } : null;
  } catch {
    return null;
  }
}

/** For a dialog, as `keptParagraphs`: the first cell shows if it is the same table. */
export function keptTable(services: CommandServices): (() => TablePlace | null) | null {
  const table = tableAtCaret(services);
  if (!table) return null;
  const { place, control } = table;
  const find = keepPlaces(services.wasm, [place, { ...place, cellPath: [...place.cellPath, [control, 0, 0]] }]);
  return () => {
    const by = find();
    return by === null ? null : { ...table, place: { ...place, para: place.para + by } };
  };
}
