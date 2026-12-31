// The parts that the measurements in a browser share: a local server for the packages and the documents, and Chromium.
import fs from 'node:fs'
import http from 'node:http'
import os from 'node:os'
import path from 'node:path'
import { createRequire } from 'node:module'
import { fileURLToPath } from 'node:url'

export const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..')
export const median = (list) => [...list].sort((a, b) => a - b)[list.length >> 1]
export const show = (ms) => (ms < 0.095 ? ms.toFixed(2) : ms < 10 ? ms.toFixed(1) : Math.round(ms).toLocaleString('en-US'))
export const load = () => os.loadavg()[0].toFixed(0)
/** What the saved results tell about the computer. */
export const computer = () => ({ processor: os.cpus()[0].model, threads: os.cpus().length, memory: `${Math.round(os.totalmem() / 2 ** 30)} GB`,
  date: new Date().toISOString().slice(0, 10) })

/** NAME=FOLDER of the command line. */
export const packagesOf = (args) => args.map((one) => ({ name: one.split('=')[0], folder: path.resolve(one.slice(one.indexOf('=') + 1)) }))

/** The folder of `samples` that `--public` or `--stress` names. Takes the option out of the command line. */
export const groupOf = (args) => ['public', 'stress'].find((name) => args.includes(`--${name}`) && args.splice(args.indexOf(`--${name}`), 1))

/** The documents to measure: those of the script, or those of a folder of `samples`. `only` has parts of file names. */
export function documentsOf(known, group, only) {
  const folder = `samples/${group}`
  const all = !group ? known : fs.readdirSync(path.join(ROOT, folder)).filter((name) => /\.hwpx?$/.test(name)).sort()
    .map((name) => ({ name, title: name, file: `${folder}/${name}` }))
  const found = all.filter((one) => !only || only.some((part) => one.name === part || one.file.includes(part)))
  if (!found.length) throw new Error(`No document has one of these texts in its name: ${only}`)
  return found
}

function chrome() {
  const known = [process.env.CHROME, '/usr/bin/chromium', '/usr/bin/google-chrome', '/usr/bin/chromium-browser',
    '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome']
  const found = known.find((one) => one && fs.existsSync(one))
  if (!found) throw new Error('Set CHROME to the program of Chromium or Chrome.')
  return found
}

/** Starts the browser. `run(act, p, d, more)` calls `act` in a new page, with { url, ...more } for package `p` and document `d`. */
export async function startBrowser(packages, documents) {
  const puppeteer = createRequire(path.join(ROOT, 'rhwp-studio/package.json'))('puppeteer-core')
  const types = { '.js': 'text/javascript', '.wasm': 'application/wasm' }
  const server = http.createServer((request, answer) => {
    const [, which, name] = new URL(request.url, 'http://x').pathname.split('/')
    if (!name) return answer.writeHead(200, { 'content-type': 'text/html' }).end('<!doctype html><title>measure</title>')
    const [p, d] = which.split('-').map(Number)
    answer.writeHead(200, { 'content-type': types[path.extname(name)] ?? 'application/octet-stream' })
    answer.end(name === 'document' ? documents[d].bytes : fs.readFileSync(path.join(packages[p].folder, path.basename(name))))
  })
  await new Promise((ready) => server.listen(0, '127.0.0.1', ready))
  const origin = `http://127.0.0.1:${server.address().port}`
  const browser = await puppeteer.launch({ executablePath: chrome(), headless: true, args: ['--no-sandbox'], protocolTimeout: 3600000 })
  return {
    async run(act, p, d, more) {
      const page = await browser.newPage()
      await page.goto(origin)
      const got = await page.evaluate(act, { url: `${origin}/${p}-${d}`, ...more })
      await page.close()
      return got
    },
    async close() { await browser.close(); server.close() },
  }
}
