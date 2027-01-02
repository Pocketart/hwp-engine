#!/usr/bin/env node
// The realistic work with the editor: what a person does with a long report. The benchmark (measure/cases/work.mjs), the tests of the
// browser (rhwp-studio/e2e/work-*.test.mjs) and the script for HWP (tools/hancom_mac/work.py) all take their work from this file.
//
//   node measure/work/scenes.mjs --json     # the texts and the places, for a program in another language
//
// A part is the smallest piece of work that one browser does alone. Some parts make one scene. `{teh}` in a text is a mistake that the
// person removes with Backspace.
import path from 'node:path'
import { fileURLToPath } from 'node:url'
import { ROOT } from '../browser.mjs'
import { DOCUMENTS, photoFile, photosOf, signOf } from './documents.mjs'
import { cellAt, insert, join, look, place, remove, split, tableWith, write } from './expect.mjs'
import { textOf } from './keys.mjs'
import { FAST, PACE, WORDS } from './person.mjs'
import { every } from './reader.mjs'

export const SCENES = {
  write: 'Write paragraphs', format: 'Format a selection', rework: 'Move and change text', session: 'Three minutes of mixed work',
  first: 'Open, go to page 146, type', tables: 'Copy and paste tables', photos: 'A table of 40 photos',
}
/** The steps that a scene shows in the short tables and in the charts. The others are in the full table. */
export const MAIN = {
  write: ['letter'], format: ['format', 'take back'], rework: ['edit'], session: ['letter', 'format', 'edit'], first: ['all'], tables: ['paste'], photos: ['photo'],
}

export const TEXTS = {
  title: 'A plan for clean {wtaer}water and less waste, 2027 to 2036',
  english: [
    'This proposal describes how the city will {colect}collect, sort and treat its household waste from 2027 to 2036 (phase #1). ',
    'In the first stage, the team will measure the {amuont}amount of waste in 12 districts for twelve months, because the old number (1,234.56 tons) is from 2019. ',
    'The second stage adds two sorting lines to the north plant, so that it can {handel}handle 180.5 tons a day instead of 120 ✅. ',
    'Each contractor sends a monthly report with photos 📷, costs & safety records, and the city {publishs}publishes a summary for the residents. ',
    'If the cost rises by more than 5% (about $1,250,000), the council decides again before the work goes on. ',
  ],
  korean: [
    '이 사업은 천안시에서 나오는 생활폐기물 12,345.6톤을 줄이고 다시 쓸 수 있는 자원을 늘리기 위한 계획이다. ',
    '첫째 단계에서는 열두 달 동안 동마다 {쓰래기}쓰레기의 양을 재고, 그 결과를 주민에게 알린다. ',
    '둘째 단계에서는 북부 시설에 선별 라인을 두 개 더 놓아 하루 처리량을 120.5톤에서 180.75톤으로 올린다 🚧. ',
    '업체는 매달 사진과 비용과 안전 기록을 담은 {보거서}보고서를 내고, 시는 이를 요약하여 공개한다. ',
    '비용이 5%(1,250,000원) 넘게 오르면 의회가 다시 심의한 뒤에 공사를 이어 간다. ',
  ],
  /** A heading has no full stop, so its last Korean syllable is still in composition when the person presses Return. */
  heads: { english: 'What happens next', korean: '단계별 추진 계획' },
  /** The last paragraph of the short work. */
  ends: { english: 'The work starts in May. ', korean: '공사는 5월에 시작한다. ' },
  burst: ['the same words again and again because this line is quick\n', '빠르게 치는 짧은 문장이다\n'],
  cells: [['구역', 'Area', '일정 Schedule'], ['북부 처리장', 'North plant', '3월부터 5월까지'], ['남부 {도노}도로', 'South {raod}road', 'June ~ August ✅'], ['배수로 정비', '1,250.75 m', '9/14 (월)']],
  /** A person copies these paragraphs from another program. */
  plain: '현장 조사는 2.5주가 걸린다(1,980㎡). The survey needs two weeks and three people.\n조사 결과는 표로 정리한다. This sentence is not needed. 사진 📷 240장은 따로 모은다.',
  caption: (n) => (n % 2 ? `사진 ${n}. 배수로 정비 전 (2026-11-${String(1 + (n % 28)).padStart(2, '0')})` : `Photo ${n}. Drain before repair, ${(n * 12.5).toFixed(1)} m`),
}
/**
 * Places in the documents. Each text is in its document only one time. `where` names the document, as in DOCUMENTS.
 */
export const PLACES = {
  report: {
    body: '물질의 효율적 이용이나', // in the middle of a paragraph, three lines above the end of page 121. The text goes on for some pages
    end: '∎대상지역 : 천안시 전지역', // a whole paragraph of page 24
    late: '6.47%를 적용하여 건설', // page 145
    page: 146, printed: 127, // the number that the page shows
    rows: ['2,194.1', '2,336.0', '2,648.0', '2,819.2'], // rows of a table of page 145, with an empty cell on the right
    photos: '자료 : 통계청', // below a table of page 146
  },
  exam: { english: '을 만족시킨다. 원점', korean: '그림과 같이 삼각형' }, // between the equations of page 5
  form: {
    // A cell of a table that is in a cell of page 1. The search of an editor does not look into such a table, so the person clicks there:
    // this many points to the right of a text and above it.
    cell: '2명(참여율 100%)', near: '* 전담조직 구성인력이 확정된', right: 200, above: 24,
    rich: '◈ 개인정보의 수집․이용에 관한 사항', below: '[별첨1-3] 기업신용평가', inCell: '위 확약사항을 이행하지', // a table of a full page
  },
  notice: { table: '10. 기타 유의사항' }, // the end of the dates of page 7
  press: {
    word: '통합해', sentence: '순수하게 개체의 성장(나의 성장)만을 평가하는 기존 선발 방식에 동료 성장에 영향을 주는 정도를 추가하는 것이다.', // page 2
    paragraphs: ['이 사회성 모델은', '실제, 사회성(나의 성장', '또 현재까지 두 품종'], // three paragraphs with notes
    last: { text: '또 현재까지 두 품종', right: 450, below: 32 }, // the end of the third paragraph, right of its second line
    from: '○ 암퇘지의 경우에는', to: '산업화할 계획이다.', before: '□ 농촌진흥청은 유전적',
  },
  study: {
    row: '임용방침', word: '위기관리', paragraph: ['• 경영관리, 위기관리', '등 경영능력육성'], cell: ['• 5년간의 관리직 후보', '경험부족자 경우)'], before: '○ 선고 유형별 관리직', // page 66
  },
  law: {
    moved: ['사업자의 책임있는 사유로 인한 피해의 처리과정', '등의 경비는 사업자가 부담한다.'], target: '2) 품목별 소비자분쟁해결기준', // page 48
    sentence: ['다만, 사회통념상 휴대가', '소재지에서 보상할 수 있다.'], divided: '다만, 소비자의 취급잘못이나', end: '(5) 경품의 일반적 기준', row: '1993.  3. 25', before: '(4) 비용 등',
  },
  insurance: { table: '지원액(월)', below: '* 기준보수 : 고용보험', inCell: '- (지원 신청 시 공공마이데이터 이용·활용 동의)' }, // pages 2 and 4
  trip: { table: '도쿄 입국장', below: 'CC01-L00' }, // a table on the pages 9 to 11
  research: { from: '180.80', over: '166.30' }, // page 7
  plan: { photos: '□ 협력기관 구축 현황(해당 시 작성)' }, // page 9
}

