// Reads a saved document: its text, its formats, its tables and its pictures. The engine of the same program opens the file first, so
// this is what a person gets who opens it again. It runs in Node.js.
import { createHash } from 'node:crypto'
import fs from 'node:fs'
import path from 'node:path'
import zlib from 'node:zlib'
import { pathToFileURL } from 'node:url'

const engines = new Map()
/** The engine of a package. A check of the work does not need the widths of the letters in the browser. */
export async function engineOf(folder) {
  if (!engines.has(folder)) {
    const m = await import(pathToFileURL(path.join(folder, 'rhwp.js')))
    m.initSync({ module: fs.readFileSync(path.join(folder, 'rhwp_bg.wasm')) })
    globalThis.measureTextWidth ??= (font, text) => text.length * 8
    engines.set(folder, m)
  }
  return engines.get(folder)
}

/** The files in a ZIP. */
function unzip(bytes) {
  const data = Buffer.from(bytes.buffer, bytes.byteOffset, bytes.byteLength)
  const files = new Map()
  const end = data.lastIndexOf(Buffer.from([0x50, 0x4b, 5, 6]))
  let at = data.readUInt32LE(end + 16)
  for (let i = data.readUInt16LE(end + 10); i > 0; i--) {
    const [method, size, name, extra, note, from] = [data.readUInt16LE(at + 10), data.readUInt32LE(at + 20), data.readUInt16LE(at + 28), data.readUInt16LE(at + 30), data.readUInt16LE(at + 32), data.readUInt32LE(at + 42)]
    const start = from + 30 + data.readUInt16LE(from + 26) + data.readUInt16LE(from + 28)
    const packed = data.subarray(start, start + size)
    files.set(data.toString('utf8', at + 46, at + 46 + name), () => (method ? zlib.inflateRawSync(packed) : packed))
    at += 46 + name + extra + note
  }
  return files
}

const SIGNS = { amp: '&', lt: '<', gt: '>', quot: '"', apos: "'" }
const plain = (text) => text.replace(/&(#x?[\da-f]+|\w+);/gi, (whole, sign) => (sign[0] !== '#' ? SIGNS[sign] ?? whole
  : String.fromCodePoint(sign[1] === 'x' ? parseInt(sign.slice(2), 16) : Number(sign.slice(1)))))
const valueIn = (attributes, name) => { const at = attributes.indexOf(` ${name}="`); if (at < 0) return undefined; const from = at + name.length + 3; return attributes.slice(from, attributes.indexOf('"', from)) }
/** Each tag of an XML text: its name, its attributes, and if it opens, closes or both. */
function* tags(xml) {
  let at = xml.indexOf('<')
  while (at >= 0) {
    const end = xml.indexOf('>', at)
    const closes = xml[at + 1] === '/'
    const alone = xml[end - 1] === '/'
    const inside = xml.slice(at + (closes ? 2 : 1), alone ? end - 1 : end)
    const space = inside.indexOf(' ')
    const next = xml.indexOf('<', end)
    yield { name: (space < 0 ? inside : inside.slice(0, space)).replace(/^\w+:/, ''), more: space < 0 ? '' : inside.slice(space), closes, alone, text: next > end + 1 ? xml.slice(end + 1, next) : '' }
    at = next
  }
}

