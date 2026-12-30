#!/usr/bin/env node
// Measures many edits: the work of an agent, and of several people who edit one document at the same time.
//
//   node measure/batch.mjs rhwp=OLD/pkg fork=NEW/pkg [--rounds 3] [--only waste] [--limit 5] [--browser] [--public | --stress] [--out FILE.json]
//
// It uses the WebAssembly packages in Node.js, as on a server. `--browser` uses Chromium. It needs `(cd rhwp-studio && npm ci)`
// once, and CHROME if the program is not in a usual place. `--public` measures the documents of `samples/public`,
// and `--stress` those of `samples/stress`. `--only 15_,24_` takes those with one of these texts in their file name.
//
// Agent: N edits at places that lie evenly in the document. "One by one" has correct pages after each edit. "In one batch" has
// them at the end. An edit is a word in plain text, a word in a table cell, bold letters, or the next format of `measure/formats.mjs`.
// People: each person has a place in plain text, and all places lie evenly in the document. They type one letter in turns, and
// all pages are correct after each letter. "In one batch" applies one letter of each person and then makes the pages once.
// Mixed work: each person does the steps of MIXED, also in turns. They write and delete text, make and delete a table and a
// picture, and they paste three pages of the same document with their tables. An agent does the same steps in one batch.
// A case of an agent or of people who type stops after `--limit` seconds. Then the table shows the number of edits that it did, and the time for each edit is right.
// At the end the pages of the single edits and of the batch must be the same. The last table shows how many are not.
// A case that does not work stays in the tables as "failed", with the reason below. The last list says what the engine cannot do.
import fs from 'node:fs'
import path from 'node:path'
import { pathToFileURL } from 'node:url'
import { ROOT, computer, documentsOf, groupOf, load, median, packagesOf, show, startBrowser } from './browser.mjs'
import { FORMATS } from './formats.mjs'

const DOCUMENTS = [
  { name: 'exam', title: 'Korean exam', file: 'samples/exam_kor.hwp' },
  { name: 'analysis', title: 'Analysis with long tables', file: 'samples/76076_regulatory_analysis.hwp' },
  { name: 'waste', title: 'Waste plan', file: 'samples/issue10455/cheonan-waste-plan-full-252p.hwp' },
]
const PICTURE = 'samples/images/san-serif.jpg'
const MIXED = {
  letter: 'Type a letter', erase: 'Delete a letter', bold: 'Bold letters', format: 'Italic, size, font and others', split: 'Return: a new paragraph', join: 'Join two paragraphs',
  table: 'Make a table, 8 × 4', cell: 'Type a letter in the new table', row: 'Add a row', dropTable: 'Delete the table',
  picture: 'Put in a picture', dropPicture: 'Delete the picture',
  copy: 'Copy three pages', paste: 'Paste three pages', dropPages: 'Delete the three pages', all: 'All steps',
}
const KINDS = { word: 'A word in plain text', cell: 'A word in a table cell', bold: 'Bold letters', format: 'Formats of all types' }

const args = process.argv.slice(2)
const flag = (name) => args.includes(name) && Boolean(args.splice(args.indexOf(name), 1))
const option = (name, value) => (args.includes(name) ? args.splice(args.indexOf(name), 2)[1] : value)
const browserMode = flag('--browser')
const group = groupOf(args)
const rounds = Number(option('--rounds', 3))
const limit = Number(option('--limit', 5)) * 1000
const only = option('--only')?.split(',')
const counts = option('--edits', '100,1000,10000').split(',').map(Number)
const people = option('--people', '1,2,5,20').split(',').map(Number)
const out = option('--out')
const packages = packagesOf(args)
if (!packages.length) {
  console.error('node measure/batch.mjs NAME=PACKAGE [NAME=PACKAGE] [--rounds N] [--only NAMES] [--limit SECONDS] [--browser] [--public | --stress] [--out FILE]')
  process.exit(2)
}