/**
 * Some paragraphs, one after the other. The person presses Return at the end of a paragraph, two times for an empty line, and after a
 * heading, and goes on without a pause. `few` is the short work: one sentence, a heading, and a short paragraph.
 */
function paragraphs(language, [from, to], few) {
  const list = few ? [TEXTS[language][from], TEXTS.ends[language]] : TEXTS[language].slice(from, to)
  const second = list.length > 3 ? 3 : 1
  const text = (...range) => list.slice(...range).join('').trimEnd()
  return `${text(0, 1)}\n${second > 1 ? `${text(1, second)}\n` : ''}\n${TEXTS.heads[language]}\n${text(second)}`
}
/**
 * All that the person types in the scene `write`, for each place. The texts of the report and of the exam start in the middle of a paragraph,
 * so the first Return divides it. The space at their end is before the rest of this paragraph.
 */
export const scripts = (few = false) => ({
  new: `${TEXTS.title}\n${paragraphs('english', [0, 3], few)}\n${paragraphs('korean', [0, 3], few)}\n`,
  report: { body: `${paragraphs('english', [0, 5], few)} `, late: `${paragraphs('korean', [0, 5], few)} ` },
  exam: { english: `${paragraphs('english', [1, 4], few)} `, korean: `${paragraphs('korean', [1, 3], few)} ` },
  cell: `\n${paragraphs('korean', [0, 3], few)}\n${(few ? TEXTS.ends.english : TEXTS.english[2]).trimEnd()}`,
  notice: `${(few ? TEXTS.ends.korean : TEXTS.korean[4]).trimEnd()}\n\n일정표 Schedule\n`,
  fast: TEXTS.burst.join(''),
})
/** Puts the caret before a text, or after it. */
async function caret(c, text, after = false) {
  const { start, end } = await c.me.find(text)
  const { x, y } = after ? end : start
  await c.step('click', () => c.me.click(x, y), { shows: ['caret'] })
}
/** A look at the pages below, and back. A page that is ready before the person comes to it needs no time. */
async function around(c, count, distance) {
  for (let i = 0; i < count * 2; i++) {
    const time = await c.me.step(() => c.me.wheel(i < count ? distance : -distance), { limit: 400 })
    if (time !== undefined) c.note('scroll', time)
  }
}
/** What another program copied. */
const clip = async (c, text) => c.me.clipboard({ text })
const typedAt = (text, typed, after = false) => (doc) => { const at = place(doc, text); write(after ? { ...at, at: at.end } : at, typed) }

// ---- 1 Write

async function writeNew(c) {
  const { me } = c
  const view = await me.view()
  await me.click(view.x + view.width / 2, view.y + 220)
  await c.start()
  const all = []
  const script = scripts(!c.full)
  all.push(await c.type('letter', script.new))
  all.push(await c.type('fast letter', script.fast, FAST))
  c.change((doc) => write({ list: doc, index: 0, at: 0 }, all.join('')))
  await c.keep('a new document')
}
async function writeReport(c) {
  const { body, late } = PLACES.report
  const { report, fast: quick } = scripts(!c.full)
  const page = () => c.page.evaluate(() => Number(document.querySelector('#sb-page').textContent.match(/\d+/)[0]))
  await c.open(DOCUMENTS.report)
  await caret(c, body)
  const before = await page()
  const first = await c.type('letter', report.body)
  // A line that goes to the next page moves all pages after it.
  c.facts.pages = [before, await page()]
  if (c.facts.pages[1] <= before) c.problem(`The text does not go over the end of page ${before}`)
  c.change(typedAt(body, first))
  await caret(c, late)
  const second = await c.type('letter', report.late)
  const fast = await c.type('fast letter', quick, FAST)
  c.change(typedAt(late, second + fast))
  await c.keep('two places of the report')
}
async function writeCell(c) {
  const { cell, near, right, above } = PLACES.form
  await c.open(DOCUMENTS.form)
  const { start } = await c.me.find(near)
  await c.step('click', () => c.me.click(start.x + right, start.y - above), { shows: ['caret'] })
  await c.me.press('End')
  const text = await c.type('letter', scripts(!c.full).cell)
  c.change(typedAt(cell, text, true))
  await c.keep('a cell of the form', { over: 'move the text below a table in a cell when this table grows. Both texts are at the same place' })
}
async function writeColumns(c) {
  const script = scripts(!c.full).exam
  await c.open(DOCUMENTS.exam)
  // Each Return moves the equations and the other column, so the report shows its own time.
  c.facts.returns = {}
  for (const [language, place] of Object.entries(PLACES.exam)) {
    await caret(c, place)
    const from = c.count('new paragraph')
    c.change(typedAt(place, await c.type('letter', script[language])))
    c.facts.returns[language] = c.times('new paragraph', from)
  }
  await c.keep('two columns')
}
/** A table of this many rows and columns at the caret, with the windows of the editor. */
async function newTable(c, rows, columns) {
  const { me, page } = c
  await me.menu('table:create')
  await page.waitForFunction(() => [...document.querySelectorAll('[data-row][data-col]')].some((one) => one.offsetWidth), { timeout: 5000 })
  // The last line below the small squares opens the window for larger tables.
  await page.evaluate(() => [...document.querySelectorAll('[data-row][data-col]')].at(-1).parentElement.parentElement.parentElement.lastElementChild.click())
  await page.waitForSelector('.modal-overlay input[type=number]', { visible: true, timeout: 5000 })
  const fields = await page.$$('.modal-overlay input[type=number]')
  for (const [i, value] of [rows, columns].entries()) {
    await fields[i].evaluate((one) => { one.focus(); one.select() })
    await me.cdp.send('Input.insertText', { text: String(value) })
  }
  await c.step('new table', () => me.press('Enter'))
}
/**
 * Looks if Tab directly after a Korean syllable goes to the next cell. The caret is in an empty cell, and is there again at the end. In
 * rhwp, it goes over one cell. Then the person waits until the syllable is ready, so the work can go on.
 */
async function tryTab(c) {
  const { me } = c
  const caretAt = async () => { await me.rest(60); const { x, y } = (await me.marks()).caret; return `${Math.round(x)} ${Math.round(y)}` }
  await me.press('Tab')
  const next = await caretAt()
  await me.press('Tab', 'shift')
  await me.type('가\t')
  me.confirms = await caretAt() !== next
  if (me.confirms) { c.cannot('go to the next cell with Tab directly after a Korean syllable. The caret goes over one cell'); await me.press('Tab', 'shift') }
  await me.press('Tab', 'shift')
  await me.press('End')
  await me.press('Backspace')
  await me.rest(60)
}
async function writeTable(c) {
  const title = '일정표 Schedule'
  const below = PLACES.notice.table
  await c.open(DOCUMENTS.notice)
  await emptyBefore(c, below)
  await c.start()
  const text = await c.type('letter', scripts(!c.full).notice)
  c.change((doc) => { const { list, index } = place(doc, below); write({ list, index: index - 1, at: 0 }, text) })
  await c.keep('the text above a new table')
  await newTable(c, 4, 3)
  await tryTab(c)
  await c.start()
  const rows = TEXTS.cells.slice(0, c.pick(4, 3, 3))
  // The caret is in the first cell, and Tab goes to the next one.
  await c.type('letter', rows.flat().join('\t'))
  c.change((doc) => {
    const { list, index } = place(doc, title)
    const table = list.slice(index + 1).flatMap((para) => para.objects).find((one) => one.kind === 'table')
    for (const [r, row] of rows.entries()) for (const [n, text] of row.entries()) insert(cellAt(table, r, n).paragraphs[0], 0, textOf(text))
  })
  await c.keep('a new table')
}

