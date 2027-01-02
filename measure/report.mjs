#!/usr/bin/env node
// Writes the tables of docs/BENCHMARKS.md and README.md from the saved results. Never change such a table by hand.
//
//   node measure/report.mjs            # `node measure/run.mjs pkg --save` does this too
//   node measure/report.mjs --check    # stops with an error if a table does not show the saved results
//
// A table stands between the lines `<!-- table NAME -->` and `<!-- end -->`. The names are the keys of `tablesOf` below.
import fs from 'node:fs'
import path from 'node:path'
import { fileURLToPath } from 'node:url'
import { ROOT } from './browser.mjs'
import * as batches from './cases/batch.mjs'
import { BATCH, FIRST, FORMATS } from './cases/formats.mjs'
import * as programs from './cases/program.mjs'
import * as speeds from './cases/speed.mjs'
import { RATES } from './cases/work.mjs'
import { median } from './engine.mjs'
import { MAIN, SCENES } from './work/scenes.mjs'

/** The saved results of a case, or of HWP for Mac. */
export const read = (name) => {
  const file = path.join(ROOT, 'measure/results', name)
  return fs.existsSync(file) ? JSON.parse(fs.readFileSync(file, 'utf8')) : undefined
}
export const show = (ms) => (ms < 0.095 ? ms.toFixed(2) : ms < 10 ? ms.toFixed(1) : Math.round(ms).toLocaleString('en-US'))
/** The median of all rounds. One round without a value makes the case a failed one. */
export const middle = (list) => (!list.length || list.includes(undefined) ? undefined : median(list))
const FAILED = '**failed**'
const time = (value) => (value === undefined ? FAILED : value === null ? '–' : show(value))
const table = (head, rows) => [`| ${head.join(' | ')} |`, `| --- |${' ---: |'.repeat(head.length - 1)}`, ...rows.map((row) => `| ${row.join(' | ')} |`)].join('\n')
/** The values of two programs in one cell, with the faster one in bold when the difference is more than 5 %. */
const pair = (values) => {
  if (values.includes(undefined) || values.length !== 2) return values.map(time).join(' → ')
  const [a, b] = values
  return `${show(a)} → ${b < a * 0.95 ? `**${show(b)}**` : show(b)}`
}
const pages = (count) => `${count} pages`
/** The name of a test document, as a link to the file, so that a reader can open it. */
const linked = ({ title, file }) => `[${title}](/${encodeURI(file)})`

/** One number for each kind of work in the longest document: what the kind contains, and which steps of the results it has. */
const KINDS_OF_WORK = {
  'Open the document': ['Open it with all its pages', ({ step }) => [step('open')]],
  Type: ['A letter and a new paragraph in text, and a letter in a table', ({ step }) => ['letter', 'return', 'letter in a cell'].map(step)],
  'Format text': ['Bold, color, size, font and more', ({ format }) => Object.keys(FORMATS).map(format)],
  'Edit tables': ['A new table, a new row, a deleted row, and the undo of the table', ({ step }) => ['new table', 'undo the new table', 'new row', 'delete the row'].map(step)],
  'Paste and undo': ['About two pages of text and tables', ({ step }) => ['paste about two pages', 'undo the paste'].map(step)],
  Save: ['Save it as HWP', ({ step }) => [step('save')]],
  '1,000 edits in one batch': ['Words in text, words in cells, bold letters, and formats of all types', ({ batch }) => ['word', 'cell', 'bold', 'format'].map((kind) => batch((x) => x.agent[`${kind} 1000`]?.batch))],
  '20 people in one document': ['All steps, one after the other', ({ batch }) => [batch((x) => x.mixed?.[20]?.steps?.all.total)]],
}
/** The geometric mean: a step that is two times faster counts the same in a short step and in a long one. */
const mean = (list) => (list.some((x) => typeof x !== 'number') ? null : Math.exp(list.reduce((sum, x) => sum + Math.log(x), 0) / list.length))

