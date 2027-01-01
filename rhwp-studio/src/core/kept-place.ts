/**
 * A place in the text that a dialog keeps from its opening until its button.
 *
 * Undo, an agent or another person can edit the document in this time. Then the numbers of the place can show other text.
 */
import type { ControlPlace, DocumentPosition } from './types.ts';

export interface PlaceReader {
  getParagraphCount(section: number): number;
  getHyperlinkContext(place: ControlPlace): { text: string };
}

const moved = (place: ControlPlace, by: number): ControlPlace => ({ ...place, para: place.para + by });

/**
 * Keeps the text of the paragraphs at these places. The result says how many paragraphs they moved down. It is null if the
 * text is away, or if two paragraphs can be the right one. All places are in one section.
 */
export function keepPlaces(reader: PlaceReader, places: ControlPlace[]): () => number | null {
  const read = (by: number): string | null => {
    try { return JSON.stringify(places.map((place) => reader.getHyperlinkContext(moved(place, by)).text)); } catch { return null; }
  };
  const [{ section }] = places;
  const text = read(0);
  // No text is there that could change, for example in a header.
  if (text === null) return () => 0;
  const count = reader.getParagraphCount(section);
  return () => {
    let added: number;
    try { added = reader.getParagraphCount(section) - count; } catch { return null; }
    const found = [...new Set([0, added])].filter((by) => read(by) === text);
    return found.length === 1 ? found[0] : null;
  };
}

/** The same place after paragraphs came before it or went away there. */
export function movedPosition(pos: DocumentPosition, by: number): DocumentPosition {
  return pos.parentParaIndex === undefined ? { ...pos, paragraphIndex: pos.paragraphIndex + by } : { ...pos, parentParaIndex: pos.parentParaIndex + by };
}
