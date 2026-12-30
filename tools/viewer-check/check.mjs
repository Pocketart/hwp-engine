#!/usr/bin/env node
// Shows documents in a worker of Chromium with the smallest program that uses `rhwp::viewer`, without the editor.
//
//   (cd rhwp-studio && npm ci)      # once, for puppeteer-core
//   scripts/wasm-pack-locked.sh --target web --out-dir pkg
//   node tools/viewer-check/check.mjs
//
// CHROME is the program of Chromium or Chrome, if it is not in a usual place. The command builds the small program first.
// With `--no-build` it uses the last one.
// It fails if a page is not the same as in the package with the editor, if a prompt text is on a printed page, or if a
// picture is missing that the worker cannot decode.
import { execFileSync } from 'node:child_process'
import fs from 'node:fs'
import http from 'node:http'
import os from 'node:os'
import path from 'node:path'
import { createRequire } from 'node:module'
import { fileURLToPath } from 'node:url'

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..')
const OUT = path.join(ROOT, 'output/viewer-check')
const FIELDS = 'tests/fixtures/issue_7076/ship-collision-analysis-form.hwp'
const PICTURE = 'samples/wmf-zero-advance-replacement-char/156793334-jobs-admin-stats-chart.hwpx'

/** Runs in the worker. */
async function work({ origin, fields, picture }) {
  const small = await import(`${origin}/small/rhwp_viewer_check.js`)
  const editor = await import(`${origin}/editor/rhwp.js`)
  await small.default()
  await editor.default()
  const bytes = async (name) => new Uint8Array(await (await fetch(`${origin}/file?${encodeURIComponent(name)}`)).arrayBuffer())
  const picturesOf = async (error, supply) => {
    if (!Array.isArray(error)) throw error
    for (const [key, type, data, placement] of error) {
      // Only a page can decode a vector picture.
      const id = Math.random()
      self.postMessage({ id, type, data, placement })
      const bitmap = await new Promise((ready) => self.addEventListener('message', function wait({ data: answer }) {
        if (answer.id !== id) return
        self.removeEventListener('message', wait)
        ready(answer.bitmap)
      }))
      const surface = new OffscreenCanvas(bitmap.width, bitmap.height)
      surface.getContext('2d').drawImage(bitmap, 0, 0)
      supply(key, surface)
    }
    return error.map(([key]) => key)
  }
  const read = (canvas) => canvas.getContext('2d').getImageData(0, 0, canvas.width, canvas.height).data
  const same = (a, b) => a.length === b.length && a.every((value, i) => value === b[i])
  const dark = (data) => { let n = 0; for (let i = 0; i < data.length; i += 4) n += data[i] < 128; return n }
  const scale = 2
  const result = {}
  for (const [name, file] of Object.entries({ fields, picture })) {
    const data = await bytes(file)
    const viewer = new small.Viewer(data)
    const full = new editor.HwpDocument(data)
    // The first page where the worker needs help with a picture, or the first page.
    const asks = (page) => {
      try { viewer.paint(page, false, new OffscreenCanvas(8, 8), 0.01) } catch (error) { return Array.isArray(error) }
      return false
    }
    const page = Math.max(0, Array.from({ length: viewer.pages() }, (_, i) => i).findIndex(asks))
    const [width, height] = viewer.size(page)
    const canvas = new OffscreenCanvas(Math.ceil(width * scale), Math.ceil(height * scale))
    const paint = async (print) => {
      let keys = []
      try { viewer.paint(page, print, canvas, scale) } catch (error) {
        keys = await picturesOf(error, (key, surface) => viewer.supply(key, surface))
        viewer.paint(page, print, canvas, scale) // the same canvas, as the documentation says
      }
      const pixels = read(canvas)
      for (const key of keys) viewer.supply(key)
      return { pixels, pictures: keys.length }
    }
    const screen = await paint(false)
    const again = await paint(false)
    const print = await paint(true)
    const other = new OffscreenCanvas(1, 1)
    try { full.renderViewportPageToCanvas(page, other, scale) } catch (error) {
      await picturesOf(error, (key, surface) => full.supplyViewportImage(key, surface))
      full.renderViewportPageToCanvas(page, other, scale)
    }
    result[name] = {
      page, pictures: screen.pictures, fonts: JSON.parse(viewer.fonts(page, true)).requiredFontFamilies.length,
      screen: dark(screen.pixels), print: dark(print.pixels),
      sameAgain: same(screen.pixels, again.pixels), sameAsEditor: same(screen.pixels, read(other)),
    }
  }
  return result
}