/** The categories of the README, with one value for rhwp, for this fork and for HWP for Mac. */
export function overviewOf({ program, formats, batch }, name = 'waste') {
  const at = (data) => data.documents.findIndex((one) => one.name === name)
  const { file, title } = program.documents[at(program)]
  const hancom = read('hancom-mac.json').documents[file]
  const theirs = (key) => (hancom[key] ? median(hancom[key]) : null)
  const values = (data, find) => data.results[at(data)].map((rounds) => middle(rounds.map(find)))
  const find = { step: (key) => [...values(program, (x) => x[key]), theirs(key)],
    format: (one) => [...values(formats, (x) => x.text[one]), theirs(one === 'Bold' ? 'bold' : one)],
    batch: (take) => [...values(batch, take), null] }
  return { title, file, pages: program.results[at(program)][0][0].place.of, programs: [...program.packages.map((one) => one.name), 'HWP for Mac'],
    rows: Object.entries(KINDS_OF_WORK).map(([kind, [what, steps]]) => {
      const known = steps(find)
      // HWP does not have a time for each step. Then the mean has only the steps that all programs have.
      const all = known.some((one) => one[2] !== null) ? known.filter((one) => one[2] !== null) : known
      return { name: kind, what, values: [0, 1, 2].map((p) => mean(all.map((one) => one[p]))) }
    }) }
}

/** Counts of faults. The smaller one is bold when the difference is more than 5 %. */
const fewer = ([a, b]) => `${whole(a)} → ${b < a * 0.95 ? `**${whole(b)}**` : whole(b)}`
const whole = (value) => value.toLocaleString('en-US')
const part = (value, of) => `${whole(value)} (${((100 * value) / of).toFixed(1)} %)`

