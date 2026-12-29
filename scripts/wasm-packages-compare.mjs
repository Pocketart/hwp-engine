#!/usr/bin/env node
// Compares two WebAssembly packages of the engine in Node.js. Both must give the same pages and the same saved
// files. It also prints the size of each package, and with --time the time to open a file.
//
//   node scripts/wasm-packages-compare.mjs FIRST/pkg SECOND/pkg [--time] [FILE ...]
import crypto from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import zlib from 'node:zlib';

const time = process.argv.includes('--time');
const [first, second, ...names] = process.argv.slice(2).filter((arg) => arg !== '--time');
if (!second) {
  console.error('usage: wasm-packages-compare.mjs FIRST/pkg SECOND/pkg [--time] [FILE ...]');
  process.exit(2);
}
const files = names.length ? names : [
  'samples/k-water-rfp-2024.hwp',
  'samples/exam_kor.hwp',
  'samples/hwpx/exam_kor.hwpx',
  'samples/issue10455/cheonan-waste-plan-full-252p.hwp',
  'samples/issue10486/cheongju-taxi-report-173p.hwp',
];
const ROUNDS = 9;

// The number of functions with a variable of 128 bits. Only the SIMD instructions use this type.
function simdFunctions(wasm) {
  let at = 8;
  const number = () => {
    let value = 0;
    for (let shift = 0; ; shift += 7) {
      const byte = wasm[at++];
      value += (byte & 127) * 2 ** shift;
      if (byte < 128) return value;
    }
  };
  let found = 0;
  while (at < wasm.length) {
    const section = wasm[at++];
    const size = number();
    const end = at + size;
    if (section === 10) {
      for (let left = number(); left > 0; left -= 1) {
        const length = number();
        const next = at + length;
        let simd = false;
        for (let groups = number(); groups > 0; groups -= 1) {
          number();
          const type = wasm[at++];
          simd ||= type === 0x7b;
          if (type === 0x63 || type === 0x64) number(); // a reference with its own type
        }
        found += simd;
        at = next;
      }
    }
    at = end;
  }
  return found;
}

async function load(folder) {
  const engine = await import(pathToFileURL(path.resolve(folder, 'rhwp.js')).href);
  const wasm = fs.readFileSync(path.join(folder, 'rhwp_bg.wasm'));
  await engine.default({ module_or_path: wasm });
  const kib = (bytes) => `${(bytes.length / 1024).toFixed(0)} KiB`;
  console.log(`${folder}: ${kib(wasm)}, ${kib(zlib.gzipSync(wasm))} with gzip, ${simdFunctions(wasm)} functions with SIMD`);
  return engine;
}

const hash = (data) => crypto.createHash('sha256').update(data).digest('hex');

function results(engine, bytes) {
  const doc = new engine.HwpDocument(bytes);
  const pages = Math.min(doc.pageCount(), 20);
  const trees = Array.from({ length: pages }, (_, page) => doc.getPageLayerTree(page));
  const found = {
    pages: doc.pageCount(),
    trees: hash(trees.join('\n')),
    hwp: hash(doc.exportHwp()),
    hwpx: hash(doc.exportHwpx()),
  };
  doc.free();
  return found;
}

function open(engine, bytes) {
  const start = performance.now();
  const doc = new engine.HwpDocument(bytes);
  const spent = performance.now() - start;
  doc.free();
  return spent;
}
const median = (values) => values.sort((a, b) => a - b)[values.length >> 1];

const engines = [await load(first), await load(second)];
let different = 0;
for (const file of files) {
  const bytes = new Uint8Array(fs.readFileSync(file));
  const [a, b] = engines.map((engine) => results(engine, bytes));
  const wrong = Object.keys(a).filter((name) => a[name] !== b[name]);
  different += wrong.length > 0;
  let line = `${file}: ${wrong.length ? `DIFFERENT ${wrong.join(', ')}` : 'equal'}`;
  if (time) {
    const spent = [[], []];
    for (let round = 0; round < ROUNDS; round += 1) {
      for (const which of round % 2 ? [1, 0] : [0, 1]) spent[which].push(open(engines[which], bytes));
    }
    line += `, open ${median(spent[0]).toFixed(0)} ms and ${median(spent[1]).toFixed(0)} ms`;
  }
  console.log(line);
}
process.exit(different ? 1 : 0);
