// Each format of letters: bold, italic, underline, highlight, size, font and others.
//
// A format goes on three letters, at five places near the middle of the document. After each format all pages are correct.
// "In one batch" puts 1,000 formats of all types evenly in the document, and makes the pages one time at the end.
import { DOCUMENTS, evenly, median, places, start, time } from '../engine.mjs'

export const where = 'node'
export const documents = [DOCUMENTS.exam, DOCUMENTS.analysis, DOCUMENTS.waste]
/** The formats of `measure/random_edits.rs`, with their names in the tables. */
export const FORMATS = {
  Bold: { bold: true },
  Italic: { italic: true },
  Underline: { underline: true, underlineType: 'Bottom' },
  Strikethrough: { strikethrough: true },
  Highlight: { shadeColor: '#ffff00' },
  'Color of the text': { textColor: '#c00000' },
  'Larger letters': { fontSize: 2000 },
  'Smaller letters': { fontSize: 700 },
  'A font of the document': { fontId: 0 },
  'A new font': { fontName: '함초롬돋움' },
  Superscript: { superscript: true },
  'Narrow letters': { ratios: [80, 80, 80, 80, 80, 80, 80] },
  'More space between letters': { spacings: [20, 20, 20, 20, 20, 20, 20] },
  'Plain letters again': { bold: false, italic: false, underline: false, strikethrough: false },
}
export const FIRST = 'Bold, the first edit after the file is opened'
export const BATCH = '1,000 formats of all types in one batch'
const PLACES = 5
export const values = (round) => ['text', 'cell'].flatMap((part) => [FIRST, ...Object.keys(FORMATS), BATCH].map((name) =>
  [`${name}, ${part === 'cell' ? 'in a table cell' : 'in plain text'}`, round[part]?.[name]]))

export async function round(program) {
  const { open } = await start(program)
  const first = open()
  const result = { pages: first.pageCount() }
  const found = places(first, 5)
  const formats = Object.values(FORMATS)
  const apply = (d, { sec, para, path: cell, offset }, format) => (cell
    ? d.applyCharFormatInCell(sec, para, cell.controlIndex, cell.cellIndex, cell.cellParaIndex, offset, offset + 3, JSON.stringify(format))
    : d.applyCharFormat(sec, para, offset, offset + 3, JSON.stringify(format)))
  const one = (d, place, format) => time(() => { apply(d, place, format); d.pageCount() })
  // The first document also warms the compiler, so it does not count.
  for (const format of formats) for (const place of found.text.slice(0, PLACES)) one(first, place, format)
  first.free()

  for (const [part, all] of Object.entries(found)) {
    if (all.length < 2 * PLACES) continue
    const times = result[part] = {}
    const middle = all.length >> 1
    const d = open()
    // Also near the middle. At the end of the document, less text follows, and that makes the edit faster.
    times[FIRST] = one(d, all[middle - PLACES], FORMATS.Bold)
    const near = all.slice(middle - (PLACES >> 1)).slice(0, PLACES)
    for (const [name, format] of Object.entries(FORMATS)) times[name] = median(near.map((place) => one(d, place, format)))
    d.free()
    const b = open()
    times[BATCH] = time(() => {
      b.beginBatch()
      for (const [i, place] of evenly(all, 1000).entries()) apply(b, place, formats[i % formats.length])
      b.endBatch()
      b.pageCount()
    })
    b.free()
  }
  return result
}
