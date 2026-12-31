// What a person waits for in the editor: a document opens, and a letter is on the screen.
//
// Each version uses the fastest way that it has for a letter, as an editor does: it changes the text, finds the caret and
// paints. Then it breaks the pages. "with all pages" is the time until that is done too.
// The places are the same for all versions, and `measure/results` keeps them.
import { DOCUMENTS, linesOf, median, now, painter, rowsOf, start } from '../engine.mjs'

export const where = 'browser'
export const documents = [{ ...DOCUMENTS.exam, title: 'Exam paper, two columns' }, DOCUMENTS.analysis, DOCUMENTS.waste]
export const NAMES = {
  open: 'Open the document',
  first: 'Open it and show page 1',
  text: 'A letter in plain text, visible',
  textAll: 'A letter in plain text, with all pages',
  table: 'A letter in a long table, visible',
  tableAll: 'A letter in a long table, with all pages',
  nested: 'A letter in a table in a table, visible',
  nestedAll: 'A letter in a table in a table, with all pages',
  row: 'A new row in a table',
  whole: 'Paint a page',
  part: 'Paint one line of a page',
}
export const values = (round) => Object.entries(NAMES).map(([key, name]) => [name, round[key]])

/**
 * Where to type: in the 41 pages around the middle of the document, the first line of plain text from the middle, the
 * first line in the table with the most rows, and the first line in a table in a table.
 */
export async function find(program) {
  const { open } = await start(program)
  const d = open()
  const pages = d.pageCount()
  const middle = pages >> 1
  const order = [...Array(pages).keys()].sort((a, b) => Math.abs(a - middle) - Math.abs(b - middle) || a - b).slice(0, 41)
  const found = { pages }
  let most = 0
  for (const page of order) {
    for (const run of linesOf(d, page)) {
      const place = { page, sec: run.secIdx, para: run.parentParaIdx ?? run.paraIdx, path: run.cellPath, offset: run.charStart + 2 }
      if (!run.cellPath) found.text ??= { ...place, box: { x: run.x, y: run.y, w: run.w, h: run.h } }
      else if (run.cellPath.length > 1) found.nested ??= place
      else {
        const rows = rowsOf(d, place.sec, place.para, run.cellPath[0].controlIndex)
        if (rows > most) {
          most = rows
          found.table = { ...place, rows }
        }
      }
    }
  }
  return found
}

export async function round({ spots, ...program }) {
  const { m, open } = await start(program)
  const { canvas, done, paint } = painter()
  const result = {}
  // The first document also warms the compiler, so it does not count.
  const warm = open()
  paint(warm, 0)
  warm.free()
  const begin = now()
  const d = new m.HwpDocument(program.bytes)
  d.pageCount()
  result.open = now() - begin
  paint(d, 0)
  result.first = now() - begin
  try { d.convertToEditable?.() } catch {}

  const caret = (x) => JSON.parse(x.path
    ? d.getCursorRectByPath(x.sec, x.para, JSON.stringify(x.path), x.offset)
    : d.getCursorRect(x.sec, x.para, x.offset)).pageIndex
  const part = (page, { x, y, width, height }) => {
    d.renderPagePatchToCanvasFilteredWithProfile(page, canvas, 1, 'all', 'screen', x, y, width, height)
    done()
  }
  const insert = (x, json) => {
    if (!x.path) return d.replaceBodyTextLocal(x.sec, x.para, x.offset, 0, '가')
    if (x.path.length === 1) {
      const [{ controlIndex, cellIndex, cellParaIndex }] = x.path
      return d.insertTextInCellDeferredPagination(x.sec, x.para, controlIndex, cellIndex, cellParaIndex, x.offset, '가')
    }
    if (d.replaceTextInCellByPathDeferredPagination) return d.replaceTextInCellByPathDeferredPagination(x.sec, x.para, json, x.offset, 0, '가')
    d.insertTextInCellByPath(x.sec, x.para, json, x.offset, '가')
    return '{}'
  }
  const letter = (x) => {
    const json = JSON.stringify(x.path)
    paint(d, caret(x))
    const from = now()
    const { focusedPagePatch } = JSON.parse(insert(x, json))
    const page = caret(x)
    if (focusedPagePatch) part(page, focusedPagePatch)
    else paint(d, page)
    const shown = now() - from
    d.flushDeferredPagination()
    d.pageCount()
    const all = now() - from
    if (x.path) d.deleteTextInCellByPath(x.sec, x.para, json, x.offset, 1)
    else d.deleteText(x.sec, x.para, x.offset, 1)
    d.pageCount()
    return [shown, all]
  }
  for (const kind of ['text', 'table', 'nested']) {
    if (!spots[kind]) continue
    const times = Array.from({ length: 4 }, () => letter(spots[kind])).slice(1)
    result[kind] = median(times.map(([shown]) => shown))
    result[`${kind}All`] = median(times.map(([, all]) => all))
  }
  if (spots.table) {
    const { sec, para, path: [{ controlIndex, cellIndex }] } = spots.table
    result.row = median(Array.from({ length: 3 }, () => {
      paint(d, caret(spots.table))
      const from = now()
      const row = JSON.parse(d.getCellInfo(sec, para, controlIndex, cellIndex)).row ?? 0
      d.insertTableRow(sec, para, controlIndex, row, true)
      d.pageCount()
      paint(d, caret(spots.table))
      const all = now() - from
      d.deleteTableRow(sec, para, controlIndex, row + 1)
      d.pageCount()
      return all
    }))
  }
  if (spots.text) {
    const { x, y, w, h } = spots.text.box
    const page = caret(spots.text)
    const times = Array.from({ length: 3 }, () => {
      const from = now()
      paint(d, page)
      const whole = now()
      part(page, { x: x + 0.4, y: y + 0.4, width: w, height: h })
      return [whole - from, now() - whole]
    })
    result.whole = median(times.map(([whole]) => whole))
    result.part = median(times.map(([, line]) => line))
  }
  return result
}