// ---- 2 Format

const button = (name) => (c) => c.me.button(name)
const key = (...keys) => (c) => () => c.me.press(...keys)
const list = (name, value) => (c) => () => c.me.choose(name, typeof value === 'function' ? value(c) : value)
const color = (what, value) => async (c) => { const { act, color } = await c.me.color(what, value); c[what] = color; return act }
/**
 * The formats: what a person does, with the keys or with the buttons, and what changes in the letters or in the paragraph. `back` takes
 * the format away again.
 */
const FORMATS = [
  { name: 'bold', keys: key('b', 'mod'), buttons: button('#btn-bold'), look: () => ({ bold: true }) },
  { name: 'italic', keys: key('i', 'mod'), buttons: button('#btn-italic'), look: () => ({ italic: true }) },
  { name: 'underline', keys: key('u', 'mod'), buttons: button('#btn-underline'), look: () => ({ underline: 'BOTTOM' }) },
  { name: 'strikethrough', buttons: button('#btn-strike'), look: () => ({ strike: 'SOLID' }) },
  { name: 'color', buttons: color('text', '#c00000'), back: color('text', '#000000'), look: (_, c) => ({ color: c.text }) },
  { name: 'highlight', buttons: color('highlight', '#ffff00'), back: color('highlight'), look: (_, c) => ({ shade: c.highlight }) },
  { name: 'larger', keys: key('e', 'alt', 'shift'), buttons: button('#btn-size-up'), look: (look) => ({ size: look.size + 1 }), back: key('r', 'alt', 'shift') },
  { name: 'larger again', keys: key('e', 'alt', 'shift'), buttons: button('#btn-size-up'), look: (look) => ({ size: look.size + 1 }), back: false },
  { name: 'smaller', keys: key('r', 'alt', 'shift'), buttons: button('#btn-size-down'), look: (look) => ({ size: look.size - 1 }), back: false },
  { name: 'font', buttons: list('#font-name', '함초롬돋움'), back: list('#font-name', (c) => c.old.font), look: () => ({ font: '함초롬돋움', latin: '함초롬돋움' }) },
  { name: 'left', keys: key('l', 'mod', 'shift'), buttons: button('#btn-align-left'), form: { align: 'LEFT' }, back: false },
  { name: 'justify', keys: key('m', 'mod', 'shift'), buttons: button('#btn-align-justify'), form: { align: 'JUSTIFY' }, back: false },
  { name: 'center', keys: key('c', 'alt', 'shift'), buttons: button('#btn-align-center'), form: { align: 'CENTER' }, back: false },
  { name: 'right', keys: key('h', 'alt', 'shift'), buttons: button('#btn-align-right'), form: { align: 'RIGHT' }, back: key('m', 'mod', 'shift'), other: button('#btn-align-justify') },
  { name: 'line spacing', buttons: list('#linespacing-select', '200'), back: list('#linespacing-select', (c) => c.old.spacing), form: { spacing: 'PERCENT 200' } },
]
/** The fewer formats of the short work. */
const formatsOf = (c) => (c.short ? FORMATS.filter(({ name }) => ['bold', 'strikethrough', 'color', 'larger', 'font', 'right'].includes(name)) : FORMATS)
  .filter(({ name }) => c.rate === 1 || !c.quick || !['larger again', 'smaller', 'left', 'justify'].includes(name))

/**
 * Gives all formats to the selection, one after the other. Gives the change of the document for `spans`, a list of [paragraph, from, to].
 * `block` selects cells. If the cells are not selected after a format with the keys, the person selects them again and uses the buttons.
 */
async function giveFormats(c, buttons, block) {
  const done = []
  c.old = await c.page.evaluate(() => ({ font: document.querySelector('#font-name')?.value, spacing: document.querySelector('#linespacing-select')?.value }))
  for (const one of formatsOf(c)) {
    const way = () => ((buttons && one.buttons) || one.keys || one.buttons)(c)
    const still = block && !buttons && (async () => (await c.me.marks()).cells.length > 0)
    let time = await c.step('format', await way(), { limit: 15000, name: one.name, still })
    if (time === null) {
      c.cannot('format a block of cells with the keys')
      buttons = true
      await block()
      time = await c.step('format', await way(), { limit: 15000, name: one.name })
    }
    if (time !== undefined) done.push(one)
  }
  const values = { text: c.text, highlight: c.highlight }
  return {
    done,
    change: (spans) => { for (const { look: change, form } of done) for (const [para, from, to] of spans) { if (change) look(para, from, to, (old) => change(old, values)); if (form) para.form = { ...para.form, ...form } } },
  }
}
const takeBack = async (c, done) => {
  for (const one of done.toReversed()) {
    if (one.back === false) continue
    const act = await (one.back ?? one.keys ?? one.buttons)(c)
    // After a choice in a list, the keys can go to the list and not to the document. Then a person takes the button.
    const still = one.other && (() => c.page.evaluate(() => document.activeElement?.tagName !== 'SELECT'))
    if (await c.step('take back', act, { limit: still ? 1000 : 15000, still }) !== null) continue
    c.cannot('use the keys after a choice in the list of the line spacing')
    await c.step('take back', await one.other(c), { limit: 15000 })
  }
}

/** Selects a text. Each way is one that a person uses. The next way comes if the program does not select with the first one. */
const SELECT = {
  async word(c, text) {
    const { middle, start } = await c.me.find(text)
    await c.step(undefined, () => c.me.click(start.x, start.y), { shows: ['caret'] })
    if (await tries(c, () => c.me.click(middle.x, middle.y, 2))) return
    c.cannot('select a word with a double click')
    await c.me.click(start.x, start.y)
    await c.step('select', () => c.me.times(text.length, 'ArrowRight', 'shift'), { shows: ['marks'], several: true })
  },
  async letters(c, text) {
    await caret(c, text)
    await c.step('select', () => c.me.times(text.length, 'ArrowRight', 'shift'), { shows: ['marks'], several: true })
  },
  async drag(c, text, last = text) {
    const two = await c.me.find(last.text ?? last)
    const one = last === text ? two : await c.me.find(text)
    const { start } = one
    const to = last.text ? { x: two.start.x + last.right, y: two.start.y + last.below } : two.end
    const end = { x: to.x, y: to.y + two.scrolled - one.scrolled }
    const view = await c.me.view()
    const bottom = view.y + view.height - 40
    if (end.y < bottom) return c.step('select', () => c.me.drag(start, end), { shows: ['marks'], several: true })
    // The end is not in the window. So the person clicks at the start, turns the wheel, and clicks at the end with Shift.
    await c.me.click(start.x, start.y)
    for (let now = one.scrolled, i = 0; end.y > bottom && i < 9; i++) {
      await c.me.wheel(end.y - view.y - view.height / 2)
      const next = await c.me.still()
      end.y -= next - now
      now = next
    }
    await c.step('select', () => c.me.click(end.x, end.y, 1, 'shift'), { shows: ['marks'], several: true })
  },
  /** The paragraph that starts with the first text and ends with the last one. */
  async paragraph(c, text, last) {
    const { middle } = await c.me.find(text)
    if (await tries(c, () => c.me.click(middle.x, middle.y, 3))) return
    c.cannot('select a paragraph with a triple click')
    await SELECT.drag(c, text, last)
  },
}
async function tries(c, act) {
  const time = await c.me.step(act, { shows: ['marks'], limit: 400 })
  const { text, cells } = await c.me.marks()
  if (time === undefined || !(text.length || cells.length)) return false
  c.note('select', time)
  return true
}