/** What the pages do not show, and what a save changes. */
function correctnessTables({ seconds, types, simple, amounts, undo, hancom }) {
  const kinds = ['letters', 'numbers', 'objects', 'formats', 'documents']
  const row = (name, step) => [name, ...kinds.map((kind) => fewer(step[kind]))]
  const saved = (name, find) => [name, ...['hwpx', 'hwp'].map((format) => fewer(find(types[format])))]
  const correct = (name, list) => {
    const all = list.map((key) => hancom[key]).filter(Boolean)
    const documents = all.reduce((sum, one) => sum + one.documents, 0)
    return [name, whole(documents), ...[0, 1].map((e) => part(all.reduce((sum, one) => sum + one.correct[e], 0), documents))]
  }
  const pdfs = ['public', 'stress', 'functions']
  const { edited } = hancom
  const own = types['samples of rhwp']
  const [lines, wrong] = [pdfs.reduce((sum, key) => sum + hancom[key].lines, 0), [0, 1].map((e) => pdfs.reduce((sum, key) => sum + hancom[key]['wrong lines'][e], 0))]
  const counts = (name, values) => [name, ...values.map((value, e) => (e === 1 && value < values[0] * 0.95 ? `**${whole(value)}**` : whole(value)))]
  return {
    'correctness-short': table(['', 'rhwp', 'rocket-hwp'], [
      counts(`Letters that nobody can see after simple edits, of ${whole(simple.has.letters)}`, simple.edited.letters),
      counts(`Letters that nobody can see after edits of all types, of ${whole(types.has.letters)}`, types.edited.letters),
      counts(`Whole numbers that nobody can see after them, of ${whole(types.has.numbers)}`, types.edited.numbers),
      counts(`Pages that show something else after a save as HWPX, of ${whole(types.pages)}`, types.hwpx['other pages']),
      counts(`Amounts in a wrong cell after a save, of ${whole(amounts.cells)}`, amounts.hwpx.map((one, e) => one + amounts.hwp[e]))]),
    'correctness-documents': table(['Documents', 'rhwp', 'rocket-hwp'], [
      ['Finished with the same edits. The other tables count only these', whole(types.same), whole(types.same)],
      ['Finished, but the other engine made other edits or did not finish', ...[0, 1].map((e) => whole(types.documents - types.same - types['too long'][e] - types.stopped[e] - types.refused[e]))],
      [`Needed more than ${seconds} seconds of processor time`, ...types['too long'].map(whole)],
      ['Stopped the engine', ...types.stopped.map(whole)],
      ['Not opened, because they have a password', ...types.refused.map(whole)]]),
    'correctness-pages': table(['What nobody can see', 'Letters', 'Numbers', 'Objects', 'Formats', 'Documents'], [
      row('Right after the opening', types.opened),
      row(`The same, only in the ${whole(own.documents)} samples that rhwp has`, own.opened),
      row('After edits with text of all types', types.edited),
      row('The same, only in the samples that rhwp has', own.edited),
      row('After simple edits', simple.edited),
      row('After these edits of all types, a save as HWPX and a new opening', types.hwpx),
      row('The same with HWP', types.hwp)]),
    'correctness-saves': table(['After a save and a new opening', 'HWPX', 'HWP'], [
      saved(`Pages that show something else, of ${whole(types.pages)}`, (x) => x['other pages']),
      saved('Documents with such a page', (x) => x['documents with other pages']),
      saved('Letters that the file does not have', (x) => x['lost letters']),
      saved('Objects that the file does not have', (x) => x['lost objects']),
      saved('Parts of a document at another place', (x) => x['parts at another place']),
      saved('Documents with another property of a paragraph, a cell or an object', (x) => x['documents with other parts'])]),
    'correctness-cells': table([`Another amount in each of ${whole(amounts.cells)} cells of ${whole(amounts.documents)} documents`, 'rhwp', 'rocket-hwp'], [
      ['On a page in another cell', ...amounts['on a page'].map(whole)],
      ['In another cell after a save as HWPX', ...amounts.hwpx.map(whole)], ['In another cell after a save as HWP', ...amounts.hwp.map(whole)],
      ['Wrong after a new or deleted row or column', ...amounts['wrong commands'].map((wrong, e) => `${whole(wrong)} of ${whole(amounts.commands[e])}`)]]),
    'correctness-undo': table([`One undo after each of ${whole(undo.edits)} edits`, 'rhwp', 'rocket-hwp'], [
      ['The pages are not those of before', ...undo['other pages'].map(whole)], ['The document is not that of before', ...undo['other parts'].map(whole)]]),
    'correctness-hancom': table(['The same as Hancom\'s program', 'Documents', 'rhwp', 'rocket-hwp'], [
      correct('Number of pages, samples with a PDF', ['samples with a PDF']),
      correct('Number of pages, in HWP for Mac', ['HWP for Mac']),
      correct('The same after one letter at the start', ['HWP for Mac, after one letter']),
      correct('Number of pages, public documents, large documents and all functions', pdfs),
      correct('The same after a save as HWP', pdfs.map((key) => `${key}, after a save as HWP`)),
      correct('The same after a save as HWPX', pdfs.map((key) => `${key}, after a save as HWPX`)),
      [`Lines on the correct page, of ${whole(lines)}`, '–', ...wrong.map((count) => part(lines - count, lines))],
      correct('Number of pages, documents with edits', ['edited']),
      [`Characters on no page, of ${whole(edited.characters)} in these documents`, '–', ...edited['on no page'].map(whole)],
      [`Characters on another page, of ${whole(edited.characters)}`, '–', ...edited['on another page'].map(whole)]]),
  }
}

