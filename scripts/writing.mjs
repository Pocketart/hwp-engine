#!/usr/bin/env node
// Checks the documents of this repository against docs/WRITING.md. It fails if one of them is not good enough.
//   node scripts/writing.mjs [FILE ...]
import { execFileSync } from 'node:child_process'
import { readFileSync } from 'node:fs'

/** Documents that are not ours to write: licences and notices, data of the program and of the tests, and packages of others. */
const SKIP = [/^LICENSE/, /^THIRD_PARTY/, /^(?:mydocs|vendor|samples|pdf|assets|data|ttfs|licenses)\//, /(?:^|\/)fixtures\//, /LICENSE|NOTICE/]
/** STE allows 20 words for an instruction and 25 for a description. We ask for 70 to 80 percent of STE. */
const LONG = 25
const LIMITS = { mean: 14, long: 4, passive: 20, contractions: 0, Korean: 0 }

const PASSIVE =
  /\b(?:is|are|was|were|be|been|being)\s+(?:\w+ly\s+|not\s+|only\s+|never\s+)?(\w+(?:ed|wn|pt|ght)|made|kept|sent|read|held|told|found|put|set|run|done|given|taken|written|shown|chosen|hidden)\b/i
const CONTRACTION = /\b(?:\w+n[’']t|(?:it|that|there|what|who)[’']s|(?:I|we|you|they)[’'](?:re|ve|ll|d|m))\b/i
const KOREAN = /[\p{Script=Hangul}]/u

/** The sentences of a Markdown file, without code, quotations and the examples in WRITING.md. */
function sentences(markdown) {
  const text = markdown
    .replace(/^---\n[\s\S]*?\n---\n/, '')
    .replace(/^## Examples\n[\s\S]*?(?=^## )/m, '')
    .replace(/```[\s\S]*?```/g, '\n\n')
  const blocks = []
  let open = ''
  const close = () => {
    if (open) blocks.push(open)
    open = ''
  }
  for (const line of text.split('\n').map((one) => one.trim())) {
    if (line.startsWith('|')) {
      close()
      blocks.push(...line.split('|').map((cell) => cell.trim()))
    } else if (line.startsWith('#')) {
      close()
      blocks.push(line.replace(/^#+\s*/, ''))
    } else if (!line || line.startsWith('<')) close()
    else {
      if (/^(?:[-*]|\d+\.)\s/.test(line)) close()
      open += ` ${line.replace(/^(?:[-*]|\d+\.)\s+(?:\[.\]\s)?/, '')}`
    }
  }
  close()
  return blocks
    .map((block) =>
      block
        .replace(/!?\[([^\]]*)\]\([^)]*\)/g, '$1')
        .replace(/`[^`]*`/g, 'X')
        .replace(/[“"][^”"]*[”"]/g, 'X')
        .replace(/\*/g, ''),
    )
    .flatMap((block) => block.split(/(?<=[.!?:])\s+(?=[\p{Lu}\d])/u))
    .map((sentence) => ({ sentence: sentence.trim(), words: sentence.match(/[\p{L}\d’'-]+/gu)?.length ?? 0 }))
}

const named = process.argv.slice(2)
const ours = () =>
  execFileSync('git', ['ls-files', '-z', '--cached', '--others', '--exclude-standard', '*.md'], { encoding: 'utf8' })
    .split('\0')
    .filter((file) => file && !SKIP.some((one) => one.test(file)))
let failed = false
const files = named.length ? named : ours()
for (const file of files) {
  const everything = sentences(readFileSync(file, 'utf8'))
  const all = everything.filter(({ words }) => words > 2)
  const share = (test) => (100 * all.filter(test).length) / (all.length || 1)
  const isLong = ({ words }) => words > LONG
  // A Korean name in brackets explains the English word before it.
  const korean = everything.filter(({ sentence }) => KOREAN.test(sentence.replace(/\([^)]*\)/g, '')))
  const total = all.reduce((sum, { words }) => sum + words, 0)
  const found = {
    mean: total / (all.length || 1),
    long: share(isLong),
    passive: share(({ sentence }) => PASSIVE.test(sentence)),
    contractions: share(({ sentence }) => CONTRACTION.test(sentence)),
    Korean: korean.length,
  }
  const wrong = Object.keys(LIMITS).filter((name) => found[name] > LIMITS[name])
  failed ||= wrong.length > 0
  if (!named.length && !wrong.length) continue
  console.log(
    `${file}: ${total} words, ${found.mean.toFixed(1)} in a sentence, ${found.long.toFixed(0)} % longer than ${LONG}, ` +
      `${found.passive.toFixed(0)} % passive${wrong.length ? `. Too much: ${wrong.join(', ')}` : ''}`,
  )
  const show = everything.filter(
    (one) =>
      isLong(one) || CONTRACTION.test(one.sentence) || korean.includes(one) || (named.length && PASSIVE.test(one.sentence)),
  )
  for (const { sentence, words } of show) console.log(`  ${String(words).padStart(3)}  ${sentence}`)
}
if (failed) {
  console.log('Rewrite these sentences. The rules are in docs/WRITING.md.')
  process.exitCode = 1
} else if (!named.length) console.log(`${files.length} documents follow docs/WRITING.md`)
