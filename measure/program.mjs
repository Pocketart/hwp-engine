#!/usr/bin/env node
// Measures the edits of tools/hancom_mac/times.py with the engine, to compare them with HWP for Mac.
//
//   node measure/program.mjs rhwp=OLD/pkg rocket-hwp=pkg [--rounds 3] [--out measure/results/program.json]
//
// It runs in Chromium. It needs `(cd rhwp-studio && npm ci)` once, and CHROME if the program is not in a usual place.
// The place is near the middle of the document, on the same page as in HWP. After each edit all pages are correct, and the page with the edit is painted.
// The times are from the start of the edit to the painted page. The times of HWP are processor time of the full program, which
// also draws its window. HWP can draw some edits together. So the comparison shows the size of the difference only.
import fs from 'node:fs'
import path from 'node:path'
import { ROOT, computer, load, median, packagesOf, show, startBrowser } from './browser.mjs'

// `page` is the page of the edits in HWP, if it is not the middle one.
const DOCUMENTS = [
  { name: 'exam', title: 'Korean exam', file: 'samples/exam_kor.hwp' },
  { name: 'water', title: 'K-water request', file: 'samples/k-water-rfp-2024.hwp', page: 16 },
  { name: 'taxi', title: 'Taxi report', file: 'samples/issue10486/cheongju-taxi-report-173p.hwp' },
  { name: 'waste', title: 'Waste plan', file: 'samples/issue10455/cheonan-waste-plan-full-252p.hwp', page: 146 },
  { name: 'giant', title: 'One giant table', file: 'samples/issue1949_giant_cell_nested_tables_perf.hwp' },
]
// The names are those of the results of tools/hancom_mac/times.py.
export const STEPS = {
  open: 'Open the document', letter: 'A letter', return: 'Return: a new paragraph', 'undo a return': 'Undo a Return', bold: 'Bold, 3 letters',
  'paste about two pages': 'Paste about two pages', 'undo the paste': 'Undo the paste', save: 'Save as HWP',
  hwpx: 'Save as HWPX', draw: 'Draw all pages as SVG', 'letter in a cell': 'A letter in a table', 'bold in a cell': 'Bold in a table, 3 letters',
  'underline in a cell': 'Underline in a table, 3 letters', 'larger letters in a cell': 'Larger letters in a table, 3 letters', 'new row': 'A new row',
  'delete the row': 'Delete the row', 'new table': 'A new table, 8 × 4', 'undo the new table': 'Undo the new table',
}

const args = process.argv.slice(2)
const option = (name, value) => (args.includes(name) ? args.splice(args.indexOf(name), 2)[1] : value)
const rounds = Number(option('--rounds', 3))
const only = option('--only')?.split(',')
const out = option('--out')
const packages = packagesOf(args)
if (!packages.length) {
  console.error('node measure/program.mjs NAME=PACKAGE [NAME=PACKAGE] [--rounds N] [--only NAMES] [--out FILE]')
  process.exit(2)
}

