#!/usr/bin/env node
// Makes documents with random tables that are longer than a page, for `measure/layout.py --made FOLDER`.
//
//   node measure/tables.mjs PACKAGE FOLDER [NUMBER]
//
// Each document has one table with 1 to 6 rows and 1 to 3 columns, between lines of text. Cells hold 0 to 120 lines. Some
// cells are merged, and some hold a table of their own. The table can break at each line or only between rows.
// The number of the document decides everything, and no document is left out. Each line has its own mark, L0001 and so on,
// and the name of the file says how many there are. So a program can see which lines are on no page.
import fs from 'node:fs'
import path from 'node:path'
import { pathToFileURL } from 'node:url'

const [folder, out, number = '100'] = process.argv.slice(2)
if (!out) {
  console.error('node measure/tables.mjs PACKAGE FOLDER [NUMBER]')
  process.exit(2)
}
const m = await import(pathToFileURL(path.resolve(folder, 'rhwp.js')))
m.initSync({ module: fs.readFileSync(path.join(folder, 'rhwp_bg.wasm')) })
globalThis.measureTextWidth = (font, text) => text.length * 8

function random(seed) {
  let state = (BigInt(seed) * 0x9e3779b97f4a7c15n) & 0xffffffffffffffffn | 1n
  return (bound) => {
    state ^= state >> 12n
    state = (state ^ (state << 25n)) & 0xffffffffffffffffn
    state ^= state >> 27n
    return Number(((state * 0x2545f4914f6cdd1dn) & 0xffffffffffffffffn) >> 33n) % bound
  }
}

/** A table: its size, its merged cells (column, first row, last row), and the lines and the inner table of each cell. */
function plan(below, depth) {
  const rows = 1 + below(6)
  const cols = 1 + below(3)
  const merged = []
  const cells = []
  for (let col = 0; col < cols; col++) {
    for (let row = 0; row < rows; ) {
      const span = 1 + below(rows - row)
      const joined = span > 1 && cols > 1 && below(3) === 0
      if (joined) merged.push([col, row, row + span - 1])
      const lines = [40 + below(80), 5 + below(25), 5 + below(25), 0][below(8)] ?? 1 + below(3)
      cells.push({ row, col, lines, inner: depth && below(8) === 0 ? plan(below, depth - 1) : null })
      row += joined ? span : 1
    }
  }
  return { rows, cols, merged, cells, pageBreak: cols > 1 && below(2) ? 1 : 2 }
}

function make(seed) {
  const below = random(seed)
  const table = plan(below, 1)
  const d = m.HwpDocument.createEmpty()
  d.createBlankDocument()
  let marks = 0
  const mark = () => `L${String(++marks).padStart(4, '0')}`
  const before = below(48)
  for (let i = 0; i < before; i++) {
    const text = mark()
    d.insertText(0, i, 0, text)
    d.splitParagraph(0, i, text.length)
  }
  const fill = (paragraph, control, made, outer, spec) => {
    // `outer` leads to the cell that holds the table. Its last step gets the control of the table.
    const at = (cell, para) => JSON.stringify([...outer, { controlIndex: control, cellIndex: cell, cellParaIndex: para }])
    const table = at(0, 0)
    d.setTablePropertiesByPath(0, paragraph, table, JSON.stringify({ pageBreak: spec.pageBreak }))
    for (const [col, first, last] of spec.merged) d.mergeTableCellsByPath(0, paragraph, table, first, col, last, col)
    const count = JSON.parse(d.getTableDimensionsByPath(0, paragraph, table)).cellCount
    for (let index = 0; index < count; index++) {
      const { row, col } = JSON.parse(d.getCellInfoByPath(0, paragraph, at(index, 0)))
      const cell = spec.cells.find((one) => one.row === row && one.col === col)
      for (let line = 0; line < cell.lines; line++) {
        if (line) d.splitParagraphInCellByPath(0, paragraph, at(index, line - 1), 5)
        d.insertTextInCellByPath(0, paragraph, at(index, line), 0, mark())
      }
      if (!cell.inner) continue
      const last = Math.max(cell.lines - 1, 0)
      if (cell.lines) d.splitParagraphInCellByPath(0, paragraph, at(index, last), 5)
      const place = cell.lines ? last + 1 : 0
      const size = JSON.stringify({ rowCount: cell.inner.rows, colCount: cell.inner.cols })
      const inner = JSON.parse(d.createTableInCellByPath(0, paragraph, at(index, place), 0, size)).cellPath
      fill(paragraph, inner.at(-1).controlIndex, inner, inner.slice(0, -1), cell.inner)
    }
  }
  d.beginBatch()
  const { paraIdx, controlIdx } = JSON.parse(d.createTable(0, before, 0, table.rows, table.cols))
  fill(paraIdx, controlIdx, null, [], table)
  d.endBatch()
  const last = d.getParagraphCount(0) - 1
  if (last !== paraIdx) d.insertText(0, last, 0, mark())
  const hwp = seed % 2 === 0
  const bytes = hwp ? d.exportHwp() : d.exportHwpx()
  d.free()
  return { name: `table-${String(seed).padStart(3, '0')}-${marks}.${hwp ? 'hwp' : 'hwpx'}`, bytes }
}

fs.mkdirSync(out, { recursive: true })
for (let seed = 1; seed <= Number(number); seed++) {
  const { name, bytes } = make(seed)
  fs.writeFileSync(path.join(out, name), bytes)
}
console.log(`${number} documents in ${out}`)
