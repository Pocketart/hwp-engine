// The edits of tools/hancom_mac/times.py, to compare them with HWP for Mac.
//
// The place is near the middle of the document, on the same page as in HWP. After each edit all pages are correct, and the page with the edit is painted.
// The times are from the start of the edit to the painted page. The times of HWP are processor time of the full program, which
// also draws its window. HWP can draw some edits together. So the comparison shows the size of the difference only.
import { DOCUMENTS, linesOf, median, painter, reason, rowsOf, start, time } from '../engine.mjs'

export const where = 'browser'
// `page` is the page of the edits in HWP, if it is not the middle one.
export const documents = [
  DOCUMENTS.exam,
  { name: 'water', title: 'K-water request', file: 'samples/k-water-rfp-2024.hwp', page: 16 },
  { name: 'taxi', title: 'Taxi report', file: 'samples/issue10486/cheongju-taxi-report-173p.hwp' },
  { ...DOCUMENTS.waste, page: 146 },
  { name: 'giant', title: 'One giant table', file: 'samples/issue1949_giant_cell_nested_tables_perf.hwp' },
]
const IN_A_TABLE = {
  'letter in a cell': 'A letter in a table', 'bold in a cell': 'Bold in a table, 3 letters', 'underline in a cell': 'Underline in a table, 3 letters',
  'larger letters in a cell': 'Larger letters in a table, 3 letters', 'new row': 'A new row', 'delete the row': 'Delete the row',
  'new table': 'A new table, 8 × 4', 'undo the new table': 'Undo the new table',
}
/** The keys are those of the results of tools/hancom_mac/times.py. */
export const NAMES = {
  open: 'Open the document', letter: 'A letter', return: 'A new paragraph', 'undo a return': 'Undo the new paragraph', bold: 'Bold, 3 letters',
  'paste about two pages': 'Paste about two pages', 'undo the paste': 'Undo the paste', ...IN_A_TABLE,
  save: 'Save as HWP', hwpx: 'Save as HWPX', draw: 'Draw all pages as SVG',
}
export const values = (round) => [...Object.entries(NAMES).map(([key, name]) => [name, round[key], key]),
  ['A letter on many pages, median', round.letters && median(round.letters.map(([, ms]) => ms))]]
export const problems = (round) => Object.entries(round.failed ?? {}).map(([key, why]) => `${NAMES[key]}: ${why}`)