/** Runs in the page: starts the worker, and decodes the pictures that it asks for. */
async function host(input) {
  const worker = new Worker(`${input.origin}/worker.js`, { type: 'module' })
  worker.postMessage(input)
  return new Promise((ready, fail) => {
    worker.onerror = (event) => fail(new Error(event.message))
    worker.onmessage = async ({ data }) => {
      if (data.error) return fail(new Error(data.error))
      if (data.result) return ready(data.result)
      const { width, height, left, top, matrix, dst, src, smoothing, quality } = JSON.parse(data.placement)
      const image = new Image()
      image.src = URL.createObjectURL(new Blob([data.data], { type: data.type }))
      await image.decode()
      const surface = new OffscreenCanvas(left + width, top + height)
      const context = surface.getContext('2d')
      context.imageSmoothingEnabled = smoothing
      context.imageSmoothingQuality = quality
      context.setTransform(...matrix)
      context.drawImage(image, ...(src ?? []), ...dst)
      const bitmap = await createImageBitmap(surface, left, top, width, height)
      worker.postMessage({ id: data.id, bitmap }, [bitmap])
    }
  })
}

if (!process.argv.includes('--no-build')) execFileSync('wasm-pack', ['build', path.join(ROOT, 'tools/viewer-check'), '--target', 'web', '--out-dir', OUT, '--', '--locked'], { stdio: 'inherit' })
const known = [process.env.CHROME, '/usr/bin/chromium', '/usr/bin/google-chrome', '/usr/bin/chromium-browser',
  '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome']
const executablePath = known.find((one) => one && fs.existsSync(one))
if (!executablePath) throw new Error('Set CHROME to the program of Chromium or Chrome.')
const puppeteer = createRequire(path.join(ROOT, 'rhwp-studio/package.json'))('puppeteer-core')
const types = { '.js': 'text/javascript', '.wasm': 'application/wasm' }
const folders = { small: OUT, editor: path.join(ROOT, 'pkg') }
const server = http.createServer((request, answer) => {
  const url = new URL(request.url, 'http://x')
  const [, first, name] = url.pathname.split('/')
  const send = (type, body) => answer.writeHead(200, { 'content-type': type }).end(body)
  if (first === 'worker.js') return send('text/javascript', `${work}
    self.addEventListener('message', ({ data }) => { if (data.origin) work(data).then((result) => self.postMessage({ result }),
      (error) => self.postMessage({ error: String(error?.stack ?? error) })) })`)
  if (first === 'file') return send('application/octet-stream', fs.readFileSync(path.join(ROOT, decodeURIComponent(url.search.slice(1)))))
  if (folders[first]) return send(types[path.extname(name)] ?? 'application/octet-stream', fs.readFileSync(path.join(folders[first], path.basename(name))))
  send('text/html', '<!doctype html><title>viewer</title>')
})
await new Promise((ready) => server.listen(0, '127.0.0.1', ready))
const origin = `http://127.0.0.1:${server.address().port}`
const userDataDir = fs.mkdtempSync(path.join(os.tmpdir(), 'rhwp-viewer-check-'))
const browser = await puppeteer.launch({ executablePath, headless: true, userDataDir, args: ['--no-sandbox'] })
let result
try {
  const page = await browser.newPage()
  await page.goto(origin)
  result = await page.evaluate(host, { origin, fields: FIELDS, picture: PICTURE })
} finally {
  await browser.close()
  server.close()
  fs.rmSync(userDataDir, { recursive: true, force: true })
}
console.log(result)
const { fields, picture } = result
const wrong = [
  [fields.sameAsEditor && picture.sameAsEditor, 'A page is not the same as in the package with the editor.'],
  [fields.sameAgain && picture.sameAgain, 'A second call paints another page.'],
  [fields.print < fields.screen, 'A printed page has the prompt texts of its fields.'],
  [picture.pictures > 0, 'The worker did not ask for a picture.'],
  [fields.fonts > 0, 'The page names no font.'],
].filter(([right]) => !right).map(([, text]) => text)
for (const text of wrong) console.error(text)
process.exitCode = wrong.length ? 1 : 0
