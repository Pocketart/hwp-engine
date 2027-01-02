#!/usr/bin/env node
// Makes the charts of README.md and docs/BENCHMARKS.md from the saved results. Never change a chart by hand.
//
//   node measure/run.mjs pkg --save   # measures, and makes the charts too
//   node measure/charts.mjs            # writes docs/charts/*.svg, one for a light page and one for a dark page
//
// Each result has two charts: the times in ms, and NAME-faster with "2.8x faster" for each step. The owner wants both, in the
// style of a product launch: few words, large numbers, one bright color for this fork. The labels of the scale show that it is logarithmic,
// so no text says it.
//
// All charts have one rule for the length of a bar: a logarithmic scale with labels, so the same distance is always the same factor. The
// scale of NAME-faster starts at 1x, which is rhwp. The scale of the times starts at a power of ten below the shortest time.
//
//   node measure/charts.mjs --check    # stops with an error if a chart does not show the saved results
import fs from 'node:fs'
import path from 'node:path'
import { fileURLToPath } from 'node:url'
import { ROOT } from './browser.mjs'
import { FORMATS } from './cases/formats.mjs'
import { median } from './engine.mjs'
import { overviewOf, read } from './report.mjs'

const FOLDER = 'docs/charts'
/** This fork has the colors of the brand. Only Hancom's program has a second color, and rhwp is gray, so the eye goes to the result. */
export const LOOK = {
  light: { card: '#f5f5f7', ink: '#1d1d1f', quiet: '#6e6e73', line: '#dcdce1', others: { rhwp: '#a1a1a6', 'HWP for Mac': '#0a7aff' } },
  dark: { card: '#000000', ink: '#f5f5f7', quiet: '#98989d', line: '#2c2c2e', others: { rhwp: '#6e6e73', 'HWP for Mac': '#2e8fff' } },
}
const FIRE = ['#ff3b2f', '#ff7a1a', '#ffb52e']
const FONT = '-apple-system, BlinkMacSystemFont, "SF Pro Display", "Segoe UI", "Noto Sans", Helvetica, Arial, sans-serif'
const [WIDTH, EDGE, LEFT] = [960, 52, 314]

