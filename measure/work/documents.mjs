// The documents for the work, and the photos that go into them. The photos come from a fixed seed, so they are not in the repository.
import { createHash } from 'node:crypto'
import fs from 'node:fs'
import path from 'node:path'
import { ROOT } from '../browser.mjs'
import { engineOf } from './reader.mjs'

const samples = (name, pages) => ({ path: path.join(ROOT, 'samples', name), pages })
/** The documents of `samples` in which the work happens, and how many pages they have at least. The README of the results says why. */
export const DOCUMENTS = {
  report: samples('issue10455/cheonan-waste-plan-full-252p.hwp', 250),
  law: samples('issue8480/prism-1130000-201100021.hwp', 210),
  study: samples('issue2559/1341000_research_report_footnotes.hwp', 90),
  notice: samples('public/26_2027년 그린바이오 선도기업 육성지원 공고문.hwp', 46),
  plan: samples('public/10_붙임_2027년_모두의_창업_프로젝트_멘토기관_사업계획서양식.hwp', 29),
  trip: samples('stress/CottonCandy-025.hwp', 23),
  research: samples('stress/IceRD-025.hwp', 23),
  exam: samples('exam_math.hwp', 18),
  press: samples('issue6797/156160455-social-pig-farm-income.hwp', 10),
  insurance: samples('public/01_(중소벤처기업부_공고_제2026-710호)_2027년_소상공인_고용보험료_지원사업_공고.hwp', 8),
  form: samples('public/11_별첨1_2027년_모두의_창업_프로젝트_멘토기관_증빙서류양식.hwp', 5),
}
/** Not the folder of the system for temporary files: a program that cleans it also deletes the files of a test that runs. */
const FOLDER = path.join(ROOT, 'output/work')
const own = []
process.once('exit', () => { for (const file of own) fs.rmSync(file, { force: true }) })
/** A place for a file that only this process needs. */
export function fileFor(name) {
  fs.mkdirSync(FOLDER, { recursive: true })
  own.push(path.join(FOLDER, `${process.pid}-${name}`))
  return own.at(-1)
}

/** Makes photos in a page of the browser: gradients, shapes and noise, so that their files are as large as those of a camera. */
export async function photosOf(page, count, width = 1600, height = 1200, seed = 3) {
  const folder = path.join(FOLDER, `photos-${width}-${seed}`)
  fs.mkdirSync(folder, { recursive: true })
  const photos = Array.from({ length: count }, (_, i) => ({ type: i % 8 === 5 ? 'png' : 'jpg', width, height, file: path.join(folder, `${i + 1}.${i % 8 === 5 ? 'png' : 'jpg'}`) }))
  for (const [i, photo] of photos.entries()) {
    if (fs.existsSync(photo.file)) continue
    const data = await page.evaluate(async (i, width, height, type, seed) => {
      let state = seed * 7919 + i * 104729 + 1
      const random = () => { state = (Math.imul(state, 1103515245) + 12345) >>> 0; return (state >>> 8) / 16777216 }
      const canvas = new OffscreenCanvas(width, height)
      const c = canvas.getContext('2d')
      const sky = c.createLinearGradient(0, 0, width * random(), height)
      const color = (light) => `hsl(${Math.floor(i * 47 + random() * 40) % 360} ${30 + random() * 50}% ${light}%)`
      sky.addColorStop(0, color(80)); sky.addColorStop(0.5, color(55)); sky.addColorStop(1, color(25))
      c.fillStyle = sky; c.fillRect(0, 0, width, height)
      for (let n = 0; n < 60; n++) {
        c.fillStyle = color(20 + random() * 60); c.globalAlpha = 0.3 + random() * 0.5
        c.beginPath(); c.ellipse(random() * width, random() * height, 20 + random() * width / 6, 20 + random() * height / 6, random() * 3, 0, 7); c.fill()
      }
      c.globalAlpha = 1
      const pixels = c.getImageData(0, 0, width, height)
      const noise = type === 'png' ? 2 : 26
      for (let p = 0; p < pixels.data.length; p += 4) {
        // A PNG keeps each value, so most of its picture has no noise.
        if (type === 'png' && (p >> 2) % width > width / 4) continue
        const more = (random() - 0.5) * noise
        pixels.data[p] += more; pixels.data[p + 1] += more; pixels.data[p + 2] += more
      }
      c.putImageData(pixels, 0, 0)
      c.fillStyle = '#fff'; c.font = `bold ${height / 4}px sans-serif`; c.fillText(String(i + 1), width / 20, height / 3)
      const blob = await canvas.convertToBlob({ type: type === 'png' ? 'image/png' : 'image/jpeg', quality: 0.82 })
      const bytes = new Uint8Array(await blob.arrayBuffer())
      let text = ''
      for (let p = 0; p < bytes.length; p += 32768) text += String.fromCharCode(...bytes.subarray(p, p + 32768))
      return btoa(text)
    }, i, width, height, photo.type, seed)
    fs.writeFileSync(photo.file, Buffer.from(data, 'base64'))
  }
  for (const photo of photos) photo.bytes = new Uint8Array(fs.readFileSync(photo.file))
  return photos
}

/** The short sign of the bytes of a picture, as `readDocument` gives it. */
export const signOf = (bytes) => createHash('sha1').update(bytes).digest('hex').slice(0, 12)

/**
 * The document `file` with a table of photos before the text `before`. Each cell has a photo and a caption, except those of `empty`.
 * The engine of the repository makes it if the one of `folder` has no function for a picture in a cell.
 */
export async function photoFile(folder, photos, { rows, columns, empty, caption, file, before }) {
  const made = fileFor('photos.hwp')
  let m = await engineOf(folder)
  if (!m.HwpDocument.prototype.insertInlinePicture) m = await engineOf(path.join(ROOT, 'pkg'))
  const d = new m.HwpDocument(fs.readFileSync(file.path))
  const at = Array.from({ length: d.getParagraphCount(0) }, (_, i) => i).find((i) => d.getTextRange(0, i, 0, d.getParagraphLength(0, i)).includes(before))
  d.splitParagraph(0, at, 0)
  const { paraIdx, controlIdx } = JSON.parse(d.createTable(0, at, 0, rows, columns))
  const { width } = JSON.parse(d.getCellProperties(0, paraIdx, controlIdx, 0))
  for (let i = 0; i < rows * columns; i++) {
    if (empty.includes(i)) continue
    const { bytes, type, width: w, height: h } = photos[i]
    const wide = Math.round(width * 0.9)
    d.splitParagraphInCell(0, paraIdx, controlIdx, i, 0, 0)
    d.insertInlinePicture(0, paraIdx, JSON.stringify([{ controlIndex: controlIdx, cellIndex: i, cellParaIndex: 0 }]), 0, bytes, wide, Math.round((wide * h) / w), type, '')
    d.insertTextInCell(0, paraIdx, controlIdx, i, 1, 0, caption(i + 1))
  }
  fs.writeFileSync(made, d.exportHwp())
  d.free()
  return { path: made, pages: file.pages }
}
