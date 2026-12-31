#!/usr/bin/env node
// Writes the tables of docs/BENCHMARKS.md and README.md from the saved results. Never change such a table by hand.
//
//   node measure/report.mjs            # after a new result in measure/results
//   node measure/report.mjs --check    # stops with an error if a table does not show the saved results
//
// A table stands between the lines `<!-- table NAME -->` and `<!-- end -->`. The names are the keys of `tables` below.
import fs from 'node:fs'
import path from 'node:path'
import { ROOT, median, show } from './browser.mjs'
import { BATCH, FIRST, FORMATS } from './formats.mjs'

const read = (name) => {
  const file = path.join(ROOT, 'measure/results', name)
  return fs.existsSync(file) ? JSON.parse(fs.readFileSync(file, 'utf8')) : undefined
}
const FAILED = '**failed**'
const time = (value) => (value === undefined ? FAILED : value === null ? '–' : show(value))
/** The median of all rounds. One round without a value makes the case a failed one. */
const middle = (list) => (!list.length || list.includes(undefined) ? undefined : median(list))
const table = (head, rows) => [`| ${head.join(' | ')} |`, `| --- |${' ---: |'.repeat(head.length - 1)}`, ...rows.map((row) => `| ${row.join(' | ')} |`)].join('\n')
/** Both values in one cell, with the faster one in bold when the difference is more than 5 %. */
const pair = (values) => {
  if (values.includes(undefined)) return values.map(time).join(' → ')
  const [a, b] = values
  return `${show(a)} → ${b < a * 0.95 ? `**${show(b)}**` : show(b)}`
}
const pages = (count) => `${count} pages`

const speed = read('speed.json')
const batch = read('batch.json')
const program = read('program.json')
const formats = read('formats.json')
const hancom = read('hancom-mac.json')
export const tables = {}

