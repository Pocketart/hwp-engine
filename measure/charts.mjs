#!/usr/bin/env node
// Makes the charts of README.md and docs/BENCHMARKS.md from the saved results. Never change a chart by hand.
//
//   node measure/speed.mjs rhwp=OLD/pkg rocket-hwp=pkg --rounds 5 --out measure/results/speed.json
//   node measure/batch.mjs rhwp=OLD/pkg rocket-hwp=pkg --rounds 3 --out measure/results/batch.json
//   node measure/charts.mjs            # writes docs/charts/*.svg, one for a light page and one for a dark page
//   node measure/charts.mjs --check    # stops with an error if a chart does not show the saved results
import fs from 'node:fs'
import path from 'node:path'
import { fileURLToPath } from 'node:url'

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..')
const FOLDER = 'docs/charts'
export const LOOK = {
  light: { ink: '#191919', quiet: '#666666', grid: '#e7e7e7', axis: '#c2c2c2', series: ['#257de0', '#f47230', '#00b894'] },
  dark: { ink: '#efefef', quiet: '#9c9c9c', grid: '#303030', axis: '#474747', series: ['#338ced', '#e76624', '#00a888'] },
}
// The color belongs to the program, so it is the same in each chart.
const PROGRAMS = ['rhwp', 'rocket-hwp', 'HWP for Mac']
const FONT = '-apple-system, BlinkMacSystemFont, "Segoe UI", "Noto Sans", Helvetica, Arial, sans-serif'