async function formatText(c) {
  const { word, sentence, paragraphs, last } = PLACES.press
  await c.open(DOCUMENTS.press)
  const whole = (text) => (doc) => { const { para } = place(doc, text); return [[para, 0, para.text.length]] }
  const part = (text) => (doc) => { const { para, at, end } = place(doc, text); return [[para, at, end]] }
  // The notes in the paragraphs are no part of the text, so the mouse starts and ends at a letter.
  const from = (text, end) => (doc) => { const { para, at } = place(doc, text); return [[para, at, end ? place(doc, end).end : para.text.length]] }
  const three = (doc) => paragraphs.flatMap((text, i) => (i ? whole(text) : from(text))(doc))
  const work = [
    [1, 'a word', () => SELECT.word(c, word), part(word), false],
    [2, 'a sentence, with the keys', () => SELECT.letters(c, sentence), part(sentence), true],
    [0, 'a sentence, with the mouse', () => SELECT.drag(c, sentence), part(sentence), true],
    [1, 'a paragraph', () => SELECT.paragraph(c, paragraphs[0], sentence.slice(-14)), from(paragraphs[0], sentence), false],
    [1, 'three paragraphs', () => SELECT.drag(c, paragraphs[0], last), three, true],
  ].filter(([level, what]) => (c.kept ? what === 'three paragraphs' : c.full ? level < 2 || c.rate === 1 : level === 1))
  for (const [, what, select, spans, buttons] of work) {
    await select()
    await formatAndBack(c, what, spans, buttons, takeBack)
  }
  if (!c.kept) await c.keep('all formats taken back')
}
/** Gives the formats, looks at a saved file, and takes the formats away. */
async function formatAndBack(c, what, spans, buttons, back, block) {
  const { done, change } = await giveFormats(c, buttons, block)
  let old
  c.change((doc) => {
    const list = spans(doc)
    old = list.map(([para]) => [para, para.runs, para.form])
    change(list)
  })
  await c.keep(`the formats of ${what}`, { seen: false })
  if (c.kept) return
  await back(c, done)
  await c.me.press('ArrowRight')
  c.change(() => { for (const [para, runs, form] of old) Object.assign(para, { runs, form }) })
}

const inside = (cells) => cells.flatMap((cell) => cell.paragraphs.map((para) => [para, 0, para.text.length]))
async function formatTable(c) {
  const { me } = c
  const { row, word, paragraph, cell } = PLACES.study
  await c.open(DOCUMENTS.study)
  const table = (doc) => tableWith(doc, row).table
  const undo = async (c, done) => { for (let i = 0; i < done.length; i++) await c.step('undo', () => me.press('z', 'mod'), { limit: 15000 }) }
  const inCell = async (text) => { const { start } = await me.find(text); await me.click(start.x + 4, start.y); await me.rest(150) }
  /** Selects cells with F5 and the arrows, as HWP does. */
  const block = (text, right, down) => async () => {
    await inCell(text)
    await me.press('F5')
    await me.press('F5')
    await c.step('select', async () => { await me.times(right, 'ArrowRight'); await me.times(down, 'ArrowDown') }, { shows: ['marks'], several: true })
  }
  const cells = (rows, columns) => (doc) => inside(table(doc).cells.filter((one) => rows.includes(one.row) && columns.includes(one.column)))
  const part = (text, last = text) => (doc) => { const { para, at } = place(doc, text); return [[para, at, place(doc, last).end]] }
  const work = [
    [1, 'a word in a cell', () => SELECT.word(c, word), part(word), false],
    [0, 'a paragraph in a cell', () => SELECT.paragraph(c, ...paragraph), part(...paragraph), true],
    [2, 'all text of a cell', async () => { await inCell(cell[0]); await c.step('select', () => me.press('a', 'mod'), { shows: ['marks'] }) }, cells([2], [1]), true],
    [0, '3 x 3 cells', block(row, 2, 2), cells([2, 3, 4], [0, 1, 2]), false, true],
    [1, 'a row', block(row, 2, 0), cells([2], [0, 1, 2]), false, true],
    [2, 'a table', async () => { await inCell(row); await me.times(2, 'F5'); await c.step('select', () => me.press('F5'), { shows: ['marks'] }) }, cells([0, 1, 2, 3, 4], [0, 1, 2]), true, true],
  ].filter(([level, what]) => (c.kept ? what === 'a row' : c.full ? level < 2 || c.rate === 1 : level === 1))
  for (const [, what, select, spans, buttons, block] of work) {
    await select()
    await formatAndBack(c, what, spans, buttons, undo, block && select)
    if (!block) continue
    await select()
    await formatCells(c, what, (doc) => spans(doc) && table(doc).cells.filter((cell) => spans(doc).some(([para]) => cell.paragraphs.includes(para))))
    if (c.kept) return
    await undo(c, [1, 2])
    await me.times(2, 'Escape')
  }
  await c.keep('all formats of the table taken back')
}
/** The fill color and the place of the text from top to bottom, with the windows of the editor. */
async function formatCells(c, what, cells) {
  const { me, page } = c
  const ok = async (act) => { const at = await page.evaluate(act); await c.step('format', () => me.click(at.x, at.y), { name: 'cells' }) }
  await me.menu('table:border-each')
  await page.waitForSelector('.tcp-border-bg-dialog', { visible: true, timeout: 5000 })
  await ok(() => {
    const window = document.querySelector('.tcp-border-bg-dialog')
    const seen = (query) => [...window.querySelectorAll(query)].filter((one) => one.offsetWidth)
    window.querySelectorAll('.dialog-tab')[1].click()
    seen('input[type=radio]')[1].click()
    const [field] = seen('input[type=color]')
    field.value = '#ffe699'
    for (const kind of ['input', 'change']) field.dispatchEvent(new Event(kind, { bubbles: true }))
    const box = window.querySelector('.dialog-btn-primary').getBoundingClientRect()
    return { x: box.x + box.width / 2, y: box.y + box.height / 2 }
  })
  await me.menu('table:cell-props')
  await page.waitForSelector('.dialog-wrap .dialog-btn-group', { timeout: 5000 })
  await ok(() => {
    const window = [...document.querySelectorAll('.dialog-wrap')].at(-1)
    const tab = [...window.querySelectorAll('.dialog-tab')].find((one) => /^(셀|칸|Cell)/.test(one.textContent))
    tab?.click()
    const group = [...window.querySelectorAll('.dialog-btn-group')].find((one) => one.offsetWidth && one.children.length === 3)
    group.children[2].click()
    const box = window.querySelector('.dialog-btn-primary').getBoundingClientRect()
    return { x: box.x + box.width / 2, y: box.y + box.height / 2 }
  })
  let old
  c.change((doc) => { old = cells(doc).map((cell) => [cell, cell.fill, cell.place]); for (const [cell] of old) Object.assign(cell, { fill: { ...cell.fill, color: '#FFE699' }, place: 'BOTTOM' }) })
  await c.keep(`the fill and the place of ${what}`, { seen: false, known: [['place the text from top to bottom in all cells of a block, only in the cell with the caret', { places: false }]] })
  if (!c.kept) c.change(() => { for (const [cell, fill, place] of old) Object.assign(cell, { fill, place }) })
}

// ---- 3 Rework

