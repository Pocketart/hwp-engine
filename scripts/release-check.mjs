#!/usr/bin/env node
// Opens documents in Chrome with the files that scripts/release.mjs made, as Ntocc does it: in ordinary workers.
//
//   (cd rhwp-studio && npm ci)      # once, for puppeteer-core
//   node scripts/release-check.mjs [--old FOLDER] [--every N | --only TEXT] [--save FILE] [--jobs N]
//
// It opens each Nth document in `samples`, else each 20th, or all documents with TEXT in their name. 4 documents are open at
// the same time, or N. It counts the pages, paints the first and the last page, and reads the text. FOLDER has the files of
// the last release and their viewer.js and reader.js. Then it shows the documents that are different. FILE gets all answers
// as JSON. CHROME is the program of Chrome, if it is not in the usual place.
// It fails if the engine stops, or if one of its answers to a good document is an error that the last release did not have.
import fs from 'node:fs'
import http from 'node:http'
import path from 'node:path'
import { createRequire } from 'node:module'
import { fileURLToPath } from 'node:url'
import { brotliDecompressSync } from 'node:zlib'

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..')
const option = (name, other) => { const i = process.argv.indexOf(name); return i < 0 ? other : process.argv[i + 1] }
const folders = { now: path.join(ROOT, 'output/release'), old: option('--old') }
const only = option('--only')?.normalize('NFC')
const every = Number(option('--every', only ? 1 : 20))

/** Runs in a worker after the JavaScript of the viewer or the reader. */
function work() {
  self.engineGaveUp = (why) => { self.why = why }
  self.onmessage = async ({ data: { wasm, file } }) => {
    try {
      await wasm_bindgen({ module_or_path: wasm })
      const data = new Uint8Array(file)
      if (wasm_bindgen.read) return self.postMessage({ text: wasm_bindgen.read(data, 1e7) })
      const start = performance.now()
      const document = wasm_bindgen.Document.open(data)
      let pages = 0
      for (let all = 0; !all;) [pages, all] = document.advance(1e6, 1e6)
      const dark = []
      let words = 0
      for (const page of new Set([0, pages - 1])) {
        const [width, height] = document.size(page)
        const canvas = new OffscreenCanvas(Math.ceil(width), Math.ceil(height))
        try { document.paint(page, canvas, 1) } catch (error) {
          if (!Array.isArray(error)) throw error
          for (const [key] of error) wasm_bindgen.supply(key, new OffscreenCanvas(1, 1))
          document.paint(page, canvas, 1)
          for (const [key] of error) wasm_bindgen.supply(key)
        }
        const pixels = canvas.getContext('2d').getImageData(0, 0, canvas.width, canvas.height).data
        dark.push(pixels.reduce((sum, value, i) => sum + (i % 4 === 0 && value < 200), 0))
        words += JSON.parse(document.words(page)).runs.length
      }
      self.postMessage({ pages, dark: dark.join(), words, ms: performance.now() - start })
    } catch (error) {
      self.postMessage({ error: typeof error === 'string' ? error : `STOPPED: ${self.why ?? error?.stack ?? error}` })
    }
  }
}

/** Runs in the page. */
async function open({ which, name, file }) {
  const load = async (address) => (await fetch(address)).arrayBuffer()
  const worker = new Worker(`/${which}/${name}.js`)
  const data = { wasm: await load(`/${which}/${name}.wasm`), file: await load(`/file?${encodeURIComponent(file)}`) }
  const answer = await new Promise((ready) => {
    const timer = setTimeout(() => ready({ error: 'STOPPED: no answer in 120 s' }), 120000)
    worker.onerror = ({ message }) => { clearTimeout(timer); ready({ error: `STOPPED: ${message}` }) }
    worker.onmessage = ({ data }) => { clearTimeout(timer); ready(data) }
    worker.postMessage(data)
  })
  worker.terminate()
  return answer
}

const files = {}
for (const [which, folder] of Object.entries(folders)) for (const name of folder ? ['viewer', 'reader'] : []) {
  const glue = [path.join(folder, 'ntocc', `${name}.js`), path.join(folder, `${name}.js`)].find((one) => fs.existsSync(one))
  files[`/${which}/${name}.js`] = ['text/javascript', `${fs.readFileSync(glue, 'utf8')}\n(${work})()`]
  files[`/${which}/${name}.wasm`] = ['application/wasm', brotliDecompressSync(fs.readFileSync(path.join(folder, `${name}.wasm.br`)))]
}
const server = http.createServer((request, answer) => {
  const url = new URL(request.url, 'http://x')
  const [type, body] = files[url.pathname] ?? (url.pathname === '/file'
    ? ['application/octet-stream', fs.readFileSync(path.join(ROOT, decodeURIComponent(url.search.slice(1))))]
    : ['text/html', '<!doctype html><title>release</title>'])
  answer.writeHead(200, { 'content-type': type }).end(body)
})
await new Promise((ready) => server.listen(0, '127.0.0.1', ready))
const executablePath = process.env.CHROME ?? '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome'
const puppeteer = createRequire(path.join(ROOT, 'rhwp-studio/package.json'))('puppeteer-core')
const browser = await puppeteer.launch({ executablePath, headless: true, protocolTimeout: 600000 })
const samples = fs.readdirSync(path.join(ROOT, 'samples'), { recursive: true }).filter((f) => /\.hwpx?$/i.test(f)).sort()
  .filter((f) => !only || f.normalize('NFC').includes(only)).filter((_, i) => i % every === 0).map((f) => `samples/${f}`)
const wrong = []
const answers = {}
const count = { documents: samples.length, pages: 0, opened: 0, refused: 0, different: 0 }
const time = { now: 0, old: 0 }
/** Opens one document with the new files, and with the old ones. */
const check = async (page, file, name) => {
  const now = await page.evaluate(open, { which: 'now', name, file })
  const old = folders.old ? await page.evaluate(open, { which: 'old', name, file }) : undefined
  const { ms, ...result } = now
  answers[`${file}, ${name}`] = now
  const { ms: before, ...last } = old ?? {}
  if (ms && before) { time.now += ms; time.old += before }
  if (name === 'viewer') { count.pages += now.pages ?? 0; count[now.error ? 'refused' : 'opened'] += 1 }
  if (now.error?.startsWith('STOPPED') || (now.error && old && !old.error)) wrong.push(`${file}, ${name}: ${now.error}`)
  if (old && JSON.stringify(result) !== JSON.stringify(last)) {
    count.different += 1
    const short = (one) => (one.text ? `text of ${one.text.length}` : JSON.stringify(one)).slice(0, 160)
    console.log(`${file}, ${name}: ${short(last)} -> ${short(result)}`)
  }
}
try {
  const next = samples.values()
  const lane = async () => {
    const page = await browser.newPage()
    await page.goto(`http://127.0.0.1:${server.address().port}`)
    for (const file of next) for (const name of ['viewer', 'reader']) await check(page, file, name)
  }
  await Promise.all(Array.from({ length: Number(option('--jobs', 4)) }, lane))
} finally {
  await browser.close()
  server.close()
}
if (option('--save')) fs.writeFileSync(option('--save'), JSON.stringify(answers))
console.log(count, folders.old ? `Milliseconds: ${Math.round(time.old)} -> ${Math.round(time.now)}` : '')
for (const line of wrong) console.error(`Wrong: ${line}`)
process.exitCode = wrong.length ? 1 : 0
