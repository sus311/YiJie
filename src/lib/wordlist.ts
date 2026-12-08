import type { Lookup } from './types'
import { formatMeaning } from './meaning'

// 截图里是一堆单词（词表、菜单、标签）时，逐个翻译比整段当句子翻译准确得多。
const MAX_ITEMS = 60
// 单行最多这么多个词时，先整行当短语查一次，查不到才拆开。
const PHRASE_MAX_TOKENS = 5
const MAX_STOPWORD_RATIO = 0.15
const MAX_ZH_ITEM_LENGTH = 8
const SENTENCE_PUNCTUATION = /[.!?;:,。！？；：，]/
const ENGLISH_TOKEN = /^[A-Za-z][A-Za-z'-]*$/
const CHINESE_LINE = /^[\u3400-\u9fff]+$/
const SENSES_SHOWN = 3

const STOPWORDS = new Set(
  ('a an the of to in on at by for with from and or but not no is are was were be been being am do does did ' +
    'have has had will would can could should may might must it its this that these those i you he she we they ' +
    'me him her us them my your his our their as if than then so what which who whom how when where why')
    .split(' '),
)

export interface WordListPlan {
  items: string[]
  /** 单行且词数不多时，可能其实是一个短语，需要先整体查一次。 */
  mayBePhrase: boolean
}

export function planWordList(text: string): WordListPlan | null {
  if (SENTENCE_PUNCTUATION.test(text)) return null
  const lines = text.split(/\n+/).map((line) => line.trim()).filter(Boolean)
  const tokens = lines.flatMap((line) => line.split(/\s+/))

  if (lines.length >= 2 && lines.length <= MAX_ITEMS && lines.every((line) => CHINESE_LINE.test(line) && line.length <= MAX_ZH_ITEM_LENGTH)) {
    return { items: [...new Set(lines)], mayBePhrase: false }
  }

  if (tokens.length < 2 || tokens.length > MAX_ITEMS || !tokens.every((token) => ENGLISH_TOKEN.test(token))) return null
  const stopwords = tokens.filter((token) => STOPWORDS.has(token.toLowerCase())).length
  if (stopwords / tokens.length > MAX_STOPWORD_RATIO) return null
  const isSingleLine = lines.length === 1
  // 一行两个词（machine learning）按短语处理，不拆
  if (isSingleLine && tokens.length === 2) return null
  return { items: [...new Set(tokens)], mayBePhrase: isSingleLine && tokens.length <= PHRASE_MAX_TOKENS }
}

/** 每个词一行的简短释义：保留前几个义项，派生词带上说明。 */
export function briefMeaning(lookup: Lookup): string {
  if (lookup.kind === 'sentence') return lookup.translation
  const lines = formatMeaning(lookup.meaning).split('\n').filter(Boolean)
  const label = lines[0]?.startsWith('（') ? lines.shift() : ''
  const first = (lines[0] ?? '').split(/[,，]\s*/).slice(0, SENSES_SHOWN).join('，')
  return label ? `${first} ${label}` : first
}

export interface WordListRow {
  word: string
  phonetic: string
  meaning: string
}
