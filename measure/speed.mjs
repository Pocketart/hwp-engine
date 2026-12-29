#!/usr/bin/env node
// Measures one or more WebAssembly packages of the engine in Chromium. All values are medians in ms.
//
//   (cd rhwp-studio && npm ci)      # once, for puppeteer-core
//   node measure/speed.mjs rhwp=OLD/pkg fork=NEW/pkg [--rounds 3] [--only exam] [--out FILE.json]
//
// CHROME is the program of Chromium or Chrome, if it is not in a usual place.
//
// The versions take turns: each round opens the document new in each version, in a new page of the browser, and the
// next round begins with the other version. Each round does each change three times and keeps the median.
// The places are found by a rule, with the first package: in the 41 pages around the middle of the document, the first
// line of plain text from the middle, the first line in the table with the most rows, and the first line in a table in a table.
// Each version uses the fastest way that it has for a letter, as an editor does: it changes the text, finds the caret and
// paints. Then it breaks the pages. "with all pages" is the time until that is done too.
import fs from 'node:fs'
import http from 'node:http'
import os from 'node:os'
import path from 'node:path'
import { createRequire } from 'node:module'
import { fileURLToPath, pathToFileURL } from 'node:url'

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..')
const DOCUMENTS = [
  { name: 'exam', title: 'Exam paper, two columns', file: 'samples/exam_kor.hwp' },
  { name: 'analysis', title: 'Analysis with long tables', file: 'samples/76076_regulatory_analysis.hwp' },
  { name: 'handbook', title: 'Handbook of a ministry', file: 'samples/2025 행정업무운영 편람(최종).hwpx' },
]
const CASES = {
  open: 'Open the document',
  first: 'Open the document and show page 1',
  text: 'Letter in plain text, shown',
  textAll: 'Letter in plain text, with all pages',
  table: 'Letter in a long table, shown',
  tableAll: 'Letter in a long table, with all pages',
  nested: 'Letter in a table in a table, shown',
  nestedAll: 'Letter in a table in a table, with all pages',
  row: 'New row in a table, with all pages, shown',
  whole: 'Paint a page',
  part: 'Paint one line of a page',
}

const args = process.argv.slice(2)
const option = (name, value) => (args.includes(name) ? args.splice(args.indexOf(name), 2)[1] : value)
const rounds = Number(option('--rounds', 3))
const only = option('--only')?.split(',')
const out = option('--out')
const packages = args.map((one) => ({ name: one.split('=')[0], folder: path.resolve(one.slice(one.indexOf('=') + 1)) }))
if (!packages.length) {
  console.error('node measure/speed.mjs NAME=PACKAGE [NAME=PACKAGE] [--rounds N] [--only NAMES] [--out FILE]')
  process.exit(2)
}

async function engine(folder) {
  const m = await import(pathToFileURL(path.join(folder, 'rhwp.js')))
  m.initSync({ module: fs.readFileSync(path.join(folder, 'rhwp_bg.wasm')) })
  globalThis.measureTextWidth = (font, text) => text.length * 8
  return m
}

/** Where to type, by the rule above. */
function places(m, bytes) {
  const d = new m.HwpDocument(bytes)
  const pages = d.pageCount()
  const middle = pages >> 1
  const order = [...Array(pages).keys()].sort((a, b) => Math.abs(a - middle) - Math.abs(b - middle) || a - b).slice(0, 41)
  const found = {}
  let rows = 0
  const tables = new Map()
  for (const page of order) {
    for (const run of JSON.parse(d.getPageTextLayout(page)).runs) {
      if (run.text.trim().length < 4 || run.charStart === undefined || run.paraIdx === undefined) continue
      const place = { page, sec: run.secIdx, para: run.parentParaIdx ?? run.paraIdx, path: run.cellPath, offset: run.charStart + 2 }
      const box = { x: run.x, y: run.y, w: run.w, h: run.h }
      if (!run.cellPath) found.text ??= { ...place, box }
      else if (run.cellPath.length > 1) found.nested ??= place
      else {
        const key = [place.sec, place.para, run.cellPath[0].controlIndex].join()
        if (!tables.has(key)) {
          let rowCount = 0 // a text box has a path too, but no rows
          try { ({ rowCount } = JSON.parse(d.getTableDimensions(place.sec, place.para, run.cellPath[0].controlIndex))) } catch {}
          tables.set(key, rowCount)
        }
        if (tables.get(key) > rows) {
          rows = tables.get(key)
          found.table = { ...place, rows }
        }
      }
    }
  }
  d.free()
  return { pages, ...found }
}

