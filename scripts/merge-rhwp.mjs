#!/usr/bin/env node
// Merges a version of rhwp into this fork and removes what the fork does not have. docs/MERGING.md explains the steps.
//   node scripts/merge-rhwp.mjs [COMMIT, TAG OR BRANCH OF RHWP] [--from ADDRESS OR FOLDER]
//   node scripts/merge-rhwp.mjs --unnamed    lists the files that nothing names, of the folders with a question mark
import { execFileSync, spawnSync } from 'node:child_process'
import { existsSync, readFileSync, writeFileSync } from 'node:fs'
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
const removed = rules.filter((rule) => !/^[?=+] /.test(rule)).map(pattern)
const ifNamed = rules.filter((rule) => rule.startsWith('? ')).map((rule) => pattern(rule.slice(2)))
const documents = rules.filter((rule) => rule.startsWith('+ ')).map((rule) => rule.slice(2))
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
    const text = readFileSync(file, 'utf8').normalize('NFC').replace(/^\s*(?:\/\/|\*).*$|https?:\/\/\S+/gm, '')
    for (const [, one] of text.matchAll(/["'`\t,]([^"'`\t\n]*\.[A-Za-z0-9]{2,5})(?=["'`\t,\s])/g)) names.add(one.replace(/^.*\//, ''))
    for (const [found] of text.matchAll(/(?:mydocs|pdf|samples|scripts|tools)\/[^"'`\t\n]*/g)) {
      const one = found.replace(/[\s)\].,;:]+$/, '').replace(/\/$/, '')
      if (!/\{[^}]*\}/.test(one)) paths.add(one)
      else if (one.split('/').length > 2 && !one.split('/')[1].includes('{'))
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
const [, from = 'https://github.com/edwardkim/rhwp.git'] = at < 0 ? [] : args.splice(at, 2)
const [version = 'main'] = args
if (git(['status', '--porcelain', '--untracked-files=no']).trim()) {
  console.error('Commit your changes first.')
  process.exit(1)
}

// Git fetches the history without the files. It gets a file only when a step needs it, so the many files that the fork does
// not have stay away.
for (const [key, value] of [['url', from], ['promisor', 'true'], ['partialclonefilter', 'blob:none']]) git(['config', `remote.rhwp.${key}`, value])
const whole = git(['rev-parse', '--is-shallow-repository']).trim() === 'true' ? ['--unshallow'] : []
git(['fetch', '--no-tags', '--filter=blob:none', ...whole, 'rhwp', version])
const theirs = git(['rev-parse', 'FETCH_HEAD^{commit}']).trim()
if (spawnSync('git', ['merge-base', '--is-ancestor', theirs, 'HEAD']).status === 0) {
  console.log(`The fork already has rhwp ${theirs.slice(0, 9)}.`)
  process.exit()
}

/** The files of a commit or tree: path to mode and blob. */
const filesOf = (tree) => new Map(lines(git(['ls-tree', '-r', '-z', tree])).map((entry) => [entry.slice(entry.indexOf('\t') + 1), entry.slice(0, entry.indexOf('\t')).replace(/ (?:blob|commit) /, ' ')]))
const treeOf = (files) => {
  const env = { ...process.env, GIT_INDEX_FILE: path.resolve(git(['rev-parse', '--git-path', 'merge-rhwp-index']).trim()) }
  const run = (args, input) => execFileSync('git', args, { env, input, encoding: 'utf8', maxBuffer: 2 ** 30 })
  run(['read-tree', '--empty'])
  run(['update-index', '-z', '--index-info'], [...files].map(([file, blob]) => `${blob}\t${file}\0`).join(''))
  return run(['write-tree']).trim()
}

// 1. Leave out what the fork does not have: files that it deleted, and new ones that the list names.
const ours = filesOf('HEAD')
const old = filesOf(git(['merge-base', 'HEAD', theirs]).trim())
const offered = filesOf(theirs)
const isDocument = (file) => documents.some((ending) => file.toLowerCase().endsWith(ending))
const isRemoved = (file) => !isDocument(file) && removed.some((one) => one.test(file))
const asked = (file) => !isDocument(file) && !isRemoved(file) && ifNamed.some((one) => one.test(file))
const without = (files) => treeOf([...files].filter(([file]) => ours.has(file) || !(old.has(file) || isRemoved(file) || asked(file))))

// 2. Merge in the database of Git, without the folder. Git follows moved files. The result also has the files with a
// conflict, with both versions in them.
const options = ['-c', 'merge.renames=true', '-c', 'merge.renameLimit=0', '-c', 'merge.directoryRenames=false']
const merge = spawnSync('git', [...options, 'merge-tree', '--write-tree', '-z', '--no-messages', `--merge-base=${without(old)}`, 'HEAD^{tree}', without(offered)], { encoding: 'utf8', maxBuffer: 2 ** 30 })
if (merge.status > 1) {
  console.error(merge.stderr.trim())
  process.exit(1)
}
const [merged, ...unfinished] = lines(merge.stdout)
const open = new Map()
for (const entry of unfinished) {
  const [info, file] = entry.split('\t')
  open.set(file, [...(open.get(file) ?? []), info])
}
const result = filesOf(merged)
for (const file of own) {
  if (ours.has(file)) result.set(file, ours.get(file))
  open.delete(file)
}
let now = treeOf(result)
git(['read-tree', '-m', '-u', 'HEAD', now])

// 3. New files of the folders with a question mark come only if something names them.
const isNamed = naming()
let back = 0
for (const [file, blob] of offered) {
  if (result.has(file) || ours.has(file) || !asked(file) || !isNamed(file)) continue
  result.set(file, blob)
  if (old.has(file)) back += 1
}
const last = treeOf(result)
git(['read-tree', '-m', '-u', now, last])
now = last

// 4. Tell Git about the conflicts and the second parent.
const stages = [...open].map(([file, infos]) => `0 ${'0'.repeat(40)}\t${file}\0${infos.map((info) => `${info}\t${file}\0`).join('')}`)
if (stages.length) git(['update-index', '-z', '--index-info'], stages.join(''))
const place = (name) => git(['rev-parse', '--git-path', name]).trim()
writeFileSync(place('MERGE_HEAD'), `${theirs}\n`)
writeFileSync(place('MERGE_MSG'), `Merge rhwp ${theirs.slice(0, 9)}\n`)

const count = (kind) => lines(git(['diff-tree', '-r', '-z', '--name-only', '--no-renames', `--diff-filter=${kind}`, 'HEAD', now])).length
console.log(`rhwp ${theirs.slice(0, 9)}: ${count('A')} files are new, ${count('M')} changed, ${count('D')} gone.`)
console.log(`${back} files that the fork had removed came back, because a test names them now.`)
console.log(`${open.size} files have a conflict:`)
for (const file of open.keys()) console.log(`  ${file}`)
console.log('Next: docs/MERGING.md, step 3.')