/** The looks of letters, the forms of paragraphs and the borders, as short texts that a person can compare. */
function stylesOf(header) {
  const fonts = {}, looks = [], forms = [], fills = {}
  let font, look, form, fill, id, strict = 0
  for (const { name, more, closes, alone } of tags(header)) {
    const value = (key) => valueIn(more, key)
    if (name === 'fontface' && !closes) { font = value('lang'); fonts[font] = {} }
    else if (name === 'font' && !closes && font) fonts[font][value('id')] = value('face')
    else if (name === 'charPr') {
      if (closes) { looks[id] = look; look = undefined } else { id = Number(value('id')); look = { size: Number(value('height')) / 100, color: value('textColor'), shade: value('shadeColor') } }
    } else if (look && !closes) {
      if (name === 'fontRef') { look.font = fonts.HANGUL?.[value('hangul')]; look.latin = fonts.LATIN?.[value('latin')] }
      else if (name === 'bold' || name === 'italic' || name === 'supscript' || name === 'subscript') look[name] = true
      else if (name === 'underline' && value('type') !== 'NONE') look.underline = value('type')
      else if (name === 'strikeout' && value('shape') !== 'NONE') look.strike = value('shape')
    } else if (name === 'paraPr') {
      if (closes) { forms[id] = form; form = undefined } else { id = Number(value('id')); form = {} }
    } else if (form && !closes) {
      if (name === 'align') form.align = value('horizontal')
      else if (name === 'lineSpacing') form.spacing ??= `${value('type')} ${value('value')}`
    } else if (name === 'borderFill') {
      if (closes) { fills[id] = fill; fill = undefined } else { id = Number(value('id')); fill = { borders: [] } }
    } else if (fill && !closes) {
      if (/^(left|right|top|bottom)Border$/.test(name)) fill.borders.push(value('type') === 'NONE' ? '-' : `${value('type')} ${value('width')} ${value('color')}`)
      else if (name === 'winBrush') fill.color = value('faceColor')
    }
  }
  for (const one of looks) if (one && (one.shade === '#FFFFFFFF' || one.shade === 'none' || one.shade?.toUpperCase() === '#FFFFFF')) one.shade = undefined
  return { looks, forms, fills }
}

/** The paragraphs of a section. A paragraph has its text, its runs, and its tables, pictures and other objects: `at` is the letter after the object. */
function paragraphsOf(xml, { looks, forms, fills }, pictures) {
  const all = []
  let list = all
  let para, run, table, cell, picture
  const stack = []
  for (const { name, more, closes, alone, text } of tags(xml)) {
    const value = (key) => valueIn(more, key)
    switch (name) {
      case 'p':
        if (closes) { [para, run] = stack.pop(); break }
        stack.push([para, run])
        para = { text: '', runs: [], form: forms[Number(value('paraPrIDRef'))] ?? {}, objects: [] }
        list.push(para)
        if (alone) [para, run] = stack.pop()
        break
      case 'run':
        if (!closes && para) { run = looks[Number(value('charPrIDRef'))] ?? {}; para.end = run }
        break
      case 't':
      case 'lineBreak':
      case 'tab':
      case 'fwSpace':
      case 'nbSpace':
      case 'markpenBegin':
      case 'markpenEnd': {
        const sign = { lineBreak: '\n', tab: '\t', fwSpace: ' ', nbSpace: ' ' }[name]
        const letters = (closes && sign ? '' : sign ?? '') + (closes && name === 't' ? '' : plain(text))
        if (!para || !letters) break
        const last = para.runs.at(-1)
        if (last?.look === run) last.to += letters.length
        else para.runs.push({ from: para.text.length, to: para.text.length + letters.length, look: run })
        para.text += letters
        break
      }
      case 'tbl':
        if (closes) { [list, table, cell] = stack.pop(); break }
        stack.push([list, table, cell])
        table = { kind: 'table', at: para.text.length, rows: Number(value('rowCnt')), columns: Number(value('colCnt')), breaks: value('pageBreak'), cells: [] }
        para.objects.push(table)
        cell = undefined
        break
      case 'tc':
        if (closes) break
        cell = { fill: fills[Number(value('borderFillIDRef'))] ?? {}, paragraphs: [] }
        table.cells.push(cell)
        list = cell.paragraphs
        break
      case 'subList': if (!closes && cell && list === cell.paragraphs && !cell.place) cell.place = value('vertAlign'); break
      case 'cellAddr': cell.row = Number(value('rowAddr')); cell.column = Number(value('colAddr')); break
      case 'cellSpan': cell.down = Number(value('rowSpan')); cell.across = Number(value('colSpan')); break
      case 'cellSz': cell.width = Number(value('width')); cell.height = Number(value('height')); break
      case 'caption':
        if (closes) { [list] = stack.pop(); break }
        stack.push([list])
        list = (para.objects.at(-1) ?? para).caption = []
        break
      case 'pic':
        if (closes) { picture = undefined; break }
        picture = { kind: 'picture', at: para.text.length, width: 0, height: 0 }
        para.objects.push(picture)
        break
      case 'img': if (picture) picture.bytes = pictures.get(value('binaryItemIDRef')); break
      case 'sz': if (picture && !closes) { picture.width = Number(value('width')); picture.height = Number(value('height')) } break
      case 'rect': case 'ellipse': case 'container': case 'equation': case 'footNote': case 'endNote': case 'header': case 'footer':
        // Their paragraphs are no part of the text around them.
        if (closes) { [list] = stack.pop(); break }
        if (alone) break
        stack.push([list])
        { const object = { kind: name, at: para.text.length, paragraphs: [] }; para.objects.push(object); list = object.paragraphs }
        break
    }
  }
  return all
}

