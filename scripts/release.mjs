#!/usr/bin/env node
// Builds the files that each release has: viewer.wasm.br, reader.wasm.br and LICENCES.txt.
//
//   node scripts/release.mjs FOLDER [COMMIT]
//
// FOLDER is `apps/web/engines/hwp` of Ntocc. It has the two small programs that call the engine: `viewer` draws documents,
// and `reader` reads their text. COMMIT is the commit of this repository to build, else HEAD. Changes without a commit are
// not in the files.
//
// The results are in output/release. Its folder `ntocc` has the files that Ntocc must change with the release.
// It needs the Rust version of rust-toolchain.toml with the target wasm32-unknown-unknown, and wasm-bindgen and wasm-opt.
// Set WASM_BINDGEN and WASM_OPT if they are not in PATH. The cache of wasm-pack has both.
import { execFileSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { fileURLToPath } from 'node:url'
import { brotliCompressSync, constants } from 'node:zlib'

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..')
const OUT = path.join(ROOT, 'output/release')
const WORK = path.join(ROOT, 'output/release-build')
const HOME = os.homedir()
const NAMES = ['reader', 'viewer']

const [folder, revision = 'HEAD'] = process.argv.slice(2)
if (!folder) throw new Error('Give the folder apps/web/engines/hwp of Ntocc')
const programs = path.resolve(folder)
const text = (command, args, cwd = ROOT) => execFileSync(command, args, { cwd, encoding: 'utf8', maxBuffer: 1 << 30 }).trim()
const commit = text('git', ['rev-parse', '--verify', `${revision}^{commit}`])
const rust = /channel = "(.*)"/.exec(text('git', ['show', `${commit}:rust-toolchain.toml`]))[1]
const binding = /name = "wasm-bindgen"\nversion = "(.*)"/.exec(text('git', ['show', `${commit}:Cargo.lock`]))[1]
const bindgen = process.env.WASM_BINDGEN ?? 'wasm-bindgen'
const optimizer = process.env.WASM_OPT ?? 'wasm-opt'
if (text(bindgen, ['--version']) !== `wasm-bindgen ${binding}`) throw new Error(`wasm-bindgen ${binding} is necessary`)
console.log(`${commit}, Rust ${rust}, wasm-bindgen ${binding}, ${text(optimizer, ['--version'])}`)

// The source of the commit, without its samples and web pages.
fs.rmSync(OUT, { recursive: true, force: true })
for (const old of ['.source', 'glue', ...NAMES]) fs.rmSync(path.join(WORK, old), { recursive: true, force: true })
fs.mkdirSync(path.join(WORK, '.source'), { recursive: true })
fs.mkdirSync(path.join(OUT, 'ntocc'), { recursive: true })
const source = execFileSync('git', ['archive', commit, 'Cargo.toml', 'Cargo.lock', 'LICENSE', 'THIRD_PARTY_LICENSES.md',
  'llms.txt', 'src', 'crates', 'vendor', 'assets', 'data', 'saved'], { cwd: ROOT, maxBuffer: 1 << 30 })
execFileSync('tar', ['-x', '-C', path.join(WORK, '.source')], { input: source })
for (const name of NAMES) fs.cpSync(path.join(programs, name), path.join(WORK, name), { recursive: true })
// The engine decides the version of wasm-bindgen. Ntocc gets the changed file with the other ones.
const settings = fs.readFileSync(path.join(programs, 'Cargo.toml'), 'utf8').replace(/^wasm-bindgen = "=.*"$/m, `wasm-bindgen = "=${binding}"`)
for (const place of [WORK, path.join(OUT, 'ntocc')]) fs.writeFileSync(path.join(place, 'Cargo.toml'), settings)
// The versions of the packages are the ones that the tests of the engine used.
fs.copyFileSync(path.join(WORK, '.source/Cargo.lock'), path.join(WORK, 'Cargo.lock'))

// The compiler writes the names of folders into its files. The last rule that fits wins, so the general folder is first.
const cargo = process.env.CARGO_HOME ?? path.join(HOME, '.cargo')
const RUSTFLAGS = ['-C link-arg=--max-memory=1073741824', '-C link-arg=-zstack-size=4194304',
  ...[HOME, cargo, WORK].map((from) => `--remap-path-prefix=${from}=`)].join(' ')
execFileSync('cargo', [`+${rust}`, 'build', '--release', '--target', 'wasm32-unknown-unknown'],
  { cwd: WORK, stdio: 'inherit', env: { ...process.env, RUSTFLAGS, CARGO_TARGET_DIR: path.join(WORK, 'target') } })

const files = {}
for (const name of NAMES) {
  // `no-modules`: Chrome starts no module worker in a frame without an origin.
  execFileSync(bindgen, ['--target', 'no-modules', '--no-typescript', '--out-dir', 'glue', '--out-name', name,
    `target/wasm32-unknown-unknown/release/hwp_${name}.wasm`], { cwd: WORK, stdio: 'inherit' })
  // Only what Chrome, Safari and Firefox know since 2023. With all kinds of WebAssembly, Chrome refuses the file.
  const wasm = path.join(OUT, `${name}.wasm`)
  execFileSync(optimizer, ['-Oz', '--mvp-features', '--enable-bulk-memory', '--enable-bulk-memory-opt', '--enable-mutable-globals',
    '--enable-nontrapping-float-to-int', '--enable-sign-ext', '--enable-reference-types', '--enable-multivalue',
    `glue/${name}_bg.wasm`, '-o', wasm], { cwd: WORK, stdio: 'inherit' })
  const data = fs.readFileSync(wasm)
  if (data.includes(HOME) || data.includes(`/${os.userInfo().username}/`)) throw new Error(`${name}.wasm contains the folder of the user`)
  const packed = brotliCompressSync(data, { params: {
    [constants.BROTLI_PARAM_QUALITY]: 11, [constants.BROTLI_PARAM_LGWIN]: 24, [constants.BROTLI_PARAM_SIZE_HINT]: data.length } })
  fs.writeFileSync(`${wasm}.br`, packed)
  fs.copyFileSync(path.join(WORK, 'glue', `${name}.js`), path.join(OUT, 'ntocc', `${name}.js`))
  files[`${name}.wasm`] = { sha256: createHash('sha256').update(data).digest('hex'), size: data.length }
  console.log(`${name}.wasm.br: ${packed.length} bytes, unpacked ${data.length}`)
}
execFileSync('node', [path.join(programs, 'licences.mjs'), path.join(OUT, 'LICENCES.txt')], { cwd: WORK, stdio: 'inherit' })
// Hancom requires this sentence in each program that follows its published documents.
const notice = fs.readFileSync(path.join(ROOT, 'src/lib.rs'), 'utf8').match(/HANCOM_NOTICE: &str =\s*"([^"]+)"/)[1]
fs.appendFileSync(path.join(OUT, 'LICENCES.txt'), `\n${notice}\n`)
for (const name of ['LICENCES.txt', 'Cargo.lock']) fs.copyFileSync(path.join(name === 'Cargo.lock' ? WORK : OUT, name), path.join(OUT, 'ntocc', name))
const from = 'https://github.com/Pocketart/rocket-hwp/releases/download/TAG/'
fs.writeFileSync(path.join(OUT, 'ntocc/engine.json'), `${JSON.stringify({ from, files }, null, 2)}\n`)