/** All cases of one document in one version. The browser gets the text of this function, so it uses nothing from outside. */
async function measure({ url, wasm, bytes, picture64, formats, counts, people, limit }) {
  const m = await import(wasm ? url : `${url}/rhwp.js`)
  const exports = wasm ? m.initSync({ module: wasm }) : await m.default()
  bytes ??= new Uint8Array(await (await fetch(`${url}/document`)).arrayBuffer())
  globalThis.measureTextWidth = (font, text) => text.length * 8
  const now = () => performance.now()
  const open = () => {
    const d = new m.HwpDocument(bytes)
    d.pageCount()
    try { d.convertToEditable?.() } catch {}
    return d
  }
  const places = { word: [], cell: [] }
  const first = open()
  const pages = first.pageCount()
  const seen = new Set()
  for (let page = 0; page < pages; page++) {
    for (const run of JSON.parse(first.getPageTextLayout(page)).runs) {
      if (run.text.trim().length < 4 || run.charStart === undefined || !(run.paraIdx < 1e9) || run.cellPath?.length > 1) continue
      const place = { sec: run.secIdx, para: run.parentParaIdx ?? run.paraIdx, path: run.cellPath?.[0], offset: run.charStart + 1, page }
      const key = JSON.stringify([place.sec, place.para, place.path])
      if (seen.has(key)) continue
      seen.add(key)
      // The second paragraph of a cell also has a path, but a text box has no rows.
      if (place.path) try { JSON.parse(first.getTableDimensions(place.sec, place.para, place.path.controlIndex)) } catch { continue }
      places[place.path ? 'cell' : 'word'].push(place)
    }
  }
  places.bold = places.format = places.word
  first.free()
  const evenly = (list, count) => Array.from({ length: count }, (_, i) =>
    list[count <= list.length ? Math.floor(((i + 0.5) * list.length) / count) : i % list.length])
  const insert = (d, x, text) => (x.path
    ? d.insertTextInCell(x.sec, x.para, x.path.controlIndex, x.path.cellIndex, x.path.cellParaIndex, x.offset, text)
    : d.insertText(x.sec, x.para, x.offset, text))
  const edit = {
    word: (d, x) => insert(d, x, '수정 '),
    cell: (d, x) => insert(d, x, '수정 '),
    bold: (d, x, i) => d.applyCharFormat(x.sec, x.para, x.offset - 1, x.offset + 2, JSON.stringify({ bold: i % 2 === 0 })),
    format: (d, x, i) => d.applyCharFormat(x.sec, x.para, x.offset - 1, x.offset + 2, formats[i % formats.length]),
  }
  const part = (sorted, share) => sorted[Math.min(sorted.length - 1, Math.floor(sorted.length * share))]
  const summary = (times) => {
    const sorted = [...times].sort((a, b) => a - b)
    return { done: times.length, total: times.reduce((a, b) => a + b, 0), median: part(sorted, 0.5), p95: part(sorted, 0.95), longest: sorted.at(-1) }
  }
  const picture = (d) => Array.from({ length: d.pageCount() }, (_, page) => d.renderPageSvg(page))
  const different = (a, b) => Array.from({ length: Math.max(a.length, b.length) }, (_, i) => a[i] !== b[i]).filter(Boolean).length
  const reason = (error) => String(error?.message ?? error).slice(0, 160)
  /** Edits that the engine refuses. Each one counts, and the first reason stays. */
  const refused = { count: 0, first: undefined }
  const attempt = (act) => {
    try { return act() } catch (error) {
      if (error instanceof WebAssembly.RuntimeError) throw error // the engine has stopped
      refused.count++
      refused.first ??= reason(error)
    }
  }
  const takeRefused = () => {
    const { count, first } = refused
    refused.count = 0
    refused.first = undefined
    return count ? { count, first } : undefined
  }
  const oneByOne = (d, list, act) => {
    const times = []
    const stop = now() + limit
    for (const [i, x] of list.entries()) {
      const from = now()
      if (from > stop) break
      attempt(() => act(d, x, i))
      d.pageCount()
      times.push(now() - from)
    }
    return times
  }
  const inOneBatch = (d, list, act) => {
    const from = now()
    d.beginBatch()
    list.forEach((x, i) => attempt(() => act(d, x, i)))
    d.endBatch()
    d.pageCount()
    return now() - from
  }
  // The steps of one person. A step gets the document, the person and `move`, which makes the edit and moves the places after it.
  const image = Uint8Array.from(atob(picture64), (c) => c.charCodeAt(0))
  const middle = places.word.filter((x) => x.sec === places.word[places.word.length >> 1].sec)
  const from = middle[Math.floor(middle.length / 2)]
  const until = middle.filter((x) => x.page < from.page + 3 && x.para > from.para).at(-1)
  const edits = {
    letter: (d, x, move) => { move(x.para, () => insert(d, { ...x, path: undefined }, '가')); x.offset += 1 },
    erase: (d, x, move) => { x.offset -= 1; move(x.para, () => d.deleteText(x.sec, x.para, x.offset, 1)) },
    bold: (d, x) => d.applyCharFormat(x.sec, x.para, x.offset - 1, x.offset + 1, '{"bold":true}'),
    // Each person uses another format, and the first one is italic.
    format: (d, x) => d.applyCharFormat(x.sec, x.para, x.offset - 1, x.offset + 1, formats[(x.person + 1) % formats.length]),
    split: (d, x, move) => move(x.para, () => d.splitParagraph(x.sec, x.para, x.offset)),
    join: (d, x, move) => move(x.para, () => d.mergeParagraph(x.sec, x.para + 1)),
    table: (d, x, move) => {
      const made = JSON.parse(move(x.para, () => d.createTable(x.sec, x.para, x.offset, 8, 4)))
      x.table = { sec: x.sec, para: made.paraIdx, control: made.controlIdx ?? 0 }
    },
    cell: (d, x) => d.insertTextInCell(x.sec, x.table.para, x.table.control, 5, 0, 0, '가'),
    row: (d, x) => d.insertTableRow(x.sec, x.table.para, x.table.control, 3, true),
    dropTable: (d, x, move) => { move(x.table.para, () => d.deleteTableControl(x.sec, x.table.para, x.table.control)); x.table = undefined },
    picture: (d, x, move) => {
      const made = JSON.parse(move(x.para, () => d.insertPicture(x.sec, x.para, x.offset, '', image, 14000, 9000, 700, 450, 'jpg', '')))
      x.picture = { sec: x.sec, para: made.paraIdx, control: made.controlIdx ?? 0 }
    },
    dropPicture: (d, x, move) => {
      move(x.picture.para, () => d.deletePictureControl(x.sec, x.picture.para, x.picture.control))
      x.picture = undefined
    },
    copy: (d) => d.copySelection(d.source.sec, d.source.para, 0, d.source.end, d.getParagraphLength(d.source.sec, d.source.end)),
    paste: (d, x, move) => {
      const end = JSON.parse(move(x.para, () => d.pasteInternal(x.sec, x.para, x.offset)))
      x.pasted = { sec: x.sec, para: end.paraIdx, offset: end.charOffset, objects: end.objectsAfter }
    },
    dropPages: (d, x, move) => {
      const { para, offset, objects } = x.pasted
      move(x.para, () => (d.deletePastedRange
        ? d.deletePastedRange(x.sec, x.para, x.offset, para, offset, objects)
        : d.deleteRange(x.sec, x.para, x.offset, para, offset)))
      x.pasted = undefined
    },
  }
  const plan = ['letter', 'letter', 'letter', 'erase', 'bold', 'format', 'split', 'table', 'cell', 'cell', 'row', 'letter', 'picture', 'letter',
    'dropPicture', 'copy', 'paste', 'letter', 'dropPages', 'dropTable', 'join', 'letter']
  /** All people do all steps in turns. Returns the times for each step. */
  const mixed = (count, inBatch) => {
    const d = open()
    const own = evenly(places.word, count).map((x, person) => ({ ...x, person }))
    // Nobody works in the pages that are copied: then each paste has the same content.
    d.source = { sec: from.sec, para: from.para, end: until.para }
    const mover = (x) => (after, act) => {
      const before = d.getParagraphCount(x.sec)
      const answer = act()
      const more = d.getParagraphCount(x.sec) - before
      for (const other of [...own, ...own.flatMap((one) => [one.table, one.picture, one.pasted]), d.source]) {
        if (!other || other.sec !== x.sec) continue
        if (other.para > after) other.para += more
        if (other.end > after) other.end += more
      }
      return answer
    }
    const times = {}
    const refused = {}
    const stop = now() + limit * 10 // all steps count, so this limit is only for an engine that hangs
    const start = now()
    if (inBatch) d.beginBatch()
    for (const step of plan) {
      for (const x of own) {
        const from = now()
        if (from > stop && !inBatch) continue
        try {
          edits[step](d, x, mover(x))
          if (!inBatch) d.pageCount()
          ;(times[step] ??= []).push(now() - from)
        } catch (error) {
          if (error instanceof WebAssembly.RuntimeError) throw error
          ;(refused[step] ??= []).push(reason(error))
        }
      }
    }
    if (inBatch) d.endBatch()
    const pageCount = d.pageCount()
    const total = now() - start
    return { d, times, total, pageCount, refused }
  }
  /** What a program for agents and groups needs, tried on the document. */
  const limits = (open, words, insert, reason) => {
    const answer = {}
    const [x, y] = evenly(words, 2)
    const length = (d, at) => d.getParagraphLength(at.sec, at.para)
    const test = (name, act) => { try { answer[name] = act() } catch (error) { answer[name] = `failed: ${reason(error)}` } }
    test('A batch with a wrong edit is taken back as a whole', () => {
      const d = open()
      const before = length(d, x)
      d.beginBatch()
      insert(d, x, '가')
      let wrong = 'the engine accepts the wrong edit'
      try { d.insertText(x.sec, 99999999, 0, '가') } catch { wrong = '' }
      d.endBatch()
      const kept = length(d, x) !== before
      d.free()
      return wrong || (kept ? 'not supported: the edits before the wrong one stay' : 'yes')
    })
    test('A page can be drawn while a batch is open', () => {
      const d = open()
      d.beginBatch()
      insert(d, x, '가나다라마')
      const shown = d.renderPageSvg(x.page).length > 0
      const waits = d.renderPageSvg(x.page)
      d.endBatch()
      const same = waits === d.renderPageSvg(x.page)
      d.free()
      return shown ? (same ? 'yes, with the new text' : 'only the pages from before the batch') : 'no'
    })
    test('Undo of one person keeps the later work of another person', () => {
      const d = open()
      const mark = d.saveSnapshot()
      insert(d, x, '가')
      const before = length(d, y)
      insert(d, y, '나')
      d.restoreSnapshot(mark)
      const lost = length(d, y) === before
      d.free()
      return lost ? 'not supported: a saved state restores the full document, so the later work is lost' : 'yes'
    })
    test('Two different edits of the same place are merged', () => (m.HwpDocument.prototype.applyRemoteEdit || m.HwpDocument.prototype.mergeEdits
      ? 'yes' : 'not supported: the engine has no function for it, the caller must put the edits in an order'))
    return answer
  }
  // The first document also warms the compiler, so it does not count.
  const warm = open()
  if (places.word.length) oneByOne(warm, evenly(places.word, 20), edit.word)
  warm.free()

  const result = { pages, places: { word: places.word.length, cell: places.cell.length }, agent: {}, people: {}, checks: {} }
  for (const kind of ['word', 'cell', 'bold', 'format']) {
    if (!places[kind].length) continue
    for (const count of counts) {
      const list = evenly(places[kind], count)
      const row = result.agent[`${kind} ${count}`] = {}
      try {
        const a = open()
        Object.assign(row, summary(oneByOne(a, list, edit[kind])))
        row.refused = takeRefused()
        const b = open()
        row.batch = inOneBatch(b, list, edit[kind])
        row.batchRefused = takeRefused()
        // The saved file must open again with the same pages.
        const saved = new m.HwpDocument(b.exportHwp())
        row.saved = [b.pageCount(), saved.pageCount()]
        saved.free()
        if (row.done === count && count === counts[0]) result.checks[kind] = { pages: b.pageCount(), different: different(picture(a), picture(b)) }
        a.free()
        b.free()
      } catch (error) {
        row.failed = reason(error)
        if (error instanceof WebAssembly.RuntimeError) return { ...result, stopped: `${kind} ${count}: ${row.failed}`, memory: exports.memory.buffer.byteLength }
      }
    }
  }
  /** Does one case. An error of the case stays in the result, and a stop of the engine ends the measurement. */
  const guarded = (group, key, act) => {
    try { result[group][key] = act() } catch (error) {
      result[group][key] = { failed: reason(error) }
      if (error instanceof WebAssembly.RuntimeError) result.stopped = `${group} ${key}: ${reason(error)}`
    }
    return !result.stopped
  }
  const end = () => ({ ...result, memory: exports.memory.buffer.byteLength })
  if (places.word.length) {
    for (const count of people) {
      const fine = guarded('people', count, () => {
        const own = evenly(places.word, count).map((x) => ({ ...x }))
        const letters = Array.from({ length: Math.max(100, count * 5) }, (_, i) => own[i % count])
        const type = (d, x) => { insert(d, x, '가'); x.offset += 1 }
        const a = open()
        const single = summary(oneByOne(a, letters, type))
        const b = open()
        own.forEach((x, i) => { x.offset = evenly(places.word, count)[i].offset })
        const turns = []
        for (let turn = 0; turn < 10; turn++) turns.push(inOneBatch(b, own, type))
        a.free()
        b.free()
        return { ...single, refused: takeRefused(), batch: summary(turns).median }
      })
      if (!fine) return end()
    }
  }
  if (until) {
    result.mixed = {}
    result.source = { from: from.page + 1, to: until.page + 1, paragraphs: until.para - from.para + 1 }
    for (const count of people) {
      const fine = guarded('mixed', count, () => {
        const single = mixed(count, false)
        const batch = mixed(count, true)
        const all = Object.values(single.times).flat()
        if (count === people[0]) result.checks.mixed = { pages: batch.pageCount, different: different(picture(single.d), picture(batch.d)) }
        single.d.free()
        batch.d.free()
        return { batch: batch.total, pages: [single.pageCount, batch.pageCount], refused: [single.refused, batch.refused],
          steps: { ...Object.fromEntries(Object.entries(single.times).map(([step, list]) => [step, summary(list)])), all: summary(all) } }
      })
      if (!fine) return end()
    }
  }
  result.limits = limits(open, places.word, insert, reason)
  result.memory = exports.memory.buffer.byteLength
  return result
}