/** Opens the bytes of a file, and gives what is in it. `free` closes the document. */
export async function readDocument(folder, bytes) {
  const m = await engineOf(folder)
  const engine = new m.HwpDocument(bytes)
  const files = unzip(engine.exportHwpx())
  const get = (name) => files.get(name)?.().toString('utf8')
  const pictures = new Map()
  for (const { name, more } of tags(get('Contents/content.hpf'))) {
    const file = name === 'item' && valueIn(more, 'href')
    if (!/BinData\//.test(file)) continue
    const data = (files.get(file) ?? files.get(`Contents/${file}`))?.()
    if (data) pictures.set(valueIn(more, 'id'), createHash('sha1').update(data).digest('hex').slice(0, 12))
  }
  const styles = stylesOf(get('Contents/header.xml'))
  const sections = [...files.keys()].filter((name) => /section\d+\.xml$/.test(name)).sort((a, b) => parseInt(a.match(/\d+/)) - parseInt(b.match(/\d+/)))
  const paragraphs = sections.flatMap((name) => paragraphsOf(get(name), styles, pictures))
  return { engine, paragraphs, pictures, pages: engine.pageCount(), free: () => engine.free() }
}

/** All paragraphs, also those in tables, in the order of the document. */
export function* every(paragraphs, where = '') {
  for (const [i, para] of paragraphs.entries()) {
    yield { para, where: `${where}${i}` }
    for (const [n, object] of para.objects.entries()) {
      if (object.caption) yield* every(object.caption, `${where}${i} caption `)
      for (const cell of object.cells ?? []) yield* every(cell.paragraphs, `${where}${i} table ${n} cell ${cell.row},${cell.column} `)
      if (object.paragraphs) yield* every(object.paragraphs, `${where}${i} ${object.kind} `)
    }
  }
}
export const tablesIn = (paragraphs) => [...every(paragraphs)].flatMap(({ para }) => para.objects.filter((one) => one.kind === 'table'))

/** The runs of a paragraph, with neighbours of the same look in one run. */
export function runsOf(para) {
  const runs = []
  for (const { from, to, look } of para.runs) {
    const text = lookText(look)
    if (runs.at(-1)?.text === text) runs.at(-1).to = to
    else runs.push({ from, to, look, text })
  }
  return runs
}
const lookText = (look = {}) => Object.entries(look).filter(([, value]) => value !== undefined && value !== false).map(([key, value]) => `${key} ${value}`).sort().join(', ')
/**
 * One line for each thing in a table or in a list of paragraphs. Two equal lists have the same content and the same look. With
 * `letters`, each letter has its own line, and the notes and the ends of the paragraphs do not count. Without `raised`, a superscript
 * letter is the same as a normal one. Without `exact`, the size and the font of Latin letters do not count.
 */
export function linesOf(paragraphs, { letters = false, raised = true, exact = true, looks = true, sizes = true, places = true, fills = true, borders = true } = {}) {
  const lines = []
  const add = (list, step) => {
    for (const para of list) {
      if (letters) for (const { from, to, text } of runsOf(para)) for (const letter of para.text.slice(from, to).replace(/\s/g, '')) lines.push(`${letter} ${text}`)
      else lines.push(`${step}P "${para.text}"${looks ? ` [${para.form.align} ${para.form.spacing}] ${runsOf(para).map((run) => `${run.to - run.from}: ${run.text}`).join(' | ')}` : ''}`)
      for (const object of para.objects) {
        if (object.kind === 'picture') lines.push(`${step} picture ${object.bytes}${letters ? '' : ` ${object.width}x${object.height}`}`)
        else if (object.kind === 'table') {
          lines.push(`${step} table ${object.rows}x${object.columns}`)
          for (const cell of object.cells) {
            lines.push(`${step}  cell ${cell.row},${cell.column} ${cell.down}x${cell.across}${sizes ? ` width ${cell.width}` : ''}${looks ? `${places ? ` ${cell.place}` : ''}${fills ? ` fill ${cell.fill.color}` : ''}${borders ? ` borders ${cell.fill.borders?.join('; ')}` : ''}` : ''}`)
            add(cell.paragraphs, `${step}   `)
          }
        } else if (!letters || !/Note$/.test(object.kind)) { lines.push(`${step} ${object.kind}`); add(object.paragraphs ?? [], `${step}  `) }
        if (object.caption) { lines.push(`${step} caption`); add(object.caption, `${step}  `) }
      }
    }
  }
  add(paragraphs, '')
  const out = [...(raised ? [] : [/, su[pb]script true/g]), ...(exact ? [] : [/, latin [^,|]*/g, /, size [\d.]+/g])]
  return out.length ? lines.map((line) => out.reduce((text, part) => text.replace(part, ''), line)) : lines
}
/** The lines that are only in the first list, and those that are only in the second one. */
export function differences(wanted, found) {
  const count = new Map()
  for (const line of wanted) count.set(line, (count.get(line) ?? 0) + 1)
  const more = []
  for (const line of found) { const left = count.get(line) ?? 0; if (left) count.set(line, left - 1); else more.push(line.trim()) }
  return { lost: [...count].flatMap(([line, times]) => Array(times).fill(line.trim())), more }
}

/** The texts that are on other texts, so that nobody can read them: each pair on each page. */
export function onEachOther(engine) {
  const found = []
  for (let page = 0; page < engine.pageCount(); page++) {
    let open = []
    for (const one of JSON.parse(engine.getPageTextLayout(page)).runs.filter(({ text, w }) => text.trim() && w > 0).sort((a, b) => a.y - b.y)) {
      open = open.filter((other) => other.y + other.h > one.y)
      for (const other of open) {
        const high = Math.min(one.y + one.h, other.y + other.h) - one.y, wide = Math.min(one.x + one.w, other.x + other.w) - Math.max(one.x, other.x)
        if (wide > 2 && high > 0.3 * Math.min(one.h, other.h)) found.push(`"${other.text.trim()}" and "${one.text.trim()}"`)
      }
      open.push(one)
    }
  }
  return found
}
/** The letters that each page shows, and the number of those that are below the paper. */
export function visible(engine) {
  const pages = []
  let below = 0
  for (let page = 0; page < engine.pageCount(); page++) {
    const letters = []
    const { height } = JSON.parse(engine.getPageInfo(page))
    for (const run of JSON.parse(engine.getPageTextLayout(page)).runs) {
      if (run.y > height) below += run.text.length
      else letters.push(run.text)
    }
    pages.push(letters.join(''))
  }
  return { pages, below }
}