const count = (value) => Math.round(value).toLocaleString('en-US')
const time = (value) => (value < 0.095 ? value.toFixed(2) : value < 10 ? value.toFixed(1) : Math.round(value).toLocaleString('en-US'))
const escape = (text) => String(text).replace(/[&<>"]/g, (c) => `&#${c.charCodeAt(0)};`)
const words = (x, y, content, size, fill, more = '') => `<text x="${x.toFixed(1)}" y="${y.toFixed(1)}" font-size="${size}" fill="${fill}" ${more}>${escape(content)}</text>`
/** A text on the color of the card, so that a line of the scale does not cross it. The first copy is only this background. */
const clear = (text, look) => [text.replace('<text ', `<text aria-hidden="true" stroke="${look.card}" stroke-width="8" stroke-linejoin="round" `), text]
const without = (value) => (value === undefined ? 'failed' : 'not measured')
/** A bar that starts straight at the first line of the scale. It has a round end, and it is never invisible. */
const strip = (y, long, high, fill) => {
  const x = Math.max(long, 3)
  const round = Math.min(high / 2, x)
  return `<path d="M${LEFT} ${y}h${(x - round).toFixed(1)}a${round.toFixed(1)} ${high / 2} 0 0 1 0 ${high}H${LEFT}z" fill="${fill}"/>`
}

/** 1, 2, 5, 10, 20, 50 and so on: the first one that is not below `value`. */
const above = (value) => {
  const ten = 10 ** Math.floor(Math.log10(value))
  return [1, 2, 5, 10].map((x) => x * ten).find((x) => x >= value * 0.9999)
}

/** A logarithmic scale from `start` to the end of the longest bar. `long` gives the length of a bar, and `lines` draws the labels and lines. */
function scale(start, most, wide) {
  const end = above(most)
  const long = (value) => (Math.max(0, Math.log(value / start)) / Math.log(end / start)) * wide
  const marks = []
  for (let ten = start; ten <= end * 1.0001; ten *= 10) marks.push(...(end / start > 100 ? [1] : [1, 2, 5]).map((x) => x * ten).filter((x) => x <= end * 1.0001))
  const lines = (y, high, say, look) => marks.flatMap((mark) => {
    const x = (LEFT + long(mark)).toFixed(1)
    return [`<line x1="${x}" x2="${x}" y1="${y}" y2="${y + high}" stroke="${look.line}" stroke-width="1.5"/>`, words(Number(x), y - 8, say(mark), 14, look.quiet, 'text-anchor="middle" font-weight="500"')]
  })
  return { long, lines }
}

/** A card with a large headline, a line below it, and small notes at the end. `parts` start at the height 0. */
function card({ headline, below, notes, spoken }, parts, high, look) {
  const top = 156
  const height = top + high + notes.length * 20 + 40
  const text = [words(EDGE, 82, headline, 42, look.ink, 'font-weight="700" letter-spacing="-1"'), words(EDGE, 116, below, 20, look.quiet, 'font-weight="500"')]
  const end = notes.map((note, i) => words(EDGE, top + high + 24 + i * 20, note, 13.5, look.quiet))
  const stops = FIRE.map((color, i) => `<stop offset="${i / (FIRE.length - 1)}" stop-color="${color}"/>`).join('')
  return `<svg xmlns="http://www.w3.org/2000/svg" width="${WIDTH}" height="${height}" viewBox="0 0 ${WIDTH} ${height}" role="img" font-family='${FONT}'>
<title>${escape(`${headline} ${below}`)}</title>
<desc>${escape(spoken)}</desc>
<defs><linearGradient id="fire" gradientUnits="userSpaceOnUse" x1="${LEFT}" x2="${WIDTH - EDGE - 150}" y1="0" y2="0">${stops}</linearGradient></defs>
<rect width="${WIDTH}" height="${height}" rx="28" fill="${look.card}"/>
${text.join('\n')}
<g transform="translate(0 ${top})">
${parts.join('\n')}
</g>
${end.join('\n')}
</svg>
`
}

/** The times. `rows` is a list of { name, values }, with one value for each program. `undefined` means that the case failed, and `null` that nobody measured it. */
export function bars({ title, note, unit, programs, rows, say: number = time }, look) {
  const [bar, gap, between] = [20, 5, 26]
  const row = programs.length * (bar + gap) + between
  const known = rows.flatMap((one) => one.values.filter((x) => typeof x === 'number' && x > 0))
  const ten = 10 ** Math.floor(Math.log10(Math.min(...known)))
  // The shortest time is at least 1.5 times the start, so that its bar has a length.
  const { long, lines } = scale(Math.min(...known) < 1.5 * ten ? ten / 10 : ten, Math.max(...known), WIDTH - EDGE - LEFT - 84)
  const fill = (name) => look.others[name] ?? 'url(#fire)'
  const parts = []
  let at = LEFT
  for (const name of programs) {
    parts.push(`<rect x="${at}" y="0" width="26" height="14" rx="7" fill="${fill(name)}"/>`, words(at + 35, 12.5, name, 16, look.ink, 'font-weight="600"'))
    at += 35 + name.length * 9 + 30
  }
  const first = 76
  parts.push(...lines(first - 14, rows.length * row - 2, (value) => `${Number(value.toPrecision(1)).toLocaleString('en-US')} ${unit}`.trim(), look))
  for (const [r, one] of rows.entries()) {
    const y = first + r * row
    parts.push(words(EDGE, y + (row - between - gap) / 2 + 6.5, one.name, 19, look.ink, 'font-weight="600"'))
    for (const [p, value] of one.values.entries()) {
      const from = y + p * (bar + gap)
      if (value === undefined || value === null) {
        parts.push(...clear(words(LEFT + 11, from + 15.5, without(value), 16, look.quiet), look))
        continue
      }
      const ours = !look.others[programs[p]]
      parts.push(strip(from, long(value), bar, fill(programs[p])))
      parts.push(...clear(words(LEFT + long(value) + 11, from + 16, number(value), 17, ours ? look.ink : look.quiet, `font-weight="${ours ? 700 : 500}"`), look))
    }
  }
  const spoken = rows.map((one) => `${one.name}: ${one.values.map((v, p) => `${programs[p]} ${v === undefined || v === null ? without(v) : `${number(v)} ${unit}`.trim()}`).join(', ')}`).join('. ')
  return card({ headline: `${title}.`, below: 'Shorter is better.', notes: note, spoken }, parts, first + rows.length * row - 14, look)
}

/** The same results as "2.8x faster", the largest first. */
export function faster({ title, what = title, where, programs, rows, better = 'faster', worse = 'slower' }, look) {
  const [from, to] = ['rhwp', 'rocket-hwp'].map((name) => programs.indexOf(name))
  const all = rows.filter((one) => one.values[from] !== undefined && one.values[to])
    .map((one) => ({ name: one.name, times: one.values[from] / one.values[to] })).sort((a, b) => b.times - a.times)
  const [row, bar] = [52, 28]
  const { long, lines } = scale(1, Math.max(all[0].times, 2), WIDTH - EDGE - LEFT - 150)
  const say = (times) => `${times === 1 ? 1 : times < 100 ? time(times) : Number(times.toPrecision(2)).toLocaleString('en-US')}x`
  // A difference of less than 5 % can be chance.
  const word = (times) => (times >= 1.05 ? better : times > 0.95 ? 'the same' : worse)
  const line = (y, name, times, fill, ink, after) => [words(EDGE, y + 20.5, name, 19, ink, 'font-weight="600"'), strip(y, long(times), bar, fill),
    ...clear(`<text x="${(LEFT + long(times) + 14).toFixed(1)}" y="${y + 23}" font-size="26" font-weight="700" letter-spacing="-0.5" fill="${ink}">${say(times)}<tspan font-size="17" font-weight="500" letter-spacing="0" fill="${look.quiet}"> ${after}</tspan></text>`, look)]
  const first = 32
  const parts = lines(first - 12, (all.length + 1) * row - 2, (times) => `${times.toLocaleString('en-US')}x`, look)
  parts.push(...all.flatMap(({ name, times }, r) => line(first + r * row, name, times, 'url(#fire)', look.ink, word(times))))
  parts.push(...line(first + all.length * row, 'rhwp', 1, look.others.rhwp, look.quiet, ''))
  const spoken = `${all.map((one) => `${one.name}: ${say(one.times)} ${word(one.times)}`).join('. ')}. rhwp is 1x`
  return card({ headline: `Up to ${say(all[0].times)} ${better}.`, below: `${what}. Compared with rhwp.`, notes: [where], spoken },
    parts, first + (all.length + 1) * row - 8, look)
}

/** The charts for the results that are there. */
export function charts(speed, batch, program, formats, work, correctness) {
  const all = {}
  const programs = (data) => data.packages.map((one) => one.name)
  const page = (count) => `${count} pages`
  const both = (where) => ({ note: [where], where })
  if (program && formats && batch) {
    const { title, pages, programs, rows } = overviewOf({ program, formats, batch })
    const where = `${title}. Each bar is the geometric mean of the steps of one kind of work. All pages are correct after each step.`
    all.overview = { title: `Work in a document of ${page(pages)}`, note: [where, 'HWP for Mac: the processor time of the full program, so only large differences mean something.'],
      what: `A document of ${page(pages)}`, where, unit: 'ms', programs, rows }
  }
  if (speed) {
    const names = { open: 'Open the document', text: 'Letter, shown', textAll: 'Letter, all pages', table: 'Letter in a long table',
      nested: 'Letter in a nested table', row: 'New table row' }
    for (const [d, one] of speed.documents.entries()) {
      const rows = Object.entries(names).map(([key, name]) => ({ name, values: speed.results[d].map((rounds) => rounds[0][key] && median(rounds.map((x) => x[key]))) }))
      all[`speed-${one.name}`] = { title: `${one.title}, ${page(one.spots.pages)}`, note: ['Medians, measured in a browser.'], where: 'Medians, measured in a browser.',
        unit: 'ms', programs: programs(speed), rows: rows.filter((x) => x.values.some((v) => v !== undefined)) }
    }
  }
  if (batch) {
    const where = 'in Node.js'
    const take = (d, find) => batch.results[d].map((rounds) => {
      const values = rounds.map(find)
      return values.includes(undefined) ? undefined : median(values)
    })
    for (const [d, one] of batch.documents.entries()) {
      const first = batch.results[d][0][0]
      const people = Object.keys(first.mixed ?? {}).map(Number).sort((a, b) => a - b).at(-1)
      if (people) {
        const names = { letter: 'Type a letter', split: 'New paragraph', bold: 'Bold letters', table: 'Make a table', cell: 'Letter in that table',
          row: 'Add a row', dropTable: 'Delete the table', picture: 'Put in a picture', paste: 'Paste three pages', dropPages: 'Delete three pages' }
        all[`people-${one.name}`] = { title: `${people} people edit one document of ${page(first.pages)}`,
          ...both(`${one.title}. Medians, measured ${where}. All pages are correct after each step.`), unit: 'ms', programs: programs(batch),
          rows: Object.entries(names).map(([key, name]) => ({ name, values: take(d, (x) => x.mixed?.[people]?.steps?.[key]?.median) })) }
      }
      const kinds = { word: 'a word in text', cell: 'a word in a cell', bold: 'bold letters', format: 'formats' }
      // One count only, because the longest batch makes the bars of the short ones too small. The tables have all counts.
      const rows = Object.keys(first.agent).filter((key) => key.endsWith(' 1000')).map((key) =>
        ({ name: `1,000 × ${kinds[key.split(' ')[0]]}`, values: take(d, (x) => x.agent[key]?.batch) }))
      if (rows.length) all[`agent-${one.name}`] = { title: `An agent edits a document of ${page(first.pages)}`,
        ...both(`${one.title}. Medians, measured ${where}. All edits are in one batch, and the time is for the full batch.`), unit: 'ms', programs: programs(batch), rows }
    }
  }
  if (formats) {
    // Only the longest document. The tables have the others.
    const count = (d) => formats.results[d][0][0].pages
    const d = [...formats.documents.keys()].sort((a, b) => count(b) - count(a))[0]
    const where = `${formats.documents[d].title}, three letters in plain text. Medians, measured in Node.js.`
    const hancom = read('hancom-mac.json').documents[formats.documents[d].file]
    all.formats = { title: `14 formats in a document of ${page(count(d))}`,
      note: [`${where} All pages are correct after each format.`, 'HWP for Mac: the processor time of the full program, so only large differences mean something.'],
      where: `${where} All pages are correct after each format.`, unit: 'ms', programs: [...programs(formats), 'HWP for Mac'],
      rows: Object.keys(FORMATS).map((name) => {
        const theirs = hancom[name === 'Bold' ? 'bold' : name]
        return { name, values: [...formats.results[d].map((rounds) => median(rounds.map((x) => x.text[name]))), theirs ? median(theirs) : null] }
      }) }
  }
  if (program) {
    const hancom = read('hancom-mac.json').documents
    const names = { letter: 'Type a letter', return: 'New paragraph', 'undo a return': 'Undo the new paragraph', bold: 'Bold letters',
      'paste about two pages': 'Paste about two pages', 'undo the paste': 'Undo the paste', 'letter in a cell': 'Letter in a table',
      'bold in a cell': 'Bold in a table', 'new row': 'New table row', 'new table': 'New table' }
    for (const [d, one] of program.documents.entries()) {
      const { place } = program.results[d][0][0]
      const value = (list) => (list.includes(undefined) ? undefined : median(list))
      all[`program-${one.name}`] = { title: `${one.title}, ${page(place.of)}`,
        note: ['rhwp and rocket-hwp: medians, measured in a browser. All pages are correct after each edit.', 'HWP for Mac: the processor time of the full program, so only large differences mean something.'], unit: 'ms',
        where: 'Medians, measured in a browser. All pages are correct after each edit.',
        programs: [...programs(program), 'HWP for Mac'],
        rows: Object.entries(names).filter(([key]) => program.results[d][0][0][key] !== null).map(([key, name]) => ({ name,
          values: [...program.results[d].map((rounds) => value(rounds.map((x) => x[key]))), hancom[one.file][key] ? median(hancom[one.file][key]) : null] })),
        // These take much longer than an edit, so they would hide the edits in the chart of the times.
        long: Object.entries({ open: 'Open the document', save: 'Save as HWP', hwpx: 'Save as HWPX', draw: 'Draw all pages' })
          .map(([key, name]) => ({ name, values: program.results[d].map((rounds) => value(rounds.map((x) => x[key]))) })) }
    }
  }
  if (work) {
    const names = { write: 'Type a letter', format: 'Format a selection', rework: 'Move or change text', session: 'Mixed work', first: 'Open, and type', tables: 'Paste a table', photos: 'Paste a photo' }
    const hancom = read('hancom-mac-work.json')
    const [programs] = work.results
    for (const rate of [1, 4]) {
      const value = (round, scene) => (round.scenes[scene] ? round.scenes[scene][rate]?.main?.median : null)
      // Return in the paragraphs moves all text below, so it has its own line.
      const returns = (scenes) => scenes.write?.steps?.['new paragraph']?.median ?? scenes.write?.[rate]?.steps['new paragraph']?.median ?? null
      const theirs = rate === 1 && hancom
      const where = 'Medians from the key or the click to the screen, in a browser.'
      all[rate > 1 ? 'work-slow' : 'work'] = { title: `Work with a report of 252 pages${rate > 1 ? ', slow processor' : ''}`,
        ...both(`${where}${rate > 1 ? ' The processor is four times slower.' : ''}`), unit: 'ms', programs: [...work.packages.map((one) => one.name), ...(theirs ? ['HWP for Mac'] : [])],
        rows: Object.entries(names).filter(([scene]) => programs.some(([round]) => round.scenes[scene]))
          .flatMap(([scene, name]) => [{ name, values: [...programs.map(([round]) => value(round, scene)), ...(theirs ? [theirs.scenes[scene]?.median ?? null] : [])] },
            ...(scene === 'write' ? [{ name: 'Start a paragraph', values: [...programs.map(([round]) => returns(round.scenes)), ...(theirs ? [returns(theirs.scenes)] : [])] }] : [])]) }
    }
  }
  if (correctness) {
    const { types, simple } = correctness
    const where = `${count(types.same)} documents with ${count(types.pages)} pages. Both engines made the same edits.`
    all.correctness = { title: 'What nobody can see after an edit', what: 'Faults after the same edits', note: [where], where, unit: '', say: count,
      better: 'fewer', worse: 'more', programs: ['rhwp', 'rocket-hwp'],
      rows: Object.entries({ Letters: types.edited.letters, 'Whole numbers': types.edited.numbers, 'Pictures, tables, cells': types.edited.objects,
        'Letters, simple edits': simple.edited.letters, 'Other pages after a save': types.hwpx['other pages'] })
        .map(([name, values]) => ({ name, values })) }
  }
  return all
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const check = process.argv.includes('--check')
  let wrong = 0
  const made = new Set()
  for (const [name, chart] of Object.entries(charts(read('speed.json'), read('batch.json'), read('program.json'), read('formats.json'), read('work.json'), read('correctness.json')))) {
    const kinds = { [name]: (look) => bars(chart, look), [`${name}-faster`]: (look) => faster({ ...chart, rows: [...chart.rows, ...(chart.long ?? [])] }, look) }
    for (const [kind, draw] of Object.entries(kinds)) for (const [mode, look] of Object.entries(LOOK)) {
      const file = path.join(FOLDER, `${kind}-${mode}.svg`)
      const svg = draw(look)
      made.add(path.basename(file))
      const full = path.join(ROOT, file)
      if (check) {
        if (fs.existsSync(full) && fs.readFileSync(full, 'utf8') === svg) continue
        console.error(`${file} does not show the saved results. Run node measure/charts.mjs`)
        wrong = 1
      } else {
        fs.mkdirSync(path.dirname(full), { recursive: true })
        fs.writeFileSync(full, svg)
        console.log(file)
      }
    }
  }
  for (const file of fs.existsSync(path.join(ROOT, FOLDER)) ? fs.readdirSync(path.join(ROOT, FOLDER)) : []) {
    if (made.has(file)) continue
    console.error(`${path.join(FOLDER, file)} has no saved result`)
    wrong = 1
  }
  process.exitCode = wrong
}
