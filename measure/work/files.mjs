#!/usr/bin/env node
// Helps tools/hancom_mac/work.py with what only this folder can do.
//
//   node measure/work/files.mjs texts FILE             # all texts of a document
//   node measure/work/files.mjs photos FOLDER COUNT    # the photos of the work, each one different
import fs from 'node:fs'
import path from 'node:path'
import { ROOT } from '../browser.mjs'
import { photosOf } from './documents.mjs'
import { every, readDocument } from './reader.mjs'
import { startChrome } from './stage.mjs'

const [what, target, count] = process.argv.slice(2)
if (what === 'texts') {
  const { paragraphs } = await readDocument(path.join(ROOT, 'pkg'), new Uint8Array(fs.readFileSync(target)))
  console.log([...every(paragraphs)].map(({ para }) => para.text).join('\n'))
} else {
  const browser = await startChrome()
  for (const [i, photo] of (await photosOf(await browser.newPage(), Number(count))).entries()) fs.copyFileSync(photo.file, path.join(target, `${String(i + 1).padStart(2, '0')}${path.extname(photo.file)}`))
  await browser.close()
}
