// Many edits: the work of an agent, and of several people who edit one document at the same time.
//
// Agent: N edits at places that lie evenly in the document. "In one batch" has correct pages at the end. 100 single edits have
// correct pages after each edit. An edit is a word in plain text, a word in a table cell, bold letters, or the next format of `formats.mjs`.
// People: each person has a place in plain text, and all places lie evenly in the document. They type one letter in turns, and
// all pages are correct after each letter. "In one batch" applies one letter of each person and then makes the pages once.
// Mixed work: each person does the steps of PLAN, also in turns. They write and delete text, make and delete a table and a
// picture, and they paste three pages of the same document with their tables. An agent does the same steps in one batch.
// The first round of a full run also does the checks. The pages of the single edits and of the batch must be the same, and a saved file must
// open with the same number of pages. A case that does not work stays in the tables as "failed".
import { DOCUMENTS, evenly, median, now, places, reason, start, time } from '../engine.mjs'
import { FORMATS } from './formats.mjs'

export const where = 'node'
export const documents = [DOCUMENTS.exam, DOCUMENTS.analysis, DOCUMENTS.waste]
export const picture = 'samples/images/san-serif.jpg'
export const KINDS = { word: 'a word in plain text', cell: 'a word in a table cell', bold: 'bold letters', format: 'formats of all types' }
export const COUNTS = [100, 1000, 10000]
export const PEOPLE = [1, 2, 5, 20]
export const STEPS = {
  letter: 'Type a letter', erase: 'Delete a letter', bold: 'Bold letters', format: 'Italic, size, font and others', split: 'A new paragraph', join: 'Join two paragraphs',
  table: 'Make a table, 8 × 4', cell: 'A letter in the new table', row: 'Add a row', dropTable: 'Delete the table', picture: 'Put in a picture',
  dropPicture: 'Delete the picture', copy: 'Copy three pages', paste: 'Paste three pages', dropPages: 'Delete the three pages',
}
const PLAN = ['letter', 'letter', 'letter', 'erase', 'bold', 'format', 'split', 'table', 'cell', 'cell', 'row', 'letter', 'picture', 'letter',
  'dropPicture', 'copy', 'paste', 'letter', 'dropPages', 'dropTable', 'join', 'letter']
/** The first count is also the number of single edits. */
const [SINGLE] = COUNTS
/** An engine that hangs stops here. */
const LIMIT = 30000

export const many = (count) => Number(count).toLocaleString('en-US')
export const persons = (count) => (Number(count) === 1 ? '1 person' : `${count} people`)
export const values = ({ agent, people, mixed = {} }) => [
  ...Object.entries(KINDS).flatMap(([kind, name]) => [
    [`${name}: one edit`, agent[`${kind} ${SINGLE}`]?.median],
    [`${name}: the slowest edit`, agent[`${kind} ${SINGLE}`]?.longest],
    ...COUNTS.map((count) => [`${name}: ${many(count)} in one batch`, agent[`${kind} ${count}`]?.batch])]),
  ...PEOPLE.map((count) => [`${persons(count)}: one letter of each in one batch`, people[count]?.batch]),
  ...PEOPLE.flatMap((count) => [
    [`${persons(count)}: all steps`, mixed[count]?.steps?.all.total],
    [`${persons(count)}: the slowest step`, mixed[count]?.steps?.all.longest],
    [`${persons(count)}: all steps in one batch`, mixed[count]?.batch]]),
]

/** What does not work, as [case, what happens]. The first round knows it. */
export function problems(round) {
  const found = []
  const add = (name, wrong) => wrong && found.push([name, wrong])
  for (const [key, one] of Object.entries(round.agent)) {
    const [kind, count] = key.split(' ')
    const name = `${many(count)} × ${KINDS[kind]}`
    add(name, one.failed && 'the engine gives an error')
    add(`${name}, edits that the engine refused`, (one.batchRefused ?? one.refused)?.count)
    add(`${name}, saved and opened again`, one.saved && one.saved[0] !== one.saved[1] && one.saved.join(' pages become '))
  }
  for (const [count, one] of Object.entries(round.mixed ?? {})) {
    const name = `mixed work of ${persons(count)}`
    add(name, one.failed && 'the engine gives an error')
    add(`${name}, steps that the engine refused`, (one.refused ?? []).flatMap((part) => Object.values(part)).reduce((sum, list) => sum + list.length, 0))
    add(`${name}, single steps against one batch`, one.pages && one.pages[0] !== one.pages[1] && `${one.pages.join(' and ')} pages`)
  }
  for (const kind of [...Object.keys(KINDS), 'mixed']) {
    const check = round.checks?.[kind]
    add(`${KINDS[kind] ?? 'mixed work'}, pages that a batch makes different`, check?.different > 0 && `${check.different} of ${check.pages}`)
  }
  add('the engine stopped', round.stopped)
  return found
}