if (program) {
  const steps = { open: 'Open the document', letter: 'A letter', return: 'A new paragraph', 'undo a return': 'Undo the new paragraph', bold: 'Bold, 3 letters',
    'paste about two pages': 'Paste about two pages', 'undo the paste': 'Undo the paste', 'letter in a cell': 'A letter in a table', 'bold in a cell': 'Bold in a table, 3 letters', 'underline in a cell': 'Underline in a table, 3 letters',
    'larger letters in a cell': 'Larger letters in a table, 3 letters', 'new row': 'A new row', 'delete the row': 'Delete the row', 'new table': 'A new table, 8 × 4',
    'undo the new table': 'Undo the new table', save: 'Save as HWP', hwpx: 'Save as HWPX', draw: 'Draw all pages as SVG' }
  for (const [d, one] of program.documents.entries()) {
    const { place } = program.results[d][0][0]
    tables[`program-${one.name}`] = table([`${one.title}, ${pages(place.of)}`, ...program.packages.map((p) => p.name), 'HWP for Mac'],
      Object.entries(steps).filter(([key]) => program.results[d][0][0][key] !== null).map(([key, name]) => [name, ...program.results[d].map((rounds) => time(middle(rounds.map((x) => x[key])))),
        hancom.documents[one.file][key] ? show(median(hancom.documents[one.file][key])) : '–']))
  }
}
if (program) {
  // The middle of the rounds for each page, because the two versions can have other pages.
  const spread = (rounds) => {
    const pages = {}
    for (const round of rounds) for (const [page, ms] of round.letters) (pages[page] ??= []).push(ms)
    const list = Object.values(pages).map((times) => median(times)).sort((a, b) => a - b)
    return { median: median(list), slow: list[Math.floor(list.length * 0.9)], most: list.at(-1), slower: list.filter((ms) => ms > 16.7).length, count: list.length }
  }
  const shown = program.documents.flatMap((one, d) => (program.results[d][0][0].letters ? [[one, program.results[d].map(spread), program.results[d][0][0].place.of]] : []))
  tables.letters = table(['A letter on many pages', 'Median', '90 % take less than', 'Slowest', 'Pages with more than 16.7 ms'],
    shown.map(([one, both, count]) => [`${one.title}, ${pages(count)}`, ...['median', 'slow', 'most'].map((key) => pair(both.map((x) => x[key]))), both.map((x) => `${x.slower} of ${x.count}`).join(' → ')]))
}
if (speed) {
  const cases = { open: 'Open the document', first: 'Open it and show page 1', text: 'A letter in plain text, visible', textAll: 'A letter in plain text, with all pages',
    table: 'A letter in a long table, visible', tableAll: 'A letter in a long table, with all pages', nested: 'A letter in a table in a table, visible',
    nestedAll: 'A letter in a table in a table, with all pages', row: 'A new row in a table', whole: 'Paint a page', part: 'Paint one line of a page' }
  tables.speed = table(['ms', ...speed.documents.map((one) => `${one.title}, ${pages(one.spots.pages)}`)], Object.entries(cases).map(([key, name]) =>
    [name, ...speed.times.map((of) => (of[0][key] ? pair(of.map((x) => middle(x[key] ?? []))) : '–'))]))
}
if (formats) {
  for (const [d, one] of formats.documents.entries()) {
    const value = (where, name) => pair(formats.results[d].map((rounds) => middle(rounds.map((x) => x[where]?.[name]))))
    const theirs = hancom.documents[one.file]
    const program = (name) => { const list = theirs[name === 'Bold' ? 'bold' : name]; return list ? show(median(list)) : '–' }
    tables[`formats-${one.name}`] = table([`${one.title}, ${pages(formats.results[d][0][0].pages)}`, 'In plain text', 'In a table cell', ...(theirs ? ['HWP for Mac, in plain text'] : [])],
      [FIRST, ...Object.keys(FORMATS), BATCH].map((name) => [name, value('text', name), value('cell', name), ...(theirs ? [program(name)] : [])]))
  }
}
if (batch) {
  const kinds = { word: 'a word in plain text', cell: 'a word in a table cell', bold: 'bold letters', format: 'formats of all types' }
  const count = (key) => Number(key).toLocaleString('en-US')
  const all = (d, find) => batch.results[d].map((rounds) => middle(rounds.map(find)))
  for (const [d, one] of batch.documents.entries()) {
    const first = batch.results[d][0][0]
    const title = `${one.title}, ${pages(first.pages)}`
    tables[`agent-${one.name}`] = table([title, 'One edit, all pages correct', 'Slowest edit', 'All edits in one batch', 'For each edit of the batch'],
      Object.keys(first.agent).map((key) => {
        const [kind, many] = key.split(' ')
        const together = all(d, (x) => x.agent[key]?.batch)
        return [`${count(many)} × ${kinds[kind]}`, pair(all(d, (x) => x.agent[key]?.median)), pair(all(d, (x) => x.agent[key]?.longest)), pair(together),
          pair(together.map((x) => x && x / many))]
      }))
    const people = Object.keys(first.people)
    tables[`people-${one.name}`] = table([title, ...people.map((n) => (n === '1' ? '1 person' : `${n} people`))], [
      ['A letter, all pages correct', ...people.map((n) => pair(all(d, (x) => x.people[n]?.median)))],
      ['The slowest letter', ...people.map((n) => pair(all(d, (x) => x.people[n]?.longest)))],
      ['One letter of each person in one batch', ...people.map((n) => pair(all(d, (x) => x.people[n]?.batch)))]])
    const steps = { letter: 'Type a letter', erase: 'Delete a letter', bold: 'Bold letters', format: 'Italic, size, font and others', split: 'A new paragraph', join: 'Join two paragraphs',
      table: 'Make a table, 8 × 4', cell: 'A letter in the new table', row: 'Add a row', dropTable: 'Delete the table', picture: 'Put in a picture',
      dropPicture: 'Delete the picture', copy: 'Copy three pages', paste: 'Paste three pages', dropPages: 'Delete the three pages' }
    const mixed = Object.keys(first.mixed ?? {})
    if (mixed.length) {
      tables[`mixed-${one.name}`] = table([title, ...mixed.map((n) => (n === '1' ? '1 person' : `${n} people`))], [
        // A result from before a step was added does not have it.
        ...Object.entries(steps).filter(([key]) => batch.results[d].flat().some((x) => mixed.some((n) => x.mixed?.[n]?.steps?.[key]))).map(([key, name]) => [name, ...mixed.map((n) => pair(all(d, (x) => x.mixed?.[n]?.steps?.[key]?.median)))]),
        ['The slowest step', ...mixed.map((n) => pair(all(d, (x) => x.mixed?.[n]?.steps?.all.longest)))],
        ['All steps, one after the other', ...mixed.map((n) => pair(all(d, (x) => x.mixed?.[n]?.steps?.all.total)))],
        ['All steps in one batch', ...mixed.map((n) => pair(all(d, (x) => x.mixed?.[n]?.batch)))]])
    }
  }
  // What failed. A row has the document, the case and what happened in each program.
  const problems = []
  for (const [d, one] of batch.documents.entries()) {
    const last = batch.results[d].map((rounds) => rounds.at(-1))
    const add = (name, say) => {
      const text = last.map(say)
      if (text.some(Boolean)) problems.push([`${one.title}: ${name}`, ...text.map((x) => x || 'correct')])
    }
    for (const key of Object.keys(last[0].agent)) {
      const [kind, many] = key.split(' ')
      const name = `${count(many)} × ${kinds[kind]}`
      add(name, (x) => x.agent[key]?.failed && `${FAILED}: the engine gives an error`)
      add(`${name}, edits that the engine refused`, (x) => (x.agent[key]?.refused || x.agent[key]?.batchRefused) && `${FAILED}: ${(x.agent[key].batchRefused ?? x.agent[key].refused).count}`)
      add(`${name}, saved and opened again`, (x) => x.agent[key]?.saved && x.agent[key].saved[0] !== x.agent[key].saved[1]
        && `${FAILED}: ${x.agent[key].saved.join(' pages become ')}`)
    }
    for (const n of Object.keys(last[0].mixed ?? {})) {
      const name = `mixed work of ${n === '1' ? '1 person' : `${n} people`}`
      add(name, (x) => x.mixed?.[n]?.failed && `${FAILED}: the engine gives an error`)
      add(`${name}, steps that the engine refused`, (x) => {
        const sum = (x.mixed?.[n]?.refused ?? []).flatMap((part) => Object.values(part)).reduce((a, b) => a + b.length, 0)
        return sum && `${FAILED}: ${sum}`
      })
      add(`${name}, single steps against one batch`, (x) => x.mixed?.[n]?.pages && x.mixed[n].pages[0] !== x.mixed[n].pages[1]
        && `${FAILED}: ${x.mixed[n].pages.join(' and ')} pages`)
    }
    for (const kind of [...Object.keys(kinds), 'mixed']) {
      add(`${kinds[kind] ?? 'mixed work'}, pages that a batch makes different`, (x) => x.checks[kind]?.different > 0 && `${FAILED}: ${x.checks[kind].different} of ${x.checks[kind].pages}`)
    }
    add('the engine stopped', (x) => x.stopped && FAILED)
  }
  tables['batch-failed'] = problems.length ? table(['Case', ...batch.packages.map((p) => p.name)], problems) : 'No case failed.'
  const last = batch.results.at(-1).map((rounds) => rounds.at(-1).limits ?? {})
  tables['batch-limits'] = table(['What a program for agents and groups needs', ...batch.packages.map((p) => p.name)],
    Object.keys(last[0]).map((key) => [key, ...last.map((x) => String(x[key] ?? FAILED).replace(/^not supported/, '**not supported**').replace(/^failed/, FAILED))]))
}

const check = process.argv.includes('--check')
const used = new Set()
for (const name of ['README.md', 'docs/BENCHMARKS.md']) {
  const file = path.join(ROOT, name)
  const before = fs.readFileSync(file, 'utf8')
  const after = before.replace(/(<!-- table ([\w-]+) -->\n)[^]*?(<!-- end -->)/g, (whole, start, key, end) => {
    used.add(key)
    if (tables[key]) return `${start}${tables[key]}\n${end}`
    console.error(`${name}: there is no result for the table ${key}`)
    process.exitCode = 1
    return whole
  })
  if (before === after) continue
  if (check) {
    console.error(`${name} does not show the saved results. Run node measure/report.mjs`)
    process.exitCode = 1
  } else fs.writeFileSync(file, after)
}
const missing = Object.keys(tables).filter((key) => !used.has(key))
if (missing.length) console.log(`Tables that no document shows: ${missing.join(', ')}`)