async function rework(c) {
  const { me } = c
  const edit = (act, options) => c.step('edit', act, options)
  const { moved, target, sentence, divided, end, row } = PLACES.law
  await c.open(DOCUMENTS.law)
  // A paragraph goes to another place.
  await SELECT.drag(c, ...moved)
  await edit(() => me.press('x', 'mod'))
  await caret(c, target, true)
  await edit(() => me.press('Enter'))
  await edit(() => me.press('v', 'mod'))
  c.change((doc) => {
    const { para, at } = place(doc, moved[0])
    const copy = structuredClone(para)
    const last = para.text.length
    remove(copy, 0, at)
    remove(para, at, last)
    const { list, index, end } = place(doc, target)
    split(list, index, end)
    Object.assign(list[index + 1], { text: copy.text, runs: copy.runs })
  })
  await c.keep('a paragraph at another place', { seen: false })
  // Two paragraphs come from another program, and a sentence goes.
  await caret(c, end, true)
  await edit(() => me.press('Enter'))
  await clip(c, TEXTS.plain)
  await edit(() => me.paste())
  c.change(typedAt(end, `\n${TEXTS.plain}`, true))
  await SELECT.drag(c, ...sentence)
  await edit(() => me.press('Backspace'))
  c.change((doc) => { const { para, at } = place(doc, sentence[0]); remove(para, at, place(doc, sentence[1]).end) })
  // A paragraph becomes two, one again, and two again.
  await caret(c, divided)
  await edit(() => me.press('Enter'))
  await edit(() => me.press('Backspace'))
  await edit(() => me.press('Enter'))
  c.change((doc) => { const { list, index, at } = place(doc, divided); split(list, index, at) })
  await caret(c, '조사 결과는')
  await edit(() => me.press('Backspace'))
  c.change((doc) => { const { list, index } = place(doc, '조사 결과는'); join(list, index - 1) })
  await c.keep('plain text, and paragraphs that were divided and joined')
  // A new row in a table, with a text in each of its cells.
  await caret(c, row)
  await newRow(c)
  await me.press('ArrowDown')
  await me.press('Tab', 'shift')
  await tryTab(c)
  const texts = ['3-1차 개정', '1993. 11. 30', '2개 업종 추가 (수수료 12.5%)', '총 90개 품목, 1,556개 ✅']
  await c.type('letter', texts.join('\t'))
  c.change((doc) => addRow(tableWith(doc, row).table, row, texts))
  await c.keep('a new row')
  const times = c.pick(10, 5, 4)
  for (let i = 0; i < times; i++) await c.step('undo', () => me.press('z', 'mod'))
  for (let i = 0; i < times; i++) await c.step('redo', () => me.press('z', 'mod', 'shift'))
  await c.keep(`${times} undos and ${times} redos`)
}
/** Adds a row below the caret: Control and Return, or the window of the menu. */
async function newRow(c) {
  const { me, page } = c
  const before = (await me.marks()).caret
  await c.step('edit', () => me.press('Enter', 'control'))
  const after = (await me.marks()).caret
  if (after && Math.abs(after.x - before.x) < 5) return
  c.cannot('add a row with Control and Return')
  await me.press('z', 'mod')
  await me.rest(150)
  await me.menu('table:insert-row-col')
  await page.waitForSelector('.dialog-wrap input[value=row-below]', { visible: true, timeout: 3000 })
  const { x, y } = await page.evaluate(() => {
    const choice = document.querySelector('.dialog-wrap input[value=row-below]')
    choice.click()
    const box = choice.closest('.dialog-wrap').querySelector('.dialog-btn-primary').getBoundingClientRect()
    return { x: box.x + box.width / 2, y: box.y + box.height / 2 }
  })
  await c.step('edit', () => me.click(x, y))
}
/** A new row below the one with this text. Its cells look like those above them. */
function addRow(table, text, texts) {
  const { row } = table.cells.find((one) => one.paragraphs.some((para) => para.text.includes(text)))
  const below = table.cells.filter((one) => one.row > row)
  const same = table.cells.filter((one) => one.row === row)
  for (const one of below) one.row++
  const fresh = same.map((cell, i) => ({ ...cell, row: row + 1, paragraphs: [{ ...cell.paragraphs[0], text: '', runs: [], end: cell.paragraphs[0].runs[0]?.look ?? cell.paragraphs[0].end, objects: [], wanted: texts[i] }] }))
  for (const cell of fresh) insert(cell.paragraphs[0], 0, cell.paragraphs[0].wanted)
  table.cells.splice(table.cells.indexOf(same.at(-1)) + 1, 0, ...fresh)
  table.rows++
}

// ---- 4 A long session

async function session(c) {
  const { me, page } = c
  const edit = (act, options) => c.step('edit', act, options)
  const { end, rows } = PLACES.report
  await c.open(DOCUMENTS.report)
  await caret(c, end, true)
  const sentences = [...TEXTS.english.slice(1), ...TEXTS.korean]
  const from = Date.now()
  // A test does the same work on each computer, so it counts the paragraphs and not the time.
  const more = (n) => (c.short ? n <= 3 : Date.now() - from < c.pick(180000, 14000))
  let last = end
  await c.whole(async () => {
    for (let n = 1; more(n); n++) {
      // A new paragraph below the last one, with a format for some of its words. Each second one has a heading and an empty line above it.
      const script = `${n}) ${sentences[(n * 3) % sentences.length].trimEnd()}`
      const before = last
      const typed = await c.type('letter', `${n % 2 ? '' : `\n\n${TEXTS.heads.korean}`}\n${script}`)
      const mine = last = typed.split('\n').at(-1)
      c.change(typedAt(before, typed, true))
      await me.times(4, 'ArrowLeft')
      await me.times(10, 'ArrowLeft', 'shift')
      await me.rest(60)
      const [keys, change] = [[['b', 'mod'], { bold: true }], [['i', 'mod'], { italic: true }], [['u', 'mod'], { underline: 'BOTTOM' }]][n % 3]
      await c.step('format', () => me.press(...keys))
      // An emoji is one letter for the arrow keys, and two in the text.
      const [first, past] = [-14, -4].map((at) => [...mine].slice(0, at).join('').length)
      c.change((doc) => { const { para } = place(doc, mine); look(para, first, past, () => change) })
      if (n % 2 === 0) {
        await edit(() => me.press('z', 'mod'))
        await edit(() => me.press('z', 'mod', 'shift'))
      }
      if (n % 4 === 1) {
        await around(c, 3, 1500)
      }
      const text = n % 3 === 2 && rows[(n - 2) / 3]
      if (text) {
        // A note in the table of page 145. Each row gets one.
        await caret(c, text)
        await me.press('Tab')
        const note = await c.type('letter', `${n} 확인`)
        c.change((doc) => { const { table } = tableWith(doc, text); const { row } = table.cells.find((one) => one.paragraphs[0].text.includes(text)); const [para] = cellAt(table, row, 2).paragraphs; insert(para, para.text.length, note) })
      }
      await caret(c, mine, true)
    }
  })
  await c.keep('the long session')
  c.facts.recovery = await page.evaluate(async () => {
    let count = 0
    for (const { name, version } of await indexedDB.databases()) {
      const base = await new Promise((done, failed) => { const ask = indexedDB.open(name, version); ask.onsuccess = () => done(ask.result); ask.onerror = failed })
      for (const store of base.objectStoreNames) count += await new Promise((done) => { const ask = base.transaction(store).objectStore(store).count(); ask.onsuccess = () => done(ask.result); ask.onerror = () => done(0) })
      base.close()
    }
    return count
  })
}