export async function round({ page: wanted, ...program }) {
  const context = document.createElement('canvas').getContext('2d')
  const width = (font, text) => { context.font = font; return context.measureText(text).width }
  const { m, open, memory } = await start({ ...program, width })
  const { paint } = painter()
  open().free() // the first document also warms the compiler
  const result = {}
  let d
  result.open = time(() => { d = new m.HwpDocument(program.bytes); d.pageCount(); paint(d, 0) })
  try { d.convertToEditable?.() } catch {}

  const pages = d.pageCount()
  const target = wanted ? wanted - 1 : pages >> 1
  const order = [...Array(pages).keys()].sort((a, b) => Math.abs(a - target) - Math.abs(b - target))
  /** The first line of the nearest page that has one. */
  const nearest = (within, wanted) => {
    for (const page of within) {
      const line = linesOf(d, page).find(wanted)
      if (line) return line
    }
  }
  // A document without plain text near this page gives a line of a table.
  const line = nearest(order.slice(0, 21), (run) => !run.cellPath) ?? nearest(order, () => true)
  const cell = line.cellPath
  const x = { sec: line.secIdx, para: line.parentParaIdx ?? line.paraIdx, offset: line.charStart + 2 }
  const at = (more = 0) => JSON.stringify(cell.map((one, i) => (i === cell.length - 1 ? { ...one, cellParaIndex: one.cellParaIndex + more } : one)))
  const caret = (more = 0, offset = x.offset) => JSON.parse(cell ? d.getCursorRectByPath(x.sec, x.para, at(more), offset) : d.getCursorRect(x.sec, x.para + more, offset)).pageIndex
  const place = { page: caret() + 1, of: pages, cell: Boolean(cell) }

  /** The time of an edit with all pages and the paint of the page that `page` finds. */
  const edit = (act, page = caret) => time(() => {
    act()
    d.flushDeferredPagination()
    d.pageCount()
    paint(d, page())
  })
  /** The middle time of an action. A second action, such as its undo, takes turns with it. */
  const many = (count, acts) => {
    const names = Object.keys(acts)
    try {
      const times = Array.from({ length: count }, (_, i) => names.map((name) => acts[name](i)))
      for (const [n, name] of names.entries()) result[name] = median(times.map((one) => one[n]))
    } catch (error) {
      for (const name of names) (result.failed ??= {})[name] = reason(error)
    }
  }
  const letter = () => {
    if (!cell) d.replaceBodyTextLocal(x.sec, x.para, x.offset, 0, 'a')
    else if (cell.length === 1) d.insertTextInCellDeferredPagination(x.sec, x.para, cell[0].controlIndex, cell[0].cellIndex, cell[0].cellParaIndex, x.offset, 'a')
    else if (d.replaceTextInCellByPathDeferredPagination) d.replaceTextInCellByPathDeferredPagination(x.sec, x.para, at(), x.offset, 0, 'a')
    else d.insertTextInCellByPath(x.sec, x.para, at(), x.offset, 'a')
  }
  edit(letter)
  many(20, { letter: () => edit(letter, () => caret(0, x.offset + 1)) })
  many(9, {
    return: () => edit(() => (cell ? d.splitParagraphInCellByPath(x.sec, x.para, at(), x.offset) : d.splitParagraph(x.sec, x.para, x.offset)), () => caret(1, 0)),
    'undo a return': () => edit(() => (cell ? d.mergeParagraphInCellByPath(x.sec, x.para, at(1)) : d.mergeParagraph(x.sec, x.para + 1))),
  })
  many(10, { bold: (i) => edit(() => {
    const how = JSON.stringify({ bold: i % 2 === 0 })
    if (cell) d.applyCharFormatInCellByPath(x.sec, x.para, at(), x.offset - 2, x.offset + 1, how)
    else d.applyCharFormat(x.sec, x.para, x.offset - 2, x.offset + 1, how)
  }) })

  // About two pages of text from this place on. A paragraph that has only a table can have no place for the caret.
  const from = caret()
  const near = (more) => { try { return caret(more, 0) < from + 2 } catch { return true } }
  const count = cell ? d.getCellParagraphCountByPath(x.sec, x.para, at()) - cell.at(-1).cellParaIndex : d.getParagraphCount(x.sec) - x.para
  let more = 0
  while (more + 1 < count && near(more + 1)) more++
  result.pages = [d.pageCount()]
  let before
  const save = () => { before = d.saveSnapshot() }
  const undo = () => {
    result.pages[1] ??= d.pageCount()
    const back = edit(() => d.restoreSnapshot(before))
    d.discardSnapshot?.(before)
    return back
  }
  if (cell) d.copySelectionInCellByPath(x.sec, x.para, at(), cell.at(-1).cellParaIndex, x.offset, cell.at(-1).cellParaIndex + more, 0)
  else d.copySelection(x.sec, x.para, x.offset, x.para + more, 0)
  const paste = () => (cell ? d.pasteInternalInCellByPath(x.sec, x.para, at(), x.offset) : d.pasteInternal(x.sec, x.para, x.offset))
  many(4, { 'paste about two pages': () => time(save) + edit(paste), 'undo the paste': undo })
  many(3, { save: () => time(() => d.exportHwp()), hwpx: () => time(() => d.exportHwpx()) })
  many(1, { draw: () => time(() => { for (let page = 0; page < d.pageCount(); page++) d.renderPageSvg(page) }) })

  // The next table. In the document with one giant table, all steps above are in its cell already.
  if (cell) for (const name of Object.keys(IN_A_TABLE)) result[name] = null
  else {
    const run = nearest(order, (one) => one.cellPath?.length === 1 && rowsOf(d, one.secIdx, one.parentParaIdx, one.cellPath[0].controlIndex) > 1)
    const [{ controlIndex, cellIndex, cellParaIndex }] = run.cellPath
    const y = [run.secIdx, run.parentParaIdx, controlIndex]
    const offset = run.charStart + 2
    const there = () => JSON.parse(d.getCursorRectByPath(y[0], y[1], JSON.stringify(run.cellPath), offset)).pageIndex
    result.table = { page: there() + 1, text: run.text, ...JSON.parse(d.getTableDimensions(...y)) }
    const format = (how) => edit(() => d.applyCharFormatInCell(...y, cellIndex, cellParaIndex, offset - 2, offset + 1, JSON.stringify(how)), there)
    many(20, { 'letter in a cell': () => edit(() => d.insertTextInCellDeferredPagination(...y, cellIndex, cellParaIndex, offset, 'a'), there) })
    many(10, { 'bold in a cell': (i) => format({ bold: i % 2 === 0 }) })
    many(10, { 'underline in a cell': (i) => format({ underline: i % 2 === 0, underlineType: 'Bottom' }) })
    many(10, { 'larger letters in a cell': (i) => format({ fontSize: 1100 + 100 * i }) })
    const { row } = JSON.parse(d.getCellInfo(...y, cellIndex))
    many(5, { 'new row': () => edit(() => d.insertTableRow(...y, row, true), there) })
    many(5, { 'delete the row': () => edit(() => d.deleteTableRow(...y, row + 1), there) })
    many(5, { 'new table': () => { save(); return edit(() => d.createTable(x.sec, x.para, x.offset, 8, 4)) }, 'undo the new table': undo })

    // A letter on 40 pages from the first one to the last one, or on all pages of a shorter document, because its time depends on the place.
    d.free()
    d = open()
    result.letters = []
    const places = Math.min(40, pages)
    for (let i = 0; i < places; i++) {
      const page = Math.floor(((i + 0.5) * pages) / places)
      if (page >= d.pageCount()) break
      const run = linesOf(d, page).find((one) => !one.cellPath)
      if (!run) continue
      const para = run.parentParaIdx ?? run.paraIdx
      result.letters.push([page + 1, median(Array.from({ length: 3 }, () =>
        edit(() => d.replaceBodyTextLocal(run.secIdx, para, run.charStart + 2, 0, 'a'),
          () => JSON.parse(d.getCursorRect(run.secIdx, para, run.charStart + 3)).pageIndex)))])
    }
  }
  return { ...result, place, memory: memory() }
}