const median = (list) => [...list].sort((a, b) => a - b)[list.length >> 1]
const number = (value) => (value < 10 ? value.toFixed(1) : Math.round(value).toLocaleString('en-US'))
const escape = (text) => String(text).replace(/[&<>"]/g, (c) => `&#${c.charCodeAt(0)};`)
/** A round end of the axis, and its steps. */
function axis(most) {
  const power = 10 ** Math.floor(Math.log10(most / 4))
  const step = [1, 2, 2.5, 5, 10].map((x) => x * power).find((x) => x * 4 >= most * 0.96)
  return { step, end: Math.ceil((most * 0.999) / step) * step }
}

/** Horizontal bars. `rows` is a list of { name, values }, with one value for each program, or undefined. Shorter is better. */
export function bars({ title, note, unit, programs, rows }, look) {
  const left = 206
  const right = 74
  const width = 840
  const bar = 14
  const row = programs.length * (bar + 2) + 16
  const top = 92
  const height = top + rows.length * row + 34
  const { step, end } = axis(Math.max(...rows.flatMap((one) => one.values.filter((x) => x !== undefined))))
  const x = (value) => left + (value / end) * (width - left - right)
  const text = (at, y, content, more = '') => `<text x="${at.toFixed(1)}" y="${y.toFixed(1)}" ${more}>${escape(content)}</text>`
  const parts = [text(0, 20, title, `fill="${look.ink}" font-size="17" font-weight="600"`), text(0, 41, note, `fill="${look.quiet}"`)]
  let at = 0
  for (const name of programs) {
    parts.push(`<rect x="${at}" y="57" width="12" height="12" rx="3" fill="${look.series[PROGRAMS.indexOf(name)]}"/>`)
    parts.push(text(at + 18, 67.5, name, `fill="${look.ink}"`))
    at += 18 + name.length * 7.4 + 22
  }
  const bottom = top + rows.length * row
  for (let value = 0; value <= end + step / 2; value += step) {
    parts.push(`<line x1="${x(value).toFixed(1)}" x2="${x(value).toFixed(1)}" y1="${top - 4}" y2="${bottom}" stroke="${value ? look.grid : look.axis}"/>`)
    const tick = Number(value.toPrecision(6)).toLocaleString('en-US')
    parts.push(text(x(value), bottom + 18, value ? tick : `0 ${unit}`, `fill="${look.quiet}" text-anchor="middle"`))
  }
  for (const [r, one] of rows.entries()) {
    const y = top + r * row + 8
    parts.push(text(left - 12, y + (row - 16) / 2 + 3.5, one.name, `fill="${look.ink}" text-anchor="end"`))
    for (const [p, value] of one.values.entries()) {
      if (value === undefined) continue
      const from = y + p * (bar + 2)
      const long = Math.max(x(value) - left, 1.5)
      const round = Math.min(4, long / 2)
      parts.push(`<path d="M${left} ${from}h${(long - round).toFixed(1)}a${round} ${round} 0 0 1 ${round} ${round}v${bar - 2 * round}a${round} ${round} 0 0 1 -${round} ${round}h-${(long - round).toFixed(1)}z" fill="${look.series[PROGRAMS.indexOf(programs[p])]}"/>`)
      parts.push(text(left + long + 6, from + bar - 3, number(value), `fill="${look.ink}" font-size="12"`))
    }
  }
  const spoken = rows.map((one) => `${one.name}: ${one.values.map((v, p) => (v === undefined ? '' : `${programs[p]} ${number(v)} ${unit}`)).filter(Boolean).join(', ')}`).join('. ')
  return `<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}" viewBox="0 0 ${width} ${height}" role="img" font-family='${FONT}' font-size="13">\n<title>${escape(title)}</title>\n<desc>${escape(spoken)}</desc>\n${parts.join('\n')}\n</svg>\n`
}

const read = (name) => {
  const file = path.join(ROOT, 'measure/results', name)
  return fs.existsSync(file) ? JSON.parse(fs.readFileSync(file, 'utf8')) : undefined
}

/** The charts for the results that are there. */
export function charts(speed, batch) {
  const all = {}
  const programs = (data) => data.packages.map((one) => one.name)
  const page = (count) => `${count} pages`
  if (speed) {
    const names = { open: 'Open the document', text: 'Letter, shown', textAll: 'Letter, all pages', table: 'Letter in a long table',
      nested: 'Letter in a nested table', row: 'New table row' }
    for (const [d, one] of speed.documents.entries()) {
      const rows = Object.entries(names).map(([key, name]) => ({ name, values: speed.times[d].map((of) => of[key] && median(of[key])) }))
      all[`speed-${one.name}`] = { title: `${one.title}, ${page(one.spots.pages)}`, note: 'In a browser. Median time in ms, a shorter bar is better.',
        unit: 'ms', programs: programs(speed), rows: rows.filter((x) => x.values.some((v) => v !== undefined)) }
    }
  }
  if (batch) {
    const where = batch.browserMode ? 'In a browser' : 'In Node.js'
    const take = (d, find) => batch.results[d].map((rounds) => {
      const values = rounds.map(find).filter((x) => x !== undefined)
      return values.length ? median(values) : undefined
    })
    for (const [d, one] of batch.documents.entries()) {
      const first = batch.results[d][0][0]
      const people = Object.keys(first.mixed ?? {}).map(Number).sort((a, b) => a - b).at(-1)
      if (people) {
        const names = { letter: 'Type a letter', split: 'New paragraph', bold: 'Bold letters', table: 'Make a table', cell: 'Letter in that table',
          row: 'Add a row', dropTable: 'Delete the table', picture: 'Put in a picture', paste: 'Paste three pages', dropPages: 'Delete three pages' }
        all[`people-${one.name}`] = { title: `${people} people edit one document of ${page(first.pages)}`,
          note: `${one.title}. ${where}, all pages are correct after each step. Median in ms, shorter is better.`, unit: 'ms', programs: programs(batch),
          rows: Object.entries(names).map(([key, name]) => ({ name, values: take(d, (x) => x.mixed[people].steps[key]?.median) })) }
      }
      const kinds = { word: 'a word in text', cell: 'a word in a cell', bold: 'bold letters' }
      const rows = Object.keys(first.agent).map((key) => {
        const [kind, count] = key.split(' ')
        return { name: `${Number(count).toLocaleString('en-US')} × ${kinds[kind]}`, values: take(d, (x) => x.agent[key]?.batch) }
      })
      if (rows.length) all[`agent-${one.name}`] = { title: `An agent edits a document of ${page(first.pages)}`,
        note: `${one.title}. ${where}, all edits in one batch. Median time for the full batch in ms, shorter is better.`, unit: 'ms', programs: programs(batch), rows }
    }
  }
  return all
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const check = process.argv.includes('--check')
  let wrong = 0
  const made = new Set()
  for (const [name, chart] of Object.entries(charts(read('speed.json'), read('batch.json')))) {
    for (const [mode, look] of Object.entries(LOOK)) {
      const file = path.join(FOLDER, `${name}-${mode}.svg`)
      const svg = bars(chart, look)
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