/** One round in the browser: everything for one document in one version. */
async function round({ url, spots }) {
  const m = await import(`${url}/rhwp.js`)
  await m.default()
  globalThis.measureTextWidth = (font, text) => text.length * 8
  const bytes = new Uint8Array(await (await fetch(`${url}/document`)).arrayBuffer())
  const canvas = document.createElement('canvas')
  document.body.append(canvas)
  const now = () => performance.now()
  const middle = (list) => list.sort((a, b) => a - b)[list.length >> 1]
  const result = {}
  // The first document of a page also warms the compiler, so it does not count.
  const warm = new m.HwpDocument(bytes)
  warm.pageCount()
  warm.renderPageToCanvas(0, canvas, 1)
  warm.free()
  let start = now()
  const d = new m.HwpDocument(bytes)
  d.pageCount()
  result.open = now() - start
  d.renderPageToCanvas(0, canvas, 1)
  canvas.getContext('2d').getImageData(0, 0, 1, 1)
  result.first = now() - start
  try { d.convertToEditable?.() } catch {}
  const paint = (page) => {
    d.renderPageToCanvas(page, canvas, 1)
    canvas.getContext('2d').getImageData(0, 0, 1, 1) // waits until the picture is there
  }
  const caret = (x) => JSON.parse(x.path
    ? d.getCursorRectByPath(x.sec, x.para, JSON.stringify(x.path), x.offset)
    : d.getCursorRect(x.sec, x.para, x.offset)).pageIndex
  for (const kind of ['text', 'table', 'nested']) {
    const x = spots[kind]
    if (!x) continue
    const shown = []
    const all = []
    const letter = () => {
      const page = caret(x)
      paint(page)
      const from = now()
      let answer = {}
      const json = JSON.stringify(x.path)
      if (!x.path) answer = JSON.parse(d.replaceBodyTextLocal(x.sec, x.para, x.offset, 0, '가'))
      else if (x.path.length === 1) {
        const p = x.path[0]
        answer = JSON.parse(d.insertTextInCellDeferredPagination(x.sec, x.para, p.controlIndex, p.cellIndex, p.cellParaIndex, x.offset, '가'))
      } else if (d.replaceTextInCellByPathDeferredPagination) {
        answer = JSON.parse(d.replaceTextInCellByPathDeferredPagination(x.sec, x.para, json, x.offset, 0, '가'))
      } else d.insertTextInCellByPath(x.sec, x.para, json, x.offset, '가')
      const at = caret(x)
      const q = answer.focusedPagePatch
      if (q) {
        d.renderPagePatchToCanvasFilteredWithProfile(at, canvas, 1, 'all', 'screen', q.x, q.y, q.width, q.height)
        canvas.getContext('2d').getImageData(0, 0, 1, 1)
      } else paint(at)
      const seen = now() - from
      d.flushDeferredPagination()
      d.pageCount()
      const done = now() - from
      if (x.path) d.deleteTextInCellByPath(x.sec, x.para, json, x.offset, 1)
      else d.deleteText(x.sec, x.para, x.offset, 1)
      d.pageCount()
      return [seen, done]
    }
    letter()
    for (let i = 0; i < 3; i++) {
      const [seen, done] = letter()
      shown.push(seen)
      all.push(done)
    }
    result[kind] = middle(shown)
    result[`${kind}All`] = middle(all)
  }
  if (spots.table) {
    const x = spots.table
    const times = []
    for (let i = 0; i < 3; i++) {
      const page = caret(x)
      paint(page)
      const from = now()
      const row = JSON.parse(d.getCellInfo(x.sec, x.para, x.path[0].controlIndex, x.path[0].cellIndex)).row ?? 0
      d.insertTableRow(x.sec, x.para, x.path[0].controlIndex, row, true)
      d.pageCount()
      paint(caret(x))
      times.push(now() - from)
      d.deleteTableRow(x.sec, x.para, x.path[0].controlIndex, row + 1)
      d.pageCount()
    }
    result.row = middle(times)
  }
  if (spots.text) {
    const { box } = spots.text
    const page = caret(spots.text)
    const whole = []
    const part = []
    for (let i = 0; i < 3; i++) {
      start = now()
      paint(page)
      whole.push(now() - start)
      start = now()
      d.renderPagePatchToCanvasFilteredWithProfile(page, canvas, 1, 'all', 'screen', box.x + 0.4, box.y + 0.4, box.w, box.h)
      canvas.getContext('2d').getImageData(0, 0, 1, 1)
      part.push(now() - start)
    }
    result.whole = middle(whole)
    result.part = middle(part)
  }
  return result
}