/** One round in the browser: all steps for one document in one version. */
async function round({ url, page }) {
  const m = await import(`${url}/rhwp.js`)
  const exports = await m.default()
  const context = document.createElement('canvas').getContext('2d')
  globalThis.measureTextWidth = (font, text) => { context.font = font; return context.measureText(text).width }
  const bytes = new Uint8Array(await (await fetch(`${url}/document`)).arrayBuffer())
  const canvas = document.createElement('canvas')
  document.body.append(canvas)
  const now = () => performance.now()
  const middle = (list) => list.sort((a, b) => a - b)[list.length >> 1]
  const reason = (error) => String(error?.message ?? error).slice(0, 160)
  const start = () => { const d = new m.HwpDocument(bytes); d.pageCount(); return d }
  const paint = (d, page) => {
    d.renderPageToCanvas(page, canvas, 1)
    canvas.getContext('2d').getImageData(0, 0, 1, 1) // waits until the picture is there
  }
  start().free() // the first document also warms the compiler
  const result = {}
  const from = now()
  const d = start()
  paint(d, 0)
  result.open = now() - from
  try { d.convertToEditable?.() } catch {}

  const pages = d.pageCount()
  const place = page ? page - 1 : pages >> 1
  const order = [...Array(pages).keys()].sort((a, b) => Math.abs(a - place) - Math.abs(b - place))
  const runs = (page) => JSON.parse(d.getPageTextLayout(page)).runs.filter((run) =>
    run.text.trim().length >= 4 && run.charStart !== undefined && run.paraIdx < 1e9 && !(run.parentParaIdx >= 1e9)) // not a page number or a header
  // The first line of plain text near this page. A document without plain text there gives a line of a table.
  let first
  for (const page of order.slice(0, 21)) if ((first = runs(page).find((run) => !run.cellPath))) break
  first ??= order.map((page) => runs(page)[0]).find(Boolean)
  const cell = first.cellPath
  const x = { sec: first.secIdx, para: first.parentParaIdx ?? first.paraIdx, offset: first.charStart + 2 }
  const at = (more = 0) => JSON.stringify(cell.map((one, i) => (i === cell.length - 1 ? { ...one, cellParaIndex: one.cellParaIndex + more } : one)))
  const caret = (more, offset) => JSON.parse(cell ? d.getCursorRectByPath(x.sec, x.para, at(more), offset) : d.getCursorRect(x.sec, x.para + more, offset)).pageIndex
  const begun = caret(0, x.offset) + 1
  const act = {
    letter: () => {
      if (!cell) d.replaceBodyTextLocal(x.sec, x.para, x.offset, 0, 'a')
      else if (cell.length === 1) d.insertTextInCellDeferredPagination(x.sec, x.para, cell[0].controlIndex, cell[0].cellIndex, cell[0].cellParaIndex, x.offset, 'a')
      else if (d.replaceTextInCellByPathDeferredPagination) d.replaceTextInCellByPathDeferredPagination(x.sec, x.para, at(), x.offset, 0, 'a')
      else d.insertTextInCellByPath(x.sec, x.para, at(), x.offset, 'a')
      return [0, x.offset + 1]
    },
    split: () => { if (cell) d.splitParagraphInCellByPath(x.sec, x.para, at(), x.offset); else d.splitParagraph(x.sec, x.para, x.offset); return [1, 0] },
    join: () => { if (cell) d.mergeParagraphInCellByPath(x.sec, x.para, at(1)); else d.mergeParagraph(x.sec, x.para + 1); return [0, x.offset] },
    bold: (i) => {
      const how = JSON.stringify({ bold: i % 2 === 0 })
      if (cell) d.applyCharFormatInCellByPath(x.sec, x.para, at(), x.offset - 2, x.offset + 1, how)
      else d.applyCharFormat(x.sec, x.para, x.offset - 2, x.offset + 1, how)
      return [0, x.offset]
    },
    paste: () => { if (cell) d.pasteInternalInCellByPath(x.sec, x.para, at(), x.offset); else d.pasteInternal(x.sec, x.para, x.offset); return [0, x.offset] },
  }
  const step = (name, i) => {
    const begin = now()
    const [more, offset] = act[name](i)
    d.flushDeferredPagination()
    d.pageCount()
    paint(d, caret(more, offset))
    return now() - begin
  }
  const many = (name, act) => { try { result[name] = middle(act()) } catch (error) { (result.failed ??= {})[name] = reason(error) } }
  many('letter', () => Array.from({ length: 21 }, (_, i) => step('letter', i)).slice(1))
  try {
    const split = []
    const join = []
    for (let i = 0; i < 9; i++) { split.push(step('split', i)); join.push(step('join', i)) }
    result.return = middle(split)
    result['undo a return'] = middle(join)
  } catch (error) { (result.failed ??= {}).return = (result.failed['undo a return'] = reason(error)) }
  many('bold', () => Array.from({ length: 10 }, (_, i) => step('bold', i)))
  try {
    // About two pages of text from this place on.
    const page = caret(0, x.offset)
    // A paragraph that has only a table can have no place for the caret.
    const near = (more) => { try { return caret(more, 0) < page + 2 } catch { return true } }
    if (cell) {
      const last = cell.at(-1)
      const count = d.getCellParagraphCountByPath(x.sec, x.para, at())
      let more = 0
      while (last.cellParaIndex + more + 1 < count && near(more + 1)) more++
      d.copySelectionInCellByPath(x.sec, x.para, at(), last.cellParaIndex, x.offset, last.cellParaIndex + more, 0)
    } else {
      let more = 0
      while (x.para + more + 1 < d.getParagraphCount(x.sec) && near(more + 1)) more++
      d.copySelection(x.sec, x.para, x.offset, x.para + more, 0)
    }
    const paste = []
    const undo = []
    result.pages = [d.pageCount()]
    for (let i = 0; i < 4; i++) {
      const begin = now()
      const before = d.saveSnapshot()
      step('paste', i)
      paste.push(now() - begin)
      result.pages[1] = d.pageCount()
      const back = now()
      d.restoreSnapshot(before)
      d.pageCount()
      paint(d, caret(0, x.offset))
      undo.push(now() - back)
      d.discardSnapshot?.(before)
    }
    result['paste about two pages'] = middle(paste)
    result['undo the paste'] = middle(undo)
  } catch (error) { (result.failed ??= {})['paste about two pages'] = (result.failed['undo the paste'] = reason(error)) }
  many('save', () => Array.from({ length: 3 }, () => { const begin = now(); d.exportHwp(); return now() - begin }))
  many('hwpx', () => Array.from({ length: 3 }, () => { const begin = now(); d.exportHwpx(); return now() - begin }))
  many('draw', () => { const begin = now(); for (let page = 0; page < d.pageCount(); page++) d.renderPageSvg(page); return [now() - begin] })
  // The next table. In the document with one giant table, all steps above are in its cell already.
  const tables = ['letter in a cell', 'bold in a cell', 'underline in a cell', 'larger letters in a cell', 'new row', 'delete the row', 'new table', 'undo the new table']
  if (cell) for (const name of tables) result[name] = null
  else try {
    // A text box has a cell too, but no rows.
    const inTable = (one) => {
      if (one.cellPath?.length !== 1) return false
      try { return JSON.parse(d.getTableDimensions(one.secIdx, one.parentParaIdx, one.cellPath[0].controlIndex)).rowCount > 1 } catch { return false }
    }
    let run
    for (const page of order) if ((run = runs(page).find(inTable))) break
    const [c] = run.cellPath
    const y = [run.secIdx, run.parentParaIdx, c.controlIndex]
    const offset = run.charStart + 2
    const timed = (act, page) => { const begin = now(); act(); d.flushDeferredPagination(); d.pageCount(); paint(d, page()); return now() - begin }
    const there = () => JSON.parse(d.getCursorRectByPath(y[0], y[1], JSON.stringify(run.cellPath), offset)).pageIndex
    const times = (name, count, act) => { result[name] = middle(Array.from({ length: count }, (_, i) => timed(() => act(i), there))) }
    result.table = { page: there() + 1, text: run.text, ...JSON.parse(d.getTableDimensions(...y)) }
    times('letter in a cell', 20, () => d.insertTextInCellDeferredPagination(...y, c.cellIndex, c.cellParaIndex, offset, 'a'))
    const format = (how) => d.applyCharFormatInCell(...y, c.cellIndex, c.cellParaIndex, offset - 2, offset + 1, JSON.stringify(how))
    times('bold in a cell', 10, (i) => format({ bold: i % 2 === 0 }))
    times('underline in a cell', 10, (i) => format({ underline: i % 2 === 0, underlineType: 'Bottom' }))
    times('larger letters in a cell', 10, (i) => format({ fontSize: 1100 + 100 * i }))
    const { row } = JSON.parse(d.getCellInfo(...y, c.cellIndex))
    times('new row', 5, () => d.insertTableRow(...y, row, true))
    times('delete the row', 5, () => d.deleteTableRow(...y, row + 1))
    const [made, undone] = [[], []]
    for (let i = 0; i < 5; i++) {
      const before = d.saveSnapshot()
      made.push(timed(() => d.createTable(x.sec, x.para, x.offset, 8, 4), () => caret(0, x.offset)))
      undone.push(timed(() => d.restoreSnapshot(before), () => caret(0, x.offset)))
      d.discardSnapshot?.(before)
    }
    result['new table'] = middle(made)
    result['undo the new table'] = middle(undone)
  } catch (error) { for (const name of tables) if (result[name] === undefined) (result.failed ??= {})[name] = reason(error) }
  // A letter on 40 pages from the first one to the last one, or on all pages of a shorter document, because its time depends on the place. Three letters on each page.
  if (!cell) {
    const fresh = start()
    try { fresh.convertToEditable?.() } catch {}
    result.letters = []
    const places = Math.min(40, pages)
    for (let i = 0; i < places; i++) {
      const page = Math.floor(((i + 0.5) * pages) / places)
      if (page >= fresh.pageCount()) break
      const run = JSON.parse(fresh.getPageTextLayout(page)).runs.find((one) =>
        one.text.trim().length >= 4 && one.charStart !== undefined && one.paraIdx < 1e9 && !(one.parentParaIdx >= 1e9) && !one.cellPath)
      if (!run) continue
      const para = run.parentParaIdx ?? run.paraIdx
      result.letters.push([page + 1, middle(Array.from({ length: 3 }, () => {
        const begin = now()
        fresh.replaceBodyTextLocal(run.secIdx, para, run.charStart + 2, 0, 'a')
        fresh.flushDeferredPagination()
        fresh.pageCount()
        paint(fresh, JSON.parse(fresh.getCursorRect(run.secIdx, para, run.charStart + 3)).pageIndex)
        return now() - begin
      }))])
    }
    fresh.free()
  }
  return { ...result, place: { page: begun, of: pages, cell: Boolean(cell) }, memory: exports.memory.buffer.byteLength }
}