// ---- 5 The first letter

async function first(c) {
  const { me, page } = c
  for (let i = 0; i < c.pick(3, 1, 1); i++) {
    const times = []
    // The editor asks about changes that are not saved.
    if (i) await me.save()
    times.push(await c.openTimed(DOCUMENTS.report))
    times.push(await c.step('go to the page', () => me.goto(PLACES.report.page), { several: true, quiet: 0 }))
    const { x, y, width, height } = await me.view()
    times.push(await c.step('click', () => me.click(x + width / 2, y + height / 2), { shows: ['caret'], quiet: 0 }))
    times.push(await c.step('first letter', () => me.press('w'), { quiet: 0 }))
    if (!times.includes(undefined)) c.note('all', times.reduce((a, b) => a + b))
    await me.rest()
    await c.type('letter', 'aste is first')
  }
  const seen = await page.evaluate(() => document.querySelector('#sb-page').textContent.match(/\d+/)[0])
  if (Number(seen) !== PLACES.report.printed) c.problem(`The editor shows page ${seen}, and not page ${PLACES.report.printed}`)
  // The person clicked in the middle of the page. The word must be there one time, and nothing else may change.
  c.change((doc, found) => {
    const { index, at, owner, para } = place(found, 'waste is first')
    if (owner) { const { table, n } = tableWith(found, 'waste is first'); void n; const cell = table.cells.find((one) => one.paragraphs.includes(para)); insert(cellAt(tableWith(doc, table.cells[0].paragraphs[0].text).table, cell.row, cell.column).paragraphs[index], at, 'waste is first') } else insert(doc[index], at, 'waste is first')
  })
  await c.keep('the first letter')
}

// ---- 6 Tables

/** Selects the table with this text, and copies it. */
async function copyTable(c, text) {
  const { me } = c
  const { middle } = await me.find(text)
  await me.click(middle.x, middle.y)
  await me.rest(150)
  await me.press('Escape')
  await me.rest(150)
  await me.press('c', 'mod')
  await me.rest(150)
}
/** Puts the caret into an empty paragraph before the one that starts with this text. Gives the place of the text before that. */
async function emptyBefore(c, text) {
  const { start, top } = await c.me.find(text)
  await c.me.click(start.x, start.y)
  await c.me.rest(100)
  await c.me.press('Home')
  await c.me.press('Enter')
  await c.me.press('ArrowLeft')
  await c.me.rest(150)
  return top
}
/** Clicks before one of `count` places with this text. `nth` is 0 for the first one of the document. */
async function caretAt(c, text, nth, count) {
  const tops = []
  for (let i = 0; i < count; i++) tops.push((await c.me.find(text)).top)
  const wanted = tops.toSorted((a, b) => a - b)[nth]
  let one
  for (let i = 0; i < count; i++) { one = await c.me.find(text); if (Math.abs(one.top - wanted) < 3) break }
  await c.me.click(one.start.x, one.start.y)
  await c.me.rest(100)
}
/**
 * Pastes before a text, types a letter in the new table, takes both back and does them again. `copied` gives the paragraphs that the
 * document must have then. `text` is in the new table, and it is the one of `count` such texts with the number `nth`. `other` says that
 * the table comes from another document. `inside` says that the new table is in a cell. The editors do not find its text, so the person
 * clicks on the table: above the text below, or on this text if the table covers it.
 */
async function pasteHere(c, { what, before, copied, text, nth = 0, count = 1, other, inside, long }) {
  const { me } = c
  const top = await emptyBefore(c, before)
  await c.step('paste', () => me.press('v', 'mod'), { limit: 60000, quiet: 250, name: what })
  await c.shot(`pasted ${what}`)
  let covered = false
  c.change((doc) => { const { list, index } = place(doc, before); list.splice(index, 0, ...structuredClone(copied)) })
  if (inside) {
    const { start, top: now } = await me.find(before)
    covered = now - top < 60
    if (covered) c.cannot(COVERED)
    if (covered) await me.click(start.x + 20, start.y + 40)
    else await clickAbove(me, start)
    await me.press('Home')
  } else if (count > 1) await caretAt(c, text, nth, count)
  else await caret(c, text)
  // The letter must be in the new table. Its paragraph is the one that the person saw there.
  const inTable = (paragraphs) => { const { list, index } = place(paragraphs, before); return [...every([list[index - 1]])].map((one) => one.para) }
  const letterIn = (paragraphs) => inTable(paragraphs).findIndex((para, i) => i > 0 && para.text.startsWith('Q'))
  // If the new table lies over the text of its cell, a click on it can go to this text. Then the letter is there, and its time does not count.
  let below = false
  const still = async () => { below = letterIn(await c.contentOf((await me.save()).bytes)) < 0; return !below }
  await c.step('letter in the new table', () => me.press('Q'), inside ? { still } : {})
  if (below) c.cannot('set the caret in a large table that it pasted into a cell. The click goes to the text below the table')
  c.change((doc, found) => {
    if (!inside) { const { para, at } = place(doc, text, nth); return insert(para, at, 'Q') }
    const at = letterIn(found)
    if (at >= 0) return insert(inTable(doc)[at], 0, 'Q')
    if (!below) return c.problem(`${what}: the letter is not in the new table`)
    const now = [...every(found)].map((one) => one.para.text)
    for (const [i, { para }] of [...every(doc)].entries()) if (now[i] !== para.text && now[i]?.replace('Q', '') === para.text) return insert(para, now[i].indexOf('Q'), 'Q')
  })
  for (let i = 0; i < 2; i++) await c.step('undo', () => me.press('z', 'mod'), { limit: 60000 })
  for (let i = 0; i < 2; i++) await c.step('redo', () => me.press('z', 'mod', 'shift'), { limit: 60000 })
  await c.keep(`the paste of ${what}`, { empty: false, seen: !covered, over: inside && COVERED, cut: inside ? 'show all of a table of a full page in a cell. Its end is below the paper' : other && long && 'divide a table of three pages that comes from another document. Its end is below the paper', known: other ? [[FOREIGN, LOOSE], [NOTES, { ...LOOSE, letters: true }], [RAISED, { ...LOOSE, letters: true, raised: false }], [LATIN, { ...LOOSE, letters: true, raised: false, exact: false }]] : [] })
}
/** Clicks on the table above a text. There can be an empty space between them, and a click there puts the caret into the text. */
async function clickAbove(me, { x, y }) {
  const { y: top } = await me.view()
  for (const more of [0, 250]) {
    const from = await me.still()
    if (more) await me.wheel(-more)
    y += from - await me.still()
    for (let up = 26; y - up > top + 20; up += 40) {
      await me.click(x + 20, y - up)
      await me.rest(100)
      const { caret } = await me.marks()
      if (caret && caret.y + caret.height / 2 < y - 15) return
    }
  }
  throw new Error('There is no table above the text')
}
const LOOSE = { borders: false, sizes: false, places: false, fills: false }
const LATIN = 'keep the exact size and the font of the Latin letters of a table that comes from another document'
const RAISED = 'keep superscript letters of a table that comes from another document'
const NOTES = 'keep the notes of a text that comes from another document. Each note becomes a new line'
const COVERED = 'paste a table into a cell. The cell does not grow, and the table covers its text'
const FOREIGN = 'keep the lines, widths, fills and places of the cells of a table that comes from another document'
/** The paragraph of a table in a file, as the clipboard has it. */
const copyOf = async (c, file, text) => { const { para } = tableWith(await c.contentOf(file), text); return [{ ...para, text: '', runs: [] }] }

