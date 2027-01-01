#!/usr/bin/env node
// Makes the documents that the tests compare with Hancom's program: it does the work of each part one time in the finished editor, and
// keeps each document as it is at the end, as HWP and as HWPX.
//
//   node measure/work/references.mjs FOLDER [PART...]
//   tools/hancom_mac/export.sh PDFS FOLDER/*.hwp             # Hancom's program makes the PDFs
//   .venv/bin/python measure/add_document.py FOLDER --work   # adds them to samples/work, with the PDF beside each document
//
// The photos are small ones, and the report of 252 pages is not there, because its file has 20 MB.
import fs from 'node:fs'
import path from 'node:path'
import { ROOT } from '../browser.mjs'
import { DOCUMENTS } from './documents.mjs'
import { play } from './play.mjs'
import { engineOf } from './reader.mjs'
import { PARTS } from './scenes.mjs'
import { openEditor, startChrome, startServer } from './stage.mjs'

const [folder, ...only] = process.argv.slice(2)
if (!folder) { console.error('node measure/work/references.mjs FOLDER [PART...]'); process.exit(2) }
const nameOf = (file) => Object.entries(DOCUMENTS).find(([, one]) => one.path === file)?.[0]
const pkg = path.join(ROOT, 'pkg')
const parts = PARTS.filter(({ name }) => (only.length ? only.includes(name) : !['write-new', 'write-report', 'session', 'first', 'photos-report'].includes(name)))
fs.mkdirSync(folder, { recursive: true })
const server = await startServer(path.join(ROOT, 'rhwp-studio/dist'))
const { HwpDocument } = await engineOf(pkg)
let wrong = 0
const lane = async () => {
  // The pages of one browser have the same clipboard.
  const browser = await startChrome()
  for (let part; (part = parts.shift());) {
    const { me, close } = await openEditor(browser, server, { pace: 20, settings: part.settings })
    const result = await play(part, { me, folder: pkg, size: part.scene === 'photos' ? 'short' : 'quick', kept: true })
    await result.check()
    await close()
    for (const text of result.problems) { wrong++; console.error(`${part.name}: ${text}`) }
    for (const [file, bytes] of result.last) {
      const known = nameOf(file)
      if (!known || known === 'report') continue
      const name = path.join(folder, `${part.name}-${known}`)
      const document = new HwpDocument(bytes)
      fs.writeFileSync(`${name}.hwp`, document.exportHwp())
      fs.writeFileSync(`${name}.hwpx`, document.exportHwpx())
      console.log(`${name}: ${document.pageCount()} pages`)
      document.free()
    }
  }
  await browser.close()
}
await Promise.all([lane(), lane(), lane()])
server.close()
process.exit(wrong ? 1 : 0)