function chrome() {
  const known = [process.env.CHROME, '/usr/bin/chromium', '/usr/bin/google-chrome', '/usr/bin/chromium-browser',
    '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome']
  const found = known.find((one) => one && fs.existsSync(one))
  if (!found) throw new Error('Set CHROME to the program of Chromium or Chrome.')
  return found
}

const puppeteer = createRequire(path.join(ROOT, 'rhwp-studio/package.json'))('puppeteer-core')
const documents = DOCUMENTS.filter((one) => !only || only.includes(one.name))
const first = await engine(packages[0].folder)
for (const one of documents) {
  one.bytes = new Uint8Array(fs.readFileSync(path.join(ROOT, one.file)))
  one.spots = places(first, one.bytes)
}

const types = { '.js': 'text/javascript', '.wasm': 'application/wasm' }
const server = http.createServer((request, answer) => {
  const [, which, name] = new URL(request.url, 'http://x').pathname.split('/')
  if (!name) return answer.writeHead(200, { 'content-type': 'text/html' }).end('<!doctype html><title>speed</title>')
  const [p, d] = which.split('-').map(Number)
  answer.writeHead(200, { 'content-type': types[path.extname(name)] ?? 'application/octet-stream' })
  answer.end(name === 'document' ? documents[d].bytes : fs.readFileSync(path.join(packages[p].folder, path.basename(name))))
})
await new Promise((ready) => server.listen(0, '127.0.0.1', ready))
const origin = `http://127.0.0.1:${server.address().port}`
const browser = await puppeteer.launch({ executablePath: chrome(), headless: true, args: ['--no-sandbox'], protocolTimeout: 600000 })
const load = () => os.loadavg()[0].toFixed(0)
const before = load()
const times = documents.map(() => packages.map(() => ({})))
for (let turn = 0; turn < rounds; turn++) {
  for (const [d, one] of documents.entries()) {
    const order = [...packages.keys()]
    if (turn % 2) order.reverse()
    for (const p of order) {
      const page = await browser.newPage()
      await page.goto(origin)
      const got = await page.evaluate(round, { url: `${origin}/${p}-${d}`, spots: one.spots })
      for (const [key, ms] of Object.entries(got)) (times[d][p][key] ??= []).push(ms)
      await page.close()
    }
  }
}
await browser.close()
server.close()

const median = (list) => [...list].sort((a, b) => a - b)[list.length >> 1]
const show = (ms) => (ms < 10 ? ms.toFixed(1) : ms.toFixed(0))
console.log(`${rounds} rounds, ${os.cpus()[0].model}, ${os.cpus().length} threads, load ${before} to ${load()}`)
for (const [d, one] of documents.entries()) {
  console.log(`\n${one.title}, ${one.spots.pages} pages\n`)
  console.log(`| | ${packages.map((p) => p.name).join(' | ')} |\n| --- |${' ---: |'.repeat(packages.length)}`)
  for (const [key, title] of Object.entries(CASES))
    if (times[d][0][key]) console.log(`| ${title} | ${packages.map((_, p) => `${show(median(times[d][p][key]))} ms`).join(' | ')} |`)
}
if (out) fs.writeFileSync(out, JSON.stringify({ documents: documents.map(({ bytes, ...rest }) => rest), packages, times }, null, 1))
