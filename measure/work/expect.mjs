// What a document must be after a step. Each function changes the content of a document, as `readDocument` gives it, in the way in
// which the editor must change it. The saved document must then have the same lines.
import { every } from './reader.mjs'

/** The place of a text: its list of paragraphs, the paragraph and the letter. `count` is 1 for the second place with this text. */
export function place(paragraphs, text, count = 0) {
  const look = (list) => {
    for (const [index, para] of list.entries()) {
      for (let at = para.text.indexOf(text); at >= 0; at = para.text.indexOf(text, at + 1)) if (!count--) return { list, index, para, at, end: at + text.length }
      for (const object of para.objects) for (const inner of [object.caption, ...(object.cells ?? []).map((cell) => cell.paragraphs), object.paragraphs]) {
        const found = inner && look(inner)
        if (found) return { ...found, owner: found.owner ?? object }
      }
    }
  }
  const found = look(paragraphs)
  if (!found) throw new Error(`The document has no "${text}"`)
  return found
}
/** The table that has this text in one of its cells. */
export function tableWith(paragraphs, text) {
  for (const { para } of every(paragraphs)) for (const [n, one] of para.objects.entries()) if (one.kind === 'table' && one.cells.some((cell) => cell.paragraphs.some((inner) => inner.text.includes(text)))) return { para, n, table: one }
  throw new Error(`The document has no table with "${text}"`)
}
export const cellAt = (table, row, column) => table.cells.find((one) => one.row === row && one.column === column)

/** The look of a letter that a person types at this place: the look of the letter before it. */
const lookAt = (para, at) => para.runs.find((run) => run.from < at && at <= run.to)?.look ?? para.runs[0]?.look ?? para.end ?? {}
/** Types a text into a paragraph. An object directly before the caret stays before the text. */
export function insert(para, at, text, look = lookAt(para, at)) {
  if (!text) return
  const runs = []
  for (const run of para.runs) {
    if (run.to <= at) runs.push(run)
    else if (run.from >= at) runs.push({ ...run, from: run.from + text.length, to: run.to + text.length })
    else runs.push({ ...run, to: at }, { ...run, from: at + text.length, to: run.to + text.length })
  }
  runs.push({ from: at, to: at + text.length, look })
  para.runs = runs.sort((a, b) => a.from - b.from)
  para.objects = para.objects.map((one) => (one.at > at ? { ...one, at: one.at + text.length } : one))
  para.text = para.text.slice(0, at) + text + para.text.slice(at)
}
export function remove(para, from, to) {
  const less = (at) => at - Math.max(0, Math.min(at, to) - from)
  const look = lookAt(para, to)
  para.runs = para.runs.map((run) => ({ ...run, from: less(run.from), to: less(run.to) })).filter((run) => run.to > run.from)
  para.objects = para.objects.map((one) => ({ ...one, at: less(one.at ?? 0) }))
  para.text = para.text.slice(0, from) + para.text.slice(to)
  if (!para.text) para.end = look
}
/** Return at this letter. An object goes to the second paragraph if it stands after this letter. */
export function split(list, index, at) {
  const para = list[index]
  const second = { ...para, objects: para.objects.filter((one) => one.at > at), runs: [...para.runs], end: lookAt(para, at) }
  para.objects = para.objects.filter((one) => !(one.at > at))
  remove(second, 0, at)
  remove(para, at, para.text.length)
  list.splice(index + 1, 0, second)
}
export function join(list, index) {
  const [para, next] = [list[index], list[index + 1]]
  const from = para.text.length
  para.text += next.text
  para.runs = [...para.runs, ...next.runs.map((run) => ({ ...run, from: run.from + from, to: run.to + from }))]
  para.objects.push(...next.objects.map((one) => ({ ...one, at: (one.at ?? 0) + from })))
  list.splice(index + 1, 1)
}
/** Types a text with Returns at a place. Gives the place after it. */
export function write({ list, index, at }, text) {
  for (const [n, line] of text.split('\n').entries()) {
    if (n) { split(list, index, at); index++; at = 0 }
    insert(list[index], at, line)
    at += line.length
  }
  return { list, index, para: list[index], at }
}
/** Changes the look of letters. */
export function look(para, from, to, change) {
  para.runs = para.runs.flatMap((run) => {
    const [a, b] = [Math.max(run.from, from), Math.min(run.to, to)]
    if (a >= b) return [run]
    return [{ ...run, to: a }, { from: a, to: b, look: { ...run.look, ...change(run.look) } }, { ...run, from: b }].filter((one) => one.to > one.from)
  })
}