/**
 * Copies a table of a real document, and pastes it at each of the places: [what, the document if it is another one, the text
 * below, the number of the new table in the document, and how many of them it has then]. */
const tables = ({ file, text, what, long }, places) => async (c) => {
  const copied = await copyOf(c, file.path, text)
  await c.open(file)
  await copyTable(c, text)
  for (const [place, other, before, nth, count] of places(c)) {
    if (other) await c.open(other)
    await pasteHere(c, { what: `${what} ${place}`, before, copied, text, nth, count, other: Boolean(other), long, inside: place === 'into a cell' })
  }
}
const { insurance, form, trip } = PLACES
const SMALL = { file: DOCUMENTS.insurance, text: insurance.table, what: 'a table of 5 x 8 cells' }
const RICH = { file: DOCUMENTS.form, text: form.rich, what: 'a table with a picture and tables in it' }
const LARGE = { file: DOCUMENTS.trip, text: trip.table, what: 'a table of three pages', long: true }
const few = (c) => c.quick && c.rate > 1
const smallPlaces = (c) => [['below itself', undefined, insurance.below, 1, 2],
  ...(few(c) ? [] : [['into a cell', undefined, insurance.inCell, 2, 3], ['into the press release', DOCUMENTS.press, PLACES.press.before]]),
  ...(c.full ? [['into the report of 214 pages', DOCUMENTS.law, PLACES.law.before]] : [])]
const richPlaces = (c) => [['below itself', undefined, form.below, 1, 2], ...(few(c) ? [] : [['into a cell', undefined, form.inCell, 0, 3], ['into the press release', DOCUMENTS.press, PLACES.press.before]])]
const largePlaces = (c) => [['below itself', undefined, trip.below, 1, 2], ...(c.full ? [['into the report of 252 pages', DOCUMENTS.report, PLACES.report.end]] : [])]

async function tablesPart(c) {
  const { me } = c
  // A block of cells goes over other cells of the same table.
  const { from, over } = PLACES.research
  await c.open(DOCUMENTS.research)
  const block = async (text) => {
    const { start } = await me.find(text)
    await me.click(start.x + 4, start.y)
    await me.rest(150)
    await me.times(2, 'F5')
    await me.press('ArrowRight')
    await me.press('ArrowDown')
    await me.rest(100)
  }
  await block(from)
  await me.press('c', 'mod')
  await me.times(2, 'Escape')
  await block(over)
  await c.step('paste', () => me.press('v', 'mod'), { name: 'a block of cells', limit: 60000 })
  await c.shot('pasted cells')
  c.change((doc, found) => {
    const { table } = tableWith(doc, from)
    const other = tableWith(found, from).table
    if (cellAt(other, 4, 1).paragraphs.some((para) => para.objects.length)) {
      c.cannot('paste cells over other cells. They become a table in one cell')
      c.forget('paste', 'paste: a block of cells', 'undo', 'redo')
      cellAt(table, 4, 1).paragraphs = structuredClone(cellAt(other, 4, 1).paragraphs)
      return
    }
    for (const row of [1, 2]) for (const column of [1, 2]) { const { paragraphs, fill, place } = structuredClone(cellAt(table, row, column)); Object.assign(cellAt(table, row + 3, column), { paragraphs, fill, place }) }
  })
  await c.step('undo', () => me.press('z', 'mod'))
  await c.step('redo', () => me.press('z', 'mod', 'shift'))
  await c.keep('a block of cells')
  if (c.quick && !c.kept) return
  // A part of the press release goes into the study: text with notes, two tables and two pictures.
  const { press, study } = PLACES
  const source = await c.contentOf(DOCUMENTS.press.path)
  const copied = source.slice(place(source, press.from).index, place(source, press.to).index + 1)
  await c.open(DOCUMENTS.press)
  await SELECT.drag(c, press.from, press.to)
  await me.press('c', 'mod')
  await me.rest(150)
  await c.open(DOCUMENTS.study)
  await pasteHere(c, { what: 'text with notes, two tables and two pictures', before: study.before, copied, text: press.to, other: true })
}

// ---- 7 A table of photos