/** All tables for the results of these cases, with their names. */
export function tablesOf({ speed, program, formats, batch, work, correctness }) {
  const tables = correctness ? correctnessTables(correctness) : {}
  const hancom = read('hancom-mac.json').documents
  const theirs = (one, key) => (hancom[one.file]?.[key] ? show(median(hancom[one.file][key])) : '–')
  /** The middle value of each program for a document. */
  const each = (data, d, find) => data.results[d].map((rounds) => middle(rounds.map(find)))
  if (program && formats && batch) {
    const { rows, programs: names, ...one } = overviewOf({ program, formats, batch })
    tables.overview = table([`${linked(one)}, ${pages(one.pages)}`, ...names], rows.map(({ name, what, values }) => [`**${name}.** ${what}`, ...values.map(time)]))
  }
  if (program) {
    for (const [d, one] of program.documents.entries()) {
      const [[first]] = program.results[d]
      tables[`program-${one.name}`] = table([`${linked(one)}, ${pages(first.place.of)}`, ...program.packages.map(({ name }) => name), 'HWP for Mac'],
        Object.entries(programs.NAMES).filter(([key]) => first[key] !== null).map(([key, name]) => [name, ...each(program, d, (x) => x[key]).map(time), theirs(one, key)]))
    }
    // The middle of the rounds for each page, because the two versions can have other pages.
    const spread = (rounds) => {
      const times = {}
      for (const round of rounds) for (const [page, ms] of round.letters) (times[page] ??= []).push(ms)
      const list = Object.values(times).map(median).sort((a, b) => a - b)
      return { median: median(list), slow: list[Math.floor(list.length * 0.9)], most: list.at(-1), slower: `${list.filter((ms) => ms > 16.7).length} of ${list.length}` }
    }
    const rows = program.documents.flatMap((one, d) => {
      const [[first]] = program.results[d]
      if (!first.letters) return []
      const all = program.results[d].map(spread)
      return [[`${linked(one)}, ${pages(first.place.of)}`, ...['median', 'slow', 'most'].map((key) => pair(all.map((x) => x[key]))), all.map((x) => x.slower).join(' → ')]]
    })
    if (rows.length) tables.letters = table(['A letter on many pages', 'Median', '90 % take less than', 'Slowest', 'Pages with more than 16.7 ms'], rows)
  }
  if (speed) {
    tables.speed = table(['ms', ...speed.documents.map((one) => `${linked(one)}, ${pages(one.spots.pages)}`)], Object.entries(speeds.NAMES).map(([key, name]) =>
      [name, ...speed.documents.map((one, d) => (speed.results[d][0][0][key] ? pair(each(speed, d, (x) => x[key])) : '–'))]))
  }
  if (formats) {
    for (const [d, one] of formats.documents.entries()) {
      const known = hancom[one.file]
      const value = (part, name) => (formats.results[d][0][0][part] ? pair(each(formats, d, (x) => x[part]?.[name])) : '–')
      tables[`formats-${one.name}`] = table([`${linked(one)}, ${pages(formats.results[d][0][0].pages)}`, 'In plain text', 'In a table cell', ...(known ? ['HWP for Mac, in plain text'] : [])],
        [FIRST, ...Object.keys(FORMATS), BATCH].map((name) => [name, value('text', name), value('cell', name), ...(known ? [theirs(one, name === 'Bold' ? 'bold' : name)] : [])]))
    }
  }
  if (batch) {
    const { COUNTS, KINDS, STEPS, many, persons, problems } = batches
    const failed = []
    for (const [d, one] of batch.documents.entries()) {
      const [first] = batch.results[d].at(-1) // a short run has fewer cases
      const title = `${linked(one)}, ${pages(first.pages)}`
      const counts = COUNTS.filter((count) => Object.keys(first.agent).some((key) => key.endsWith(` ${count}`)))
      const all = (find) => pair(each(batch, d, find))
      tables[`agent-${one.name}`] = table([title, 'One edit, all pages correct', 'The slowest of 100 edits', ...counts.map((count) => `${many(count)} edits in one batch`)],
        Object.entries(KINDS).filter(([kind]) => first.agent[`${kind} ${COUNTS[0]}`]).map(([kind, name]) => [name[0].toUpperCase() + name.slice(1),
          ...['median', 'longest'].map((what) => all((x) => x.agent[`${kind} ${COUNTS[0]}`]?.[what])), ...counts.map((count) => all((x) => x.agent[`${kind} ${count}`]?.batch))]))
      const people = Object.keys(first.people)
      tables[`people-${one.name}`] = table([title, ...people.map(persons)], [
        ['A letter, all pages correct', ...people.map((n) => all((x) => x.people[n]?.median))],
        ['The slowest letter', ...people.map((n) => all((x) => x.people[n]?.longest))],
        ['One letter of each person in one batch', ...people.map((n) => all((x) => x.people[n]?.batch))]])
      const mixed = Object.keys(first.mixed ?? {})
      if (mixed.length) {
        // A result from before a step was added does not have it.
        const known = Object.entries(STEPS).filter(([key]) => batch.results[d].flat().some((x) => mixed.some((n) => x.mixed?.[n]?.steps?.[key])))
        tables[`mixed-${one.name}`] = table([title, ...mixed.map(persons)], [
          ...known.map(([key, name]) => [name, ...mixed.map((n) => all((x) => x.mixed?.[n]?.steps?.[key]?.median))]),
          ['The slowest step', ...mixed.map((n) => all((x) => x.mixed?.[n]?.steps?.all.longest))],
          ['All steps, one after the other', ...mixed.map((n) => all((x) => x.mixed?.[n]?.steps?.all.total))],
          ['All steps in one batch', ...mixed.map((n) => all((x) => x.mixed?.[n]?.batch))]])
      }
      // What failed. A row has the document, the case and what happened in each program.
      const found = batch.results[d].map(([round]) => new Map(problems(round)))
      for (const name of new Set(found.flatMap((list) => [...list.keys()])))
        failed.push([`${linked(one)}: ${name}`, ...found.map((list) => (list.has(name) ? `${FAILED}: ${list.get(name)}` : 'correct'))])
    }
    // A short run has no checks, so it says nothing about them.
    if (batch.results.flat().every(([round]) => round.limits)) {
      tables['batch-failed'] = failed.length ? table(['Case', ...batch.packages.map((p) => p.name)], failed) : 'No case failed.'
      const limits = batch.results.at(-1).map(([round]) => round.limits ?? {})
      tables['batch-limits'] = table(['What a program for agents and groups needs', ...batch.packages.map((p) => p.name)],
        Object.keys(limits[0]).map((key) => [key, ...limits.map((x) => String(x[key] ?? FAILED).replace(/^not supported/, '**not supported**').replace(/^failed/, FAILED))]))
    }
  }
  if (work) Object.assign(tables, workTables(work))
  return tables
}

