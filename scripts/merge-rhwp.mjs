#!/usr/bin/env node
// Merges a version of rhwp into this fork and removes what the fork does not have. docs/MERGING.md explains the steps.
//   node scripts/merge-rhwp.mjs [COMMIT, TAG OR BRANCH OF RHWP] [--from ADDRESS OR FOLDER]
//   node scripts/merge-rhwp.mjs --unnamed    lists the files that nothing names, of the folders with a question mark
import { execFileSync, spawnSync } from 'node:child_process'
import { existsSync, readFileSync, rmSync } from 'node:fs'
import path from 'node:path'
import { fileURLToPath } from 'node:url'

process.chdir(path.join(path.dirname(fileURLToPath(import.meta.url)), '..'))
const git = (args, input) =>
  execFileSync('git', args, { input, encoding: 'utf8', maxBuffer: 2 ** 30, stdio: ['pipe', 'pipe', 'inherit'] })
const lines = (text) => text.split('\0').filter(Boolean)

const rules = readFileSync('scripts/not-from-rhwp.txt', 'utf8')
  .split('\n')
  .filter((line) => line && !line.startsWith('#'))
const pattern = (rule) =>
  new RegExp(`^${rule.replace(/[.+^${}()|[\]\\]/g, '\\$&').replace(/\*/g, '[^/]*')}${rule.endsWith('/') ? '' : '$'}`)
const removed = rules.filter((rule) => !/^[?=] /.test(rule)).map(pattern)
const ifNamed = rules.filter((rule) => rule.startsWith('? ')).map((rule) => pattern(rule.slice(2)))
const own = new Set(rules.filter((rule) => rule.startsWith('= ')).map((rule) => rule.slice(2)))

/** Says whether the code, a test or a kept script names a file: its path, its folder, or its name in quotation marks. */
function naming() {
  const places = ['src', 'crates', 'tests', 'fuzz', 'bindings', 'rhwp-studio', 'npm', 'rhwp-shared', 'scripts', 'tools', 'measure']
  const texts = ['Cargo.toml', 'build.rs', ...places.map((place) => `${place}/*`)]
  const kinds = /\.(?:rs|toml|ts|js|mjs|cjs|py|sh|json|tsv|csv|txt)$/
  const paths = new Set()
  const names = new Set()
  const forms = []
  for (const file of lines(git(['ls-files', '-z', '--', ...texts]))) {
    if (!kinds.test(file) || !existsSync(file)) continue
    const text = readFileSync(file, 'utf8').normalize('NFC').replace(/^\s*(?:\/\/|\*).*$/gm, '')
    for (const [, one] of text.matchAll(/["'`\t,]([^"'`\t\n]*\.[A-Za-z0-9]{2,5})(?=["'`\t,\s])/g)) names.add(one.replace(/^.*\//, ''))
    for (const [found] of text.matchAll(/(?:mydocs|pdf|samples|scripts|tools)\/[^"'`\t\n]*/g)) {
      const one = found.replace(/[\s)\].,;:]+$/, '').replace(/\/$/, '')
      if (!/\{[^}]*\}/.test(one)) paths.add(one)
      else if (one.split('/').length > 2)
        forms.push(new RegExp(`^${one.split(/\{[^}]*\}/).map((part) => part.replace(/[.*+?^$()|[\]\\{}]/g, '\\$&')).join('[^/]*')}$`))
    }
  }
  return (file) => {
    const one = file.normalize('NFC')
    if (paths.has(one)) return true
    const parts = one.split('/')
    // A folder that a test names is a folder of test data. mydocs/pr/assets and the folders above it are too general.
    for (let depth = parts[0] === 'mydocs' ? 4 : 2; depth < parts.length; depth++) if (paths.has(parts.slice(0, depth).join('/'))) return true
    // Scripts and work diaries often have a general name, such as README.md.
    if (/^(?:samples|pdf)\//.test(one) && names.has(parts.at(-1))) return true
    return forms.some((form) => form.test(one))
  }
}

const args = process.argv.slice(2)
if (args[0] === '--unnamed') {
  const isNamed = naming()
  const files = lines(git(['ls-files', '-z'])).filter((file) => ifNamed.some((one) => one.test(file)) && !isNamed(file))
  process.stdout.write(files.map((file) => `${file}\n`).join(''))
  process.exit()
}