const documents = DOCUMENTS.filter((one) => !only || only.includes(one.name))
for (const one of documents) one.bytes = new Uint8Array(fs.readFileSync(path.join(ROOT, one.file)))
const browser = await startBrowser(packages, documents)
const before = load()
const results = documents.map(() => packages.map(() => []))
for (let turn = 0; turn < rounds; turn++) {
  for (const d of documents.keys()) {
    const order = [...packages.keys()]
    if (turn % 2) order.reverse()
    for (const p of order) results[d][p].push(await browser.run(round, p, d, { page: documents[d].page }))
  }
}
await browser.close()

const hancom = JSON.parse(fs.readFileSync(path.join(ROOT, 'measure/results/hancom-mac.json'), 'utf8')).documents
const on = computer()
console.log(`${rounds} rounds, Chromium, ${on.processor}, load ${before} to ${load()}. All values are medians in ms.`)
for (const [d, one] of documents.entries()) {
  const { place } = results[d][0][0]
  console.log(`\n${one.title}, page ${place.page} of ${place.of}${place.cell ? ', in a table cell' : ''}\n`)
  console.log(`| | ${packages.map((p) => p.name).join(' | ')} | HWP for Mac |\n| --- |${' ---: |'.repeat(packages.length + 1)}`)
  for (const [key, title] of Object.entries(STEPS)) {
    const values = packages.map((_, p) => {
      const list = results[d][p].map((x) => x[key]).filter((v) => v !== undefined)
      return list.includes(null) ? '–' : list.length === rounds ? show(median(list)) : `**failed** ${results[d][p][0].failed?.[key] ?? ''}`
    })
    console.log(`| ${title} | ${values.join(' | ')} | ${hancom[one.file]?.[key] ? show(median(hancom[one.file][key])) : '–'} |`)
  }
  const places = packages.map((_, p) => results[d][p][0].letters?.map(([, ms]) => ms))
  if (places[0]) console.log(`| A letter on ${places[0].length} pages, median and slowest | ${places.map((list) => `${show(median(list))}, ${show(Math.max(...list))}`).join(' | ')} | |`)
  console.log(`| Pages after the paste | ${packages.map((_, p) => results[d][p][0].pages?.join(' → ')).join(' | ')} | |`)
  console.log(`| Memory, MB | ${packages.map((_, p) => Math.round(median(results[d][p].map((x) => x.memory)) / 2 ** 20)).join(' | ')} | |`)
}
if (out) fs.writeFileSync(out, `${JSON.stringify({ rounds, computer: on, documents: documents.map(({ bytes, ...rest }) => rest), packages: packages.map(({ name }) => ({ name })), results }, null, 1)}\n`)
