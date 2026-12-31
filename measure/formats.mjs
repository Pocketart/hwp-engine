#!/usr/bin/env node
// Measures each format of letters: bold, italic, underline, highlight, size, font and others.
//
//   node measure/formats.mjs rhwp=OLD/pkg rocket-hwp=NEW/pkg [--rounds 3] [--only waste] [--public | --stress] [--out measure/results/formats.json]
//
// It uses the WebAssembly packages in Node.js, as on a server. A format goes on three letters, at five places near the middle of
// the document. After each format all pages are correct. "In one batch" puts 1,000 formats of all types evenly in the document,
// and makes the pages one time at the end.
import fs from 'node:fs'
import path from 'node:path'
import { pathToFileURL } from 'node:url'
import { ROOT, computer, documentsOf, groupOf, load, median, packagesOf, show } from './browser.mjs'

const DOCUMENTS = [
  { name: 'exam', title: 'Korean exam', file: 'samples/exam_kor.hwp' },
  { name: 'analysis', title: 'Analysis with long tables', file: 'samples/76076_regulatory_analysis.hwp' },
  { name: 'waste', title: 'Waste plan', file: 'samples/issue10455/cheonan-waste-plan-full-252p.hwp' },
]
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
const MANY = 1000

/** All cases of one document in one version: { text: { name: ms }, cell: { name: ms }, pages }. */
async function measure(folder, bytes, turn) {
  const m = await import(`${pathToFileURL(path.join(folder, 'rhwp.js'))}?${turn}`) // a new instance with its own memory
  m.initSync({ module: fs.readFileSync(path.join(folder, 'rhwp_bg.wasm')) })
  globalThis.measureTextWidth = (font, text) => text.length * 8
  const open = () => {
    const d = new m.HwpDocument(bytes)
    d.pageCount()
    try { d.convertToEditable?.() } catch {}
    return d
  }
  const places = { text: [], cell: [] }
  const first = open()
  const pages = first.pageCount()
  const seen = new Set()
  for (let page = 0; page < pages; page++) {
    for (const run of JSON.parse(first.getPageTextLayout(page)).runs) {
      if (run.text.trim().length < 5 || run.charStart === undefined || !(run.paraIdx < 1e9) || run.cellPath?.length > 1) continue
      const place = { sec: run.secIdx, para: run.parentParaIdx ?? run.paraIdx, path: run.cellPath?.[0], from: run.charStart + 1 }
      const key = JSON.stringify([place.sec, place.para, place.path])
      if (seen.has(key)) continue
      seen.add(key)
      // The second paragraph of a cell also has a path, but a text box has no rows.
      if (place.path) try { JSON.parse(first.getTableDimensions(place.sec, place.para, place.path.controlIndex)) } catch { continue }
      places[place.path ? 'cell' : 'text'].push(place)
    }
  }
  first.free()
  const apply = (d, { sec, para, path: cell, from }, format) => (cell
    ? d.applyCharFormatInCell(sec, para, cell.controlIndex, cell.cellIndex, cell.cellParaIndex, from, from + 3, JSON.stringify(format))
    : d.applyCharFormat(sec, para, from, from + 3, JSON.stringify(format)))
  const time = (act) => {
    const from = performance.now()
    act()
    return performance.now() - from
  }
  // The first document also warms the compiler, so it does not count.
  const warm = open()
  for (const format of Object.values(FORMATS)) for (const x of places.text.slice(0, 5)) { apply(warm, x, format); warm.pageCount() }
  warm.free()

  const result = { pages }
  for (const [where, all] of Object.entries(places)) {
    if (all.length < 2 * PLACES) continue
    const times = result[where] = {}
    const middle = all.length >> 1
    const d = open()
    // Also near the middle. At the end of the document, less text follows, and that makes the edit faster.
    times[FIRST] = time(() => { apply(d, all[middle - PLACES], FORMATS.Bold); d.pageCount() })
    for (const [name, format] of Object.entries(FORMATS)) {
      times[name] = median(Array.from({ length: PLACES }, (_, i) =>
        time(() => { apply(d, all[middle - (PLACES >> 1) + i], format); d.pageCount() })))
    }
    d.free()
    const b = open()
    const formats = Object.values(FORMATS)
    times[BATCH] = time(() => {
      b.beginBatch()
      for (let i = 0; i < MANY; i++) apply(b, all[Math.floor(((i + 0.5) * all.length) / MANY)], formats[i % formats.length])
      b.endBatch()
      b.pageCount()
    })
    b.free()
  }
  return result
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const args = process.argv.slice(2)
  const option = (name, value) => (args.includes(name) ? args.splice(args.indexOf(name), 2)[1] : value)
  const group = groupOf(args)
  const rounds = Number(option('--rounds', 3))
  const only = option('--only')?.split(',')
  const out = option('--out')
  const packages = packagesOf(args)
  if (!packages.length) {
    console.error('node measure/formats.mjs NAME=PACKAGE [NAME=PACKAGE] [--rounds N] [--only NAMES] [--public | --stress] [--out FILE]')
    process.exit(2)
  }
  const documents = documentsOf(DOCUMENTS, group, only)
  const before = load()
  const results = documents.map(() => packages.map(() => []))
  for (let turn = 0; turn < rounds; turn++) {
    for (const [d, one] of documents.entries()) {
      const bytes = new Uint8Array(fs.readFileSync(path.join(ROOT, one.file)))
      const order = [...packages.keys()]
      if (turn % 2) order.reverse()
      for (const p of order) results[d][p].push(await measure(packages[p].folder, bytes, `${turn}-${d}`))
    }
  }
  const on = computer()
  console.log(`${rounds} rounds, Node.js, ${on.processor}, load ${before} to ${load()}. All times are medians in ms.`)
  for (const [d, one] of documents.entries()) {
    console.log(`\n${one.title}, ${results[d][0][0].pages} pages\n`)
    console.log(`| | ${packages.flatMap(({ name }) => [`${name}, text`, `${name}, cell`]).join(' | ')} |\n| --- |${' ---: |'.repeat(2 * packages.length)}`)
    for (const name of [FIRST, ...Object.keys(FORMATS), BATCH]) {
      const values = packages.flatMap((_, p) => ['text', 'cell'].map((where) => {
        const list = results[d][p].map((x) => x[where]?.[name])
        return list.includes(undefined) ? '–' : show(median(list))
      }))
      console.log(`| ${name} | ${values.join(' | ')} |`)
    }
  }
  if (out) fs.writeFileSync(out, `${JSON.stringify({ rounds, computer: on, documents, packages: packages.map(({ name }) => ({ name })), results }, null, 1)}\n`)
}