/** What a person does with the editor. HWP has its own table, because nobody can make its processor slower. */
function workTables({ packages, results: [programs] }) {
  const tables = {}
  const all = programs.map(([round]) => round.scenes)
  const scenes = Object.entries(SCENES).filter(([scene]) => all.some((one) => one[scene]))
  const names = packages.map(({ name }) => name)
  // The quick case has only the normal speed.
  const rates = RATES.filter((rate) => all.some((one) => Object.values(one).some((scene) => scene[rate])))
  for (const rate of rates) {
    const of = (scene, find) => pair(all.map((one) => { const mine = one[scene]?.[rate]; return mine && find(mine) }))
    tables[rate > 1 ? 'work-slow' : 'work'] = table(['ms', 'Median', '95 % take less than', 'Slowest', 'The page does not answer', 'Right parts'], scenes.map(([scene, name]) => [name,
      ...['median', 'slow', 'worst'].map((key) => of(scene, ({ main }) => main?.[key])), of(scene, ({ pause }) => pause),
      all.map((one) => (one[scene]?.[rate] ? one[scene][rate].parts.join(' of ') : '–')).join(' → ')]))
  }
  tables['work-steps'] = table(['Steps of more than 50 ms, and of more than 100 ms', ...rates.flatMap((rate) => names.map((name) => `${name}${rate > 1 ? ', slow processor' : ''}`))],
    scenes.map(([scene, name]) => [name, ...rates.flatMap((rate) => all.map((one) => { const main = one[scene]?.[rate]?.main; return main ? `${main.over50} and ${main.over100} of ${main.count}` : FAILED }))]))
  // The speed of the keys, from the first one of each text to its last one.
  const typed = scenes.filter(([scene]) => all.some((one) => Object.values(one[scene]?.[1].facts ?? {}).some(({ speed }) => speed)))
  tables['work-typing'] = table(['The real typing speed', ...names], typed.flatMap(([scene, name]) => {
    const of = (find) => all.map((one) => { const list = Object.values(one[scene]?.[1].facts ?? {}).flatMap(({ speed }) => speed ?? []); return list.length ? String(Math.round(find(list))) : FAILED })
    return [[`${name}: words in a minute`, ...of((list) => Math.min(...list.map(({ words }) => words)))], [`${name}: the longest pause between two keys, ms`, ...of((list) => Math.max(...list.map(({ pause }) => pause)))]]
  }))
  // The single steps at the normal speed.
  const kinds = scenes.flatMap(([scene, name]) => [...new Set(all.flatMap((one) => Object.keys(one[scene]?.[1].steps ?? {})))].filter((kind) => !/^(format|paste): /.test(kind) || scene === 'tables').map((kind) => [scene, name, kind]))
  tables['work-kinds'] = table(['ms', 'Steps', 'Median', '95 % take less than', 'Slowest'], kinds.map(([scene, name, kind]) => {
    const found = all.map((one) => one[scene]?.[1].steps[kind])
    return [`${name}: ${kind}`, found.map((one) => one?.count ?? '–').join(' → '), ...['median', 'slow', 'worst'].map((key) => pair(found.map((one) => one?.[key])))]
  }))
  // The exam has two columns with equations. HWP types the same texts one after the other.
  const returns = all.map((one) => one.write?.[1].facts['write-columns']?.returns)
  const languages = Object.entries(returns.find(Boolean) ?? {})
  if (languages.length) {
    const hancom = read('hancom-mac-work.json')?.parts['write-columns']
    const theirs = hancom && !hancom.problems.length ? hancom.times['new paragraph'] : undefined
    tables['work-returns'] = table(['Return in the exam with two columns, ms', ...names, ...(theirs ? ['HWP for Mac'] : [])], languages.flatMap(([language, times], l) => times.map((_, i) =>
      [`${language[0].toUpperCase()}${language.slice(1)} text, Return ${i + 1}`, ...returns.map((one) => (one ? time(one[language][i]) : FAILED)), ...(theirs ? [time(theirs[languages.slice(0, l).reduce((sum, [, list]) => sum + list.length, i)])] : [])])))
  }
  tables['work-formats'] = table(['ms', ...names], [...new Set(all.flatMap((one) => Object.keys(one.format?.[1].steps ?? {})))].filter((kind) => kind.startsWith('format: ')).map((kind) => [kind.slice(8), ...all.map((one) => time(one.format?.[1].steps[kind]?.median))]))
  const photos = all.map((one) => one.photos?.[1].facts['photos-report'] ?? one.photos?.[1].facts['photos-plan'])
  const cells = photos.find(Boolean)?.cells ?? []
  const facts = (find) => photos.map((one) => (one ? time(find(one)) : FAILED))
  if (cells.length) tables['work-photos'] = table(['A table of 40 photos', ...names], [
    ...cells.map(({ cell }, i) => [`Photo ${cell}, ms`, ...facts((one) => one.cells[i].photo)]), ['The slowest photo, ms', ...facts((one) => one.worst.photo)],
    ...[cells[0], cells.at(-1)].map(({ cell }) => [`A letter of caption ${cell}, ms`, ...facts((one) => one.cells.find((x) => x.cell === cell).letter)]),
    ['Memory of the page at the end, MB', ...facts((one) => one.memory)], ['The saved file, MB', ...facts((one) => one.size)]])
  const rows = all.flatMap((one, p) => scenes.flatMap(([scene, name]) => rates.flatMap((rate) => [...(one[scene]?.[rate]?.problems ?? []), ...(one[scene]?.[rate]?.cannot ?? []).map((text) => `cannot ${text}`)]
    .map((text) => [names[p], name, rate > 1 ? 'slow' : 'normal', text.replaceAll('|', '/').replaceAll('\n', ' ').slice(0, 240)]))))
  const seen = new Map()
  for (const [program, name, rate, text] of rows) { const key = [program, name, text].join('|'); seen.set(key, [program, name, text, [...(seen.get(key)?.[3] ?? []), rate]]) }
  tables['work-failed'] = seen.size ? table(['Program', 'Work', 'What is wrong', 'Speed'], [...seen.values()].map(([program, name, text, rates]) => [program, name, text, rates.join(', ')])) : 'All results are right.'
  return tables
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const tables = tablesOf(Object.fromEntries(['speed', 'program', 'formats', 'batch', 'work', 'correctness'].map((name) => [name, read(`${name}.json`)])))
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
}
