// The keys of a person: letters of an English keyboard, and the Korean keyboard with two sets, where several keys make one syllable.
//
// A text can have mistakes: `{teh}the` types "teh", removes it with Backspace, and types "the". `textOf` gives the text that stays.

const FIRST = [...'ㄱㄲㄴㄷㄸㄹㅁㅂㅃㅅㅆㅇㅈㅉㅊㅋㅌㅍㅎ']
const VOWELS = [...'ㅏㅐㅑㅒㅓㅔㅕㅖㅗㅘㅙㅚㅛㅜㅝㅞㅟㅠㅡㅢㅣ']
const LAST = ['', ...'ㄱㄲㄳㄴㄵㄶㄷㄹㄺㄻㄼㄽㄾㄿㅀㅁㅂㅄㅅㅆㅇㅈㅊㅋㅌㅍㅎ']
/** The signs that need two keys. */
const PAIRS = { ㅘ: 'ㅗㅏ', ㅙ: 'ㅗㅐ', ㅚ: 'ㅗㅣ', ㅝ: 'ㅜㅓ', ㅞ: 'ㅜㅔ', ㅟ: 'ㅜㅣ', ㅢ: 'ㅡㅣ', ㄳ: 'ㄱㅅ', ㄵ: 'ㄴㅈ', ㄶ: 'ㄴㅎ', ㄺ: 'ㄹㄱ', ㄻ: 'ㄹㅁ',
  ㄼ: 'ㄹㅂ', ㄽ: 'ㄹㅅ', ㄾ: 'ㄹㅌ', ㄿ: 'ㄹㅍ', ㅀ: 'ㄹㅎ', ㅄ: 'ㅂㅅ' }
const JOINED = Object.fromEntries(Object.entries(PAIRS).map(([one, two]) => [two, one]))
const isKorean = (letter) => letter >= '가' && letter <= '힣'

/** The text without its mistakes. */
export const textOf = (script) => script.replace(/\{[^}]*\}/g, '')

/** The keys of a syllable, or the letter itself. */
function keysOf(letter) {
  if (!isKorean(letter)) return [letter]
  const code = letter.charCodeAt(0) - 0xac00
  return [FIRST[Math.floor(code / 588)], VOWELS[Math.floor((code % 588) / 28)], LAST[code % 28]].filter(Boolean).flatMap((sign) => [...(PAIRS[sign] ?? sign)])
}
const shown = ([first, vowel, last]) => (!first ? '' : !vowel ? first
  : String.fromCharCode(0xac00 + FIRST.indexOf(first) * 588 + VOWELS.indexOf(vowel) * 28 + LAST.indexOf(last ?? '')))

/**
 * The steps for a text. Each step is one key:
 *   { key }                  a letter, Enter, Tab or Backspace
 *   { insert }               a sign that no key has, from the window of the system for emojis
 *   { commit, compose }      a key of the Korean keyboard: `commit` is ready, and `compose` is the syllable that the person still types
 */
export function stepsOf(script) {
  const steps = []
  let now = [] // the syllable in work, with its signs
  let typed = 0 // the letters of this mistake that are ready
  const end = () => { const text = shown(now); now = []; if (text) typed++; return text || undefined }
  const korean = (sign) => {
    const [first, vowel, last] = now
    let commit
    if (VOWELS.includes(sign)) {
      if (first && vowel && last) { // the last consonant starts the next syllable
        const parts = [...(PAIRS[last] ?? last)]
        const moves = parts.pop()
        now = [first, vowel, parts[0]].filter(Boolean)
        commit = end()
        now = [moves, sign]
      } else if (first && vowel) {
        if (JOINED[vowel + sign]) now = [first, JOINED[vowel + sign]]
        else throw new Error('A syllable starts with a consonant')
      } else now = [first, sign]
    } else if (first && vowel && !last && LAST.includes(sign)) now = [first, vowel, sign]
    else if (last && JOINED[last + sign]) now = [first, vowel, JOINED[last + sign]]
    else { commit = end(); now = [sign] }
    steps.push({ commit, compose: shown(now) })
  }
  const write = (text) => {
    for (const letter of text) {
      if (isKorean(letter)) for (const sign of keysOf(letter)) korean(sign)
      else {
        const commit = end()
        typed++
        if (letter > '~') steps.push({ commit, insert: letter })
        else steps.push({ commit, key: letter === '\n' ? 'Enter' : letter === '\t' ? 'Tab' : letter })
      }
    }
  }
  for (const part of script.split(/(\{[^}]*\})/)) {
    if (!part.startsWith('{')) { write(part); continue }
    // A syllable before the mistake is ready, so Backspace does not touch it.
    const commit = end()
    if (commit) steps.push({ commit, silent: true })
    typed = 0
    write(part.slice(1, -1))
    while (now.length) { // Backspace removes the signs of the syllable in work one after the other
      const last = PAIRS[now.at(-1)]
      if (last) now[now.length - 1] = last[0]
      else now.pop()
      steps.push({ compose: shown(now), back: true })
    }
    for (; typed > 0; typed--) steps.push({ key: 'Backspace' })
  }
  const commit = end()
  if (commit) steps.push({ commit, silent: true })
  return steps
}

/** Numbers between 0 and 1 from a fixed seed. */
export function chance(seed) {
  let state = seed >>> 0
  return () => {
    state = (state + 0x6d2b79f5) >>> 0
    let x = Math.imul(state ^ (state >>> 15), state | 1)
    x ^= x + Math.imul(x ^ (x >>> 7), x | 61)
    return ((x ^ (x >>> 14)) >>> 0) / 4294967296
  }
}