const at = args.indexOf('--from')
const [, from] = at < 0 ? [] : args.splice(at, 2)
const [version = 'main'] = args
if (git(['status', '--porcelain', '--untracked-files=no']).trim()) {
  console.error('Commit your changes first.')
  process.exit(1)
}
git(['fetch', '--no-tags', from ?? 'https://github.com/edwardkim/rhwp.git', version])
const theirs = git(['rev-parse', 'FETCH_HEAD']).trim()
const merge = spawnSync('git', ['-c', 'merge.renames=false', 'merge', '--no-commit', '--no-ff', theirs], { encoding: 'utf8', maxBuffer: 2 ** 30 })
if (!existsSync(path.resolve(git(['rev-parse', '--git-path', 'MERGE_HEAD']).trim()))) {
  console.log(merge.stdout.trim().slice(-2000) || merge.stderr.trim().slice(-2000))
  process.exit(merge.status ?? 1)
}

const states = () => {
  const stages = new Map()
  for (const entry of lines(git(['ls-files', '-z', '--unmerged']))) {
    const [info, file] = entry.split('\t')
    stages.set(file, `${stages.get(file) ?? ''}${info.split(' ')[2]}`)
  }
  return stages
}
const remove = (files) => {
  if (!files.length) return
  git(['update-index', '-z', '--force-remove', '--stdin'], files.map((file) => `${file}\0`).join(''))
  for (const file of files) rmSync(file, { force: true })
}
/** Puts one side of the merge into the index and the folder. */
const take = (commit, files) => {
  if (!files.length) return
  const tree = lines(git(['ls-tree', '-r', '-z', commit]))
  const wanted = new Set(files)
  const entries = tree.filter((entry) => wanted.has(entry.slice(entry.indexOf('\t') + 1)))
  // The first line of a file removes its unfinished stages.
  const zero = files.map((file) => `0 ${'0'.repeat(40)}\t${file}\0`).join('')
  git(['update-index', '-z', '--index-info'], zero + entries.map((entry) => `${entry.replace(' blob ', ' ')}\0`).join(''))
  git(['checkout-index', '-z', '--force', '--stdin'], files.map((file) => `${file}\0`).join(''))
}

// 1. What the fork never has, and its own version of some files.
const added = () => lines(git(['diff', '--cached', '--name-only', '-z', '--no-renames', '--diff-filter=A', 'HEAD']))
const isRemoved = (file) => removed.some((one) => one.test(file))
let open = states()
// Stages 1 and 3 without 2: the fork deleted this file, and rhwp changed it.
const deletedHere = [...open].filter(([, stages]) => stages === '13').map(([file]) => file)
remove([...new Set([...added(), ...deletedHere])].filter(isRemoved))
take('HEAD', [...open.keys()].filter((file) => own.has(file) && open.get(file).includes('2')))

// 2. New files of the folders with a question mark stay only if something names them.
const isNamed = naming()
const asked = (file) => !isRemoved(file) && ifNamed.some((one) => one.test(file))
const inQuestion = [...new Set([...added(), ...deletedHere])].filter(asked)
remove(inQuestion.filter((file) => !isNamed(file)))
// The fork removed these earlier, because nothing named them. Now a test does.
const now = new Set(lines(git(['ls-files', '-z'])))
const missing = lines(git(['ls-tree', '-r', '-z', '--name-only', theirs])).filter((file) => asked(file) && isNamed(file))
const back = missing.filter((file) => !now.has(file) || deletedHere.includes(file))
take(theirs, back)
// All other files that the fork deleted stay deleted.
open = states()
remove([...open].filter(([, stages]) => stages === '13').map(([file]) => file))

open = states()
const count = (filter) => lines(git(['diff', '--cached', '--name-only', '-z', '--no-renames', `--diff-filter=${filter}`, 'HEAD'])).length
console.log(`rhwp ${theirs.slice(0, 9)}: ${count('A')} files are new, ${count('M')} changed, ${count('D')} gone.`)
console.log(`${back.length} files came back because a test names them now.`)
console.log(`${open.size} files have a conflict:`)
for (const file of open.keys()) console.log(`  ${file}`)
console.log('Next: docs/MERGING.md, step 3.')