const documents = documentsOf(DOCUMENTS, group, only)
const picture64 = fs.readFileSync(path.join(ROOT, PICTURE)).toString('base64')
const formats = Object.values(FORMATS).map((format) => JSON.stringify(format))
for (const one of documents) one.bytes = new Uint8Array(fs.readFileSync(path.join(ROOT, one.file)))
let run = async (p, d, turn) => measure({
  // The number makes a new instance of the package, with its own memory.
  url: `${pathToFileURL(path.join(packages[p].folder, 'rhwp.js'))}?${turn}-${d}`,
  wasm: fs.readFileSync(path.join(packages[p].folder, 'rhwp_bg.wasm')), bytes: documents[d].bytes, picture64, formats, counts, people, limit,
})
let close = () => {}
if (browserMode) {
  const browser = await startBrowser(packages, documents)
  run = (p, d) => browser.run(measure, p, d, { picture64, formats, counts, people, limit })
  close = browser.close
}

const before = load()
const results = documents.map(() => packages.map(() => []))
for (let turn = 0; turn < rounds; turn++) {
  for (const d of documents.keys()) {
    const order = [...packages.keys()]
    if (turn % 2) order.reverse()
    for (const p of order) results[d][p].push(await run(p, d, turn))
  }
}
await close()

const on = computer()
/** The median, or "failed" if a round has no value. */
const get = (d, p, group, key, value) => {
  const values = results[d][p].map((one) => one[group]?.[key]?.[value])
  return values.some((x) => x === undefined) ? undefined : median(values)
}
const time = (value) => (value === undefined ? '**failed**' : show(value))
console.log(`${rounds} rounds, ${browserMode ? 'Chromium' : 'Node.js'}, ${on.processor}, ${on.threads} threads, load ${before} to ${load()}. All times are medians in ms.`)
for (const [d, one] of documents.entries()) {
  const base = results[d][0][0]
  console.log(`\n## ${one.title}, ${base.pages} pages, ${base.places.word} places in plain text and ${base.places.cell} in cells`)
  const table = (group, title, name) => {
    console.log(`\n| ${title} | | One by one: an edit | 95 % are below | Longest | Edits done | All in one batch |\n| --- | --- |${' ---: |'.repeat(5)}`)
    for (const key of Object.keys(base[group])) {
      for (const [p, pack] of packages.entries()) {
        const value = (what) => get(d, p, group, key, what)
        console.log(`| ${name(key)} | ${pack.name} | ${time(value('median'))} | ${time(value('p95'))} | ${time(value('longest'))} | ${(value('done') ?? 0).toLocaleString('en-US')} | ${time(value('batch'))} |`)
      }
    }
  }
  table('agent', 'An agent', (key) => `${Number(key.split(' ')[1]).toLocaleString('en-US')} × ${KINDS[key.split(' ')[0]]}`)
  table('people', 'People who type', (key) => key)
  if (base.mixed) {
    console.log(`\n### Mixed work of several people in turns\n\nThe median and the longest time of a step, with all pages correct. The copied pages are ${base.source.from} to ${base.source.to}.\n`)
    console.log(`| Step | | ${people.map((n) => `${n} ${n === 1 ? 'person' : 'people'}`).join(' | ')} |\n| --- | --- |${' ---: |'.repeat(people.length)}`)
    const cell = (p, count, step, what) => {
      const values = results[d][p].map((one) => one.mixed?.[count]?.steps?.[step]?.[what]).filter((x) => x !== undefined)
      return values.length ? show(median(values)) : undefined
    }
    for (const [step, title] of Object.entries(MIXED)) {
      for (const [p, pack] of packages.entries()) {
        console.log(`| ${title} | ${pack.name} | ${people.map((n) => (cell(p, n, step, 'median') ? `${cell(p, n, step, 'median')} (${cell(p, n, step, 'longest')})` : '**failed**')).join(' | ')} |`)
      }
    }
    for (const [p, pack] of packages.entries()) {
      const total = (n, take) => {
        const values = results[d][p].map((one) => (one.mixed?.[n]?.steps ? take(one.mixed[n]) : undefined))
        return time(values.includes(undefined) ? undefined : median(values))
      }
      console.log(`| All steps, total | ${pack.name} | ${people.map((n) => total(n, (x) => x.steps.all.total)).join(' | ')} |`)
      console.log(`| All steps, in one batch | ${pack.name} | ${people.map((n) => total(n, (x) => x.batch)).join(' | ')} |`)
      for (const n of people) {
        const one = results[d][p].at(-1).mixed?.[n]
        if (!one || one.failed) console.log(`\n**${pack.name}, mixed work of ${n}:** failed. ${one?.failed ?? 'It did not run.'}`)
      }
      const refused = people.flatMap((n) => (results[d][p].at(-1).mixed?.[n]?.refused ?? []).flatMap((one, i) =>
        Object.entries(one).map(([step, list]) => `${n} people, ${i ? 'batch' : 'single'}: ${step} ${list.length} × ${list[0]}`)))
      if (refused.length) console.log(`\n${pack.name} refused:\n${refused.join('\n')}\n`)
      const counted = people.map((n) => results[d][p].at(-1).mixed?.[n]?.pages).filter((x) => x && x[0] !== x[1])
      if (counted.length) console.log(`\n${pack.name}: another number of pages with a batch: ${counted.map((x) => x.join(' and ')).join(', ')}\n`)
    }
  }
  for (const [p, pack] of packages.entries()) {
    const last = results[d][p].at(-1)
    const checks = Object.entries(last.checks).map(([kind, c]) => `${KINDS[kind] ?? 'Mixed work'}: ${c.different} of ${c.pages}`)
    for (const [key, row] of Object.entries(last.agent)) {
      const [kind, count] = key.split(' ')
      const say = (text) => console.log(`\n**${pack.name}, ${count} × ${KINDS[kind]}:** ${text}`)
      if (row.failed) say(`failed. ${row.failed}`)
      if (row.refused) say(`${row.refused.count} single edits failed. The first reason: ${row.refused.first}`)
      if (row.batchRefused) say(`${row.batchRefused.count} edits of the batch failed. The first reason: ${row.batchRefused.first}`)
      if (row.saved && row.saved[0] !== row.saved[1]) say(`failed after saving. ${row.saved[0]} pages before, ${row.saved[1]} after it was opened again.`)
    }
    if (last.stopped) console.log(`\n**${pack.name}: the engine stopped, and the cases after it did not run.** ${last.stopped}`)
    if (last.limits) console.log(`\n| What ${pack.name} can do | |\n| --- | --- |\n${Object.entries(last.limits).map(([what, text]) => `| ${what} | ${text} |`).join('\n')}`)
    console.log(`\n${pack.name}: memory ${Math.round(last.memory / 2 ** 20)} MB. Pages that differ between single edits and a batch: ${checks.join(', ')}`)
  }
}
if (out) fs.writeFileSync(out, JSON.stringify({ rounds, browserMode, computer: on, documents: documents.map(({ bytes, ...rest }) => rest), packages: packages.map(({ name }) => ({ name })), results }, null, 1))