const insert = (d, x, text) => (x.path
  ? d.insertTextInCell(x.sec, x.para, x.path.controlIndex, x.path.cellIndex, x.path.cellParaIndex, x.offset, text)
  : d.insertText(x.sec, x.para, x.offset, text))
const formats = Object.values(FORMATS).map((format) => JSON.stringify(format))
const EDIT = {
  word: (d, x) => insert(d, x, '수정 '),
  cell: (d, x) => insert(d, x, '수정 '),
  bold: (d, x, i) => d.applyCharFormat(x.sec, x.para, x.offset - 1, x.offset + 2, JSON.stringify({ bold: i % 2 === 0 })),
  format: (d, x, i) => d.applyCharFormat(x.sec, x.para, x.offset - 1, x.offset + 2, formats[i % formats.length]),
}
/** An equation in the line counts as one place for a split and a new table, but not for the text. So the paragraph can end before the place. */
const toEnd = (d, x) => { x.offset = Math.min(x.offset, d.getParagraphLength(x.sec, x.para)) }
/** The steps of one person. A step gets the document, the person and `move`, which makes the edit and moves the places after it. */
const step = {
  letter: (d, x, move) => { move(x.para, () => insert(d, { ...x, path: undefined }, '가')); x.offset += 1 },
  erase: (d, x, move) => { x.offset -= 1; move(x.para, () => d.deleteText(x.sec, x.para, x.offset, 1)) },
  bold: (d, x) => d.applyCharFormat(x.sec, x.para, x.offset - 1, x.offset + 1, '{"bold":true}'),
  // Each person uses another format, and the first one is italic.
  format: (d, x) => d.applyCharFormat(x.sec, x.para, x.offset - 1, x.offset + 1, formats[(x.person + 1) % formats.length]),
  split: (d, x, move) => { move(x.para, () => d.splitParagraph(x.sec, x.para, x.offset)); toEnd(d, x) },
  join: (d, x, move) => move(x.para, () => d.mergeParagraph(x.sec, x.para + 1)),
  table: (d, x, move) => {
    const made = JSON.parse(move(x.para, () => d.createTable(x.sec, x.para, x.offset, 8, 4)))
    x.table = { sec: x.sec, para: made.paraIdx, control: made.controlIdx ?? 0 }
    toEnd(d, x)
  },
  cell: (d, x) => d.insertTextInCell(x.sec, x.table.para, x.table.control, 5, 0, 0, '가'),
  row: (d, x) => d.insertTableRow(x.sec, x.table.para, x.table.control, 3, true),
  dropTable: (d, x, move) => { move(x.table.para, () => d.deleteTableControl(x.sec, x.table.para, x.table.control)); x.table = undefined },
  picture: (d, x, move, { image }) => {
    const made = JSON.parse(move(x.para, () => d.insertPicture(x.sec, x.para, x.offset, '', image, 14000, 9000, 700, 450, 'jpg', '')))
    x.picture = { sec: x.sec, para: made.paraIdx, control: made.controlIdx ?? 0 }
  },
  dropPicture: (d, x, move) => { move(x.picture.para, () => d.deletePictureControl(x.sec, x.picture.para, x.picture.control)); x.picture = undefined },
  copy: (d, x, move, { source }) => d.copySelection(source.sec, source.para, 0, source.end, d.getParagraphLength(source.sec, source.end)),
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
const summary = (times) => {
  const sorted = [...times].sort((a, b) => a - b)
  const part = (share) => sorted[Math.min(sorted.length - 1, Math.floor(sorted.length * share))]
  return { done: times.length, total: times.reduce((a, b) => a + b, 0), median: part(0.5), p95: part(0.95), longest: sorted.at(-1) }
}
/** The number of pages that look different. */
const different = (a, b) => {
  const draw = (d, page) => (page < d.pageCount() ? d.renderPageSvg(page) : undefined)
  return Array.from({ length: Math.max(a.pageCount(), b.pageCount()) }, (_, page) => draw(a, page) !== draw(b, page)).filter(Boolean).length
}

export async function round({ quick, checks, image, ...program }) {
  const [counts, groups] = [COUNTS, PEOPLE].map((all) => (quick ? all.slice(0, 2) : all))
  const { m, open, memory } = await start(program)
  const warm = open() // the first document also warms the compiler, so it does not count
  const result = { pages: warm.pageCount(), agent: {}, people: {}, checks: {} }
  const { text, cell } = places(warm, 4)
  const at = { word: text, cell, bold: text, format: text }
  result.places = { word: text.length, cell: cell.length }

  /** Edits that the engine refuses. Each one counts, and the first reason stays. */
  let refused
  const attempt = (act) => {
    try { act() } catch (error) {
      if (error instanceof WebAssembly.RuntimeError) throw error // the engine has stopped
      refused ??= { count: 0, first: reason(error) }
      refused.count++
    }
  }
  const takeRefused = () => { const taken = refused; refused = undefined; return taken }
  const oneByOne = (d, list, act) => {
    const times = []
    const stop = now() + LIMIT
    for (const [i, x] of list.entries()) {
      if (now() > stop) break
      times.push(time(() => { attempt(() => act(d, x, i)); d.pageCount() }))
    }
    return times
  }
  const inOneBatch = (d, list, act) => time(() => {
    d.beginBatch()
    list.forEach((x, i) => attempt(() => act(d, x, i)))
    d.endBatch()
    d.pageCount()
  })
  /** Does one case. An error of the case stays in the result. A stop of the engine ends the round. */
  const guarded = (group, key, act) => {
    const into = (result[group] ??= {})
    try { into[key] = act() } catch (error) {
      into[key] = { failed: reason(error) }
      if (error instanceof WebAssembly.RuntimeError) { result.stopped = `${group} ${key}: ${reason(error)}`; throw error }
    }
  }
  const agent = (kind, count) => {
    const list = evenly(at[kind], count)
    const row = {}
    const b = open()
    row.batch = inOneBatch(b, list, EDIT[kind])
    row.batchRefused = takeRefused()
    if (count === SINGLE) {
      const a = open()
      Object.assign(row, summary(oneByOne(a, list, EDIT[kind])))
      row.refused = takeRefused()
      if (checks && row.done === count) result.checks[kind] = { pages: b.pageCount(), different: different(a, b) }
      a.free()
    }
    if (checks) {
      const saved = new m.HwpDocument(b.exportHwp())
      row.saved = [b.pageCount(), saved.pageCount()]
      saved.free()
    }
    b.free()
    return row
  }
  const typing = (count) => {
    const own = () => evenly(text, count).map((x) => ({ ...x }))
    const type = (d, x) => { insert(d, x, '가'); x.offset += 1 }
    const a = open()
    const one = own()
    const single = summary(oneByOne(a, Array.from({ length: Math.max(100, count * 5) }, (_, i) => one[i % count]), type))
    a.free()
    const b = open()
    const all = own()
    const batch = median(Array.from({ length: 10 }, () => inOneBatch(b, all, type)))
    b.free()
    return { ...single, refused: takeRefused(), batch }
  }

  // The pages that each person copies: three pages from the middle on.
  const inSection = text.filter((x) => x.sec === text[text.length >> 1]?.sec)
  const from = inSection[inSection.length >> 1]
  const until = inSection.findLast((x) => x.page < from.page + 3 && x.para > from.para)
  /** All people do all steps in turns, or one agent does them in one batch. */
  const work = (count, inBatch) => {
    const d = open()
    const own = evenly(text, count).map((x, person) => ({ ...x, person }))
    // Nobody works in the pages that are copied: then each paste has the same content.
    const source = { sec: from.sec, para: from.para, end: until.para }
    const mover = (x) => (after, act) => {
      const before = d.getParagraphCount(x.sec)
      const answer = act()
      const more = d.getParagraphCount(x.sec) - before
      for (const other of [...own, ...own.flatMap((one) => [one.table, one.picture, one.pasted]), source]) {
        if (other?.sec !== x.sec) continue
        if (other.para > after) other.para += more
        if (other.end > after) other.end += more
      }
      return answer
    }
    const times = {}
    const wrong = {}
    const all = () => {
      for (const name of PLAN) {
        for (const x of own) {
          try {
            const ms = time(() => { step[name](d, x, mover(x), { image, source }); if (!inBatch) d.pageCount() })
            ;(times[name] ??= []).push(ms)
          } catch (error) {
            if (error instanceof WebAssembly.RuntimeError) throw error
            ;(wrong[name] ??= []).push(reason(error))
          }
        }
      }
    }
    const total = time(() => { if (inBatch) d.beginBatch(); all(); if (inBatch) d.endBatch(); d.pageCount() })
    return { d, times, total, wrong }
  }
  const mixed = (count) => {
    const single = work(count, false)
    const batch = work(count, true)
    if (checks && count === PEOPLE[0]) result.checks.mixed = { pages: batch.d.pageCount(), different: different(single.d, batch.d) }
    const row = { batch: batch.total, pages: [single.d.pageCount(), batch.d.pageCount()], refused: [single.wrong, batch.wrong],
      steps: { ...Object.fromEntries(Object.entries(single.times).map(([name, list]) => [name, summary(list)])), all: summary(Object.values(single.times).flat()) } }
    single.d.free()
    batch.d.free()
    return row
  }

  try {
    if (text.length) oneByOne(warm, evenly(text, 20), EDIT.word)
    warm.free()
    for (const kind of Object.keys(KINDS)) if (at[kind].length) for (const count of counts) guarded('agent', `${kind} ${count}`, () => agent(kind, count))
    if (text.length) for (const count of groups) guarded('people', count, () => typing(count))
    if (until) {
      result.source = { from: from.page + 1, to: until.page + 1, paragraphs: until.para - from.para + 1 }
      for (const count of groups) guarded('mixed', count, () => mixed(count))
    }
    if (checks && text.length > 1) result.limits = limits(m, open, text)
  } catch (error) { if (!result.stopped) throw error }
  return { ...result, memory: memory() }
}

/** What a program for agents and groups needs, tried on the document. */
function limits(m, open, text) {
  const [x, y] = evenly(text, 2)
  const length = (d, place) => d.getParagraphLength(place.sec, place.para)
  const tests = {
    'A batch with a wrong edit is taken back as a whole': (d) => {
      const before = length(d, x)
      d.beginBatch()
      insert(d, x, '가')
      let wrong = 'the engine accepts the wrong edit'
      try { d.insertText(x.sec, 99999999, 0, '가') } catch { wrong = '' }
      d.endBatch()
      return wrong || (length(d, x) === before ? 'yes' : 'not supported: the edits before the wrong one stay')
    },
    'A page can be drawn while a batch is open': (d) => {
      d.beginBatch()
      insert(d, x, '가나다라마')
      const shown = d.renderPageSvg(x.page)
      const again = d.renderPageSvg(x.page)
      d.endBatch()
      return !shown.length ? 'no' : again === d.renderPageSvg(x.page) ? 'yes, with the new text' : 'only the pages from before the batch'
    },
    'Undo of one person keeps the later work of another person': (d) => {
      const mark = d.saveSnapshot()
      insert(d, x, '가')
      const before = length(d, y)
      insert(d, y, '나')
      d.restoreSnapshot(mark)
      return length(d, y) === before ? 'not supported: a saved state restores the full document, so the later work is lost' : 'yes'
    },
    'Two different edits of the same place are merged': () => (m.HwpDocument.prototype.applyRemoteEdit || m.HwpDocument.prototype.mergeEdits
      ? 'yes' : 'not supported: the engine has no function for it, the caller must put the edits in an order'),
  }
  return Object.fromEntries(Object.entries(tests).map(([name, test]) => {
    const d = open()
    try { return [name, test(d)] } catch (error) { return [name, `failed: ${reason(error)}`] } finally { d.free() }
  }))
}