const photoTable = (file, before) => async (c) => {
  const { me, page } = c
  const [rows, columns] = c.short ? [3, 4] : [10, 4]
  const total = rows * columns
  const photos = await photosOf(page, total + 2, ...(c.short ? [480, 360] : [1600, 1200]))
  const captions = Array.from({ length: total }, (_, i) => TEXTS.caption(i + 1))
  // The quick work starts with a table that has photos in all cells except the first five and the last five.
  const mine = c.quick ? [...Array(5).keys(), ...Array.from({ length: 5 }, (_, i) => total - 5 + i)] : [...Array(total).keys()]
  if (c.quick) {
    await c.open(await photoFile(c.folder, photos, { rows, columns, empty: mine, caption: TEXTS.caption, file, before }))
    await caret(c, captions[5])
    await me.times(5, 'Tab', 'shift')
  } else {
    await c.open(file)
    await emptyBefore(c, before)
    await newTable(c, rows, columns)
    await c.start()
  }
  const copy = (photo) => me.clipboard({ url: me.server.add(path.basename(photo.file), photo.file), name: path.basename(photo.file), type: photo.type === 'png' ? 'image/png' : 'image/jpeg' })
  // The caret of the next cell shows how wide a cell is on the screen.
  const one = (await me.marks()).caret
  await me.press('Tab')
  await me.rest(60)
  const wide = (await me.marks()).caret.x - one.x
  await me.press('Tab', 'shift')
  await me.rest(60)
  const done = []
  for (const [n, i] of mine.entries()) {
    if (c.quick && n === 5) { await caret(c, captions[i - 1]); await me.press('Tab'); await me.rest(60) }
    await copy(photos[i])
    const old = (await me.marks()).caret
    const time = await c.step('photo', () => me.paste(), { shows: ['picture'], limit: 30000, quiet: 60 })
    const now = (await me.marks()).caret
    if (!now || now.x < old.x - 5 || now.x > old.x + wide * 0.99) {
      c.cannot('paste a photo into a cell. The photo is as wide as the page and lies over the table, and the caret leaves the cell')
      c.forget('photo')
      return
    }
    const letters = c.count('caption letter')
    await c.type('caption letter', `\n${captions[i]}`, n < 5 || n >= mine.length - 5 ? undefined : FAST)
    done.push({ cell: i + 1, photo: time, letter: c.middle('caption letter', letters) })
    if (n < mine.length - 1) await me.press('Tab')
  }
  await c.shot(`photos ${total}`)
  c.facts.cells = [...done.slice(0, 5), ...done.slice(-5)]
  c.facts.worst = done.reduce((a, b) => ((b.photo ?? 0) > (a.photo ?? 0) ? b : a))
  c.facts.memory = await c.memory()
  const tableOf = (doc, nth = 0) => { const list = doc.slice(0, place(doc, before).index).flatMap((para) => para.objects).filter((one) => one.kind === 'table'); return list.at(-1 - nth) }
  /** The size of a photo in its cell is a choice of the program, but it must not be wider than the cell. */
  const putPhoto = (i, photo) => (doc, found) => {
    const [table, other] = [tableOf(doc), tableOf(found)]
    const cell = cellAt(table, Math.floor(i / columns), i % columns)
    const picture = cellAt(other, cell.row, cell.column)?.paragraphs.flatMap((one) => one.objects).find((one) => one.kind === 'picture')
    if (picture && picture.width > cell.width) c.problem(`The photo of cell ${i + 1} is wider than its cell`)
    return { para: cell.paragraphs[0], cell, object: { kind: 'picture', bytes: signOf(photo.bytes), width: picture?.width, height: picture?.height } }
  }
  c.change((doc, found) => {
    for (const i of mine) {
      const { para, cell, object } = putPhoto(i, photos[i])(doc, found)
      cell.paragraphs = [{ ...para, text: '', runs: [], objects: [object] }, { ...para, text: '', runs: [], objects: [] }]
      insert(cell.paragraphs[1], 0, captions[i], para.end)
    }
  })
  const save = await c.keep('the photos', { pictures: true })
  c.note('save', save.time)
  c.facts.size = Math.round(save.size / 2 ** 20)
  const other = await c.keep('the photos in HWPX', { how: () => me.saveAs('file:save-as-hwpx'), pictures: true })
  c.note('save as HWPX', other.time)
  await c.openTimed({ path: save.write(), pages: file.pages })
  // The person looks through the pages, and corrects some things.
  await caret(c, captions[0])
  await around(c, 4, 700)
  const row = Math.floor(rows / 2)
  const cellOf = (n) => row * columns + n
  // The steps that the person takes back later. The full work has ten of them.
  let steps = 0
  const edits = c.pick(2, 1, 1)
  for (let n = 0; n < edits; n++) {
    const text = captions[cellOf(1 + n)]
    await caret(c, text)
    c.change((doc) => { const { para, at } = place(doc, text); insert(para, at, '확인 ') })
    await c.type('caption letter', '확인 ')
    steps++
  }
  for (let n = 0; n < edits; n++) {
    await caret(c, captions[(row + n) * columns].slice(0, 12))
    await me.times(2, 'F5')
    await c.step('select', () => me.times(columns - 1, 'ArrowRight'), { shows: ['marks'], several: true })
    await c.step('format', () => me.press('b', 'mod'))
    await c.step('format', () => me.press('c', 'alt', 'shift'))
    await me.times(2, 'Escape')
    c.change((doc) => { for (const cell of tableOf(doc).cells.filter((one) => one.row === row + n)) for (const para of cell.paragraphs) { look(para, 0, para.text.length, () => ({ bold: true })); para.form = { ...para.form, align: 'CENTER' } } })
    steps += 2
  }
  await c.keep('two corrected captions, and rows that are bold and in the middle', { pictures: true })
  // A row can have its photos at the end of a page and its captions on the next one. The person takes a row that is on one page.
  const tops = []
  for (let r = 0; r < row; r++) tops.push((await me.find(captions[r * columns])).top)
  const high = Math.min(...tops.slice(1).map((top, r) => top - tops[r]))
  const onePage = [...tops.keys()].filter((r) => !r || tops[r] - tops[r - 1] < high + 60).reverse()
  for (let n = 0; n < edits; n++) {
    // A click on the photo above the caption selects it.
    const i = onePage[n] * columns
    await copy(photos[total + n])
    const { start } = await me.find(captions[i])
    await me.click(start.x + wide / 3, start.y - 40)
    await me.rest(200)
    await c.step('edit', () => me.press('Delete'))
    await me.rest(60)
    const now = (await me.marks()).caret
    if (!now || Math.abs(now.x - start.x) > wide || Math.abs(now.y - start.y) > wide) {
      c.cannot('leave the caret in the cell after Delete removes a photo. The caret goes below the table')
      await caret(c, captions[i])
      await me.press('ArrowUp')
      await me.rest(60)
    }
    await c.step('photo', () => me.paste(), { shows: ['picture'], limit: 30000, quiet: 60 })
    c.change((doc, found) => { const { para, object } = putPhoto(i, photos[total + n])(doc, found); para.objects = [object] })
    steps += 2
  }
  for (let n = 0; n < steps; n++) await c.step('undo', () => me.press('z', 'mod'), { limit: 60000 })
  for (let n = 0; n < steps; n++) await c.step('redo', () => me.press('z', 'mod', 'shift'), { limit: 60000 })
  await c.keep(`other photos, ${steps} undos and ${steps} redos`, { pictures: true })
  if (c.quick && c.rate > 1) return
  await copyTable(c, captions[1])
  await emptyBefore(c, before)
  await c.step('paste', () => me.press('v', 'mod'), { limit: 60000, quiet: 250, name: 'the table of photos below itself' })
  await c.shot(`pasted photos ${total}`)
  c.change((doc) => { const { list, index } = place(doc, before); const para = list.slice(0, index).findLast((one) => one.objects.some((object) => object.kind === 'table')); list.splice(index, 0, { ...structuredClone(para), text: '', runs: [] }) })
  await c.step('undo', () => me.press('z', 'mod'), { limit: 60000 })
  await c.step('redo', () => me.press('z', 'mod', 'shift'), { limit: 60000 })
  await c.keep('the table of photos below itself', { empty: false, pictures: true })
}

const AUTOSAVE = { autosave: { recoveryEnabled: true, recoveryIntervalMinutes: 1, idleSaveEnabled: false, idleDelaySeconds: 10 } }
/**
 * `seconds` is how long the full part needs at the normal speed, and `slow` how long the short part needs with the slow processor. Both are
 * the times of the slower program. `quick` is a part of the quick case, and it also runs with the slow processor. `small` always does the
 * quick work, because another part does all of it.
 */
export const PARTS = [
  { name: 'session', quick: true, scene: 'session', seconds: 195, slow: 35, settings: AUTOSAVE, run: session },
  { name: 'write-new', scene: 'write', seconds: 60, run: writeNew },
  { name: 'write-report', quick: true, scene: 'write', seconds: 92, slow: 76, run: writeReport },
  { name: 'write-columns', scene: 'write', seconds: 49, run: writeColumns },
  { name: 'write-cell', scene: 'write', seconds: 36, run: writeCell },
  { name: 'write-table', scene: 'write', seconds: 27, run: writeTable },
  { name: 'format-text', scene: 'format', seconds: 45, run: formatText },
  { name: 'format-table', quick: true, scene: 'format', seconds: 74, slow: 45, run: formatTable },
  { name: 'rework', quick: true, scene: 'rework', seconds: 41, slow: 94, run: rework },
  { name: 'first', quick: true, scene: 'first', seconds: 20, slow: 25, run: first },
  { name: 'tables-small', quick: true, scene: 'tables', seconds: 30, slow: 14, run: tables(SMALL, smallPlaces) },
  { name: 'tables-rich', scene: 'tables', seconds: 25, run: tables(RICH, richPlaces) },
  { name: 'tables-large', scene: 'tables', seconds: 27, run: tables(LARGE, largePlaces) },
  { name: 'tables-part', scene: 'tables', seconds: 18, run: tablesPart },
  { name: 'photos-plan', quick: true, small: true, scene: 'photos', seconds: 60, slow: 66, run: photoTable(DOCUMENTS.plan, PLACES.plan.photos) },
  { name: 'photos-report', scene: 'photos', seconds: 131, run: photoTable(DOCUMENTS.report, PLACES.report.photos) },
]

if (process.argv[1] === fileURLToPath(import.meta.url)) console.log(JSON.stringify({ speed: { words: WORDS, pace: PACE, fast: FAST }, scripts: scripts(), texts: { ...TEXTS, captions: Array.from({ length: 42 }, (_, i) => TEXTS.caption(i + 1)) }, places: PLACES, main: MAIN, files: Object.fromEntries(Object.entries(DOCUMENTS).map(([name, one]) => [name, path.relative(ROOT, one.path)])) }))
