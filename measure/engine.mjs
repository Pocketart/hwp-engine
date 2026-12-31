// The parts that all cases share. They run in Node.js and in the browser, so nothing here uses files.
export const now = () => performance.now()
export const median = (list) => [...list].sort((a, b) => a - b)[list.length >> 1]
export const reason = (error) => String(error?.message ?? error).slice(0, 160)

/** A new instance of a package with its own memory, and a way to open the document. */
export async function start({ url, wasm, bytes, width = (font, text) => text.length * 8 }) {
  const m = await import(url)
  const exports = wasm ? m.initSync({ module: wasm }) : await m.default()
  globalThis.measureTextWidth = width
  const open = () => {
    const d = new m.HwpDocument(bytes)
    d.pageCount()
    try { d.convertToEditable?.() } catch {}
    return d
  }
  return { m, open, memory: () => exports.memory.buffer.byteLength }
}

/** The time of an action in ms. */
export const time = (act) => {
  const from = now()
  act()
  return now() - from
}

/** The lines of a page that can be edited: no page number and no header. */
export const linesOf = (d, page, letters = 4) => JSON.parse(d.getPageTextLayout(page)).runs.filter((run) =>
  run.text.trim().length >= letters && run.charStart !== undefined && run.paraIdx < 1e9 && !(run.parentParaIdx >= 1e9))

/** The rows of a table. A text box has a cell too, but no rows. */
export const rowsOf = (d, sec, para, control) => {
  try { return JSON.parse(d.getTableDimensions(sec, para, control)).rowCount } catch { return 0 }
}

/** One place in each paragraph with text: in plain text, and in the cells of tables that are in no other table. */
export function places(d, letters) {
  const found = { text: [], cell: [] }
  const seen = new Set()
  for (let page = 0; page < d.pageCount(); page++) {
    for (const run of linesOf(d, page, letters)) {
      if (run.cellPath?.length > 1) continue
      const place = { sec: run.secIdx, para: run.parentParaIdx ?? run.paraIdx, path: run.cellPath?.[0], offset: run.charStart + 1, page }
      const key = JSON.stringify([place.sec, place.para, place.path])
      if (seen.has(key)) continue
      seen.add(key)
      if (place.path && !rowsOf(d, place.sec, place.para, place.path.controlIndex)) continue
      found[place.path ? 'cell' : 'text'].push(place)
    }
  }
  return found
}

/** This many of the places, evenly from the start to the end. A short list starts again. */
export const evenly = (list, count) => Array.from({ length: count }, (_, i) =>
  list[count <= list.length ? Math.floor(((i + 0.5) * list.length) / count) : i % list.length])

/** Paints pages on a canvas. `done` waits until the picture is there. */
export function painter() {
  const canvas = document.createElement('canvas')
  document.body.append(canvas)
  const done = () => canvas.getContext('2d').getImageData(0, 0, 1, 1)
  return { canvas, done, paint: (d, page) => { d.renderPageToCanvas(page, canvas, 1); done() } }
}

export const DOCUMENTS = {
  exam: { name: 'exam', title: 'Korean exam', file: 'samples/exam_kor.hwp' },
  analysis: { name: 'analysis', title: 'Analysis with long tables', file: 'samples/76076_regulatory_analysis.hwp' },
  waste: { name: 'waste', title: 'Waste plan', file: 'samples/issue10455/cheonan-waste-plan-full-252p.hwp' },
}
