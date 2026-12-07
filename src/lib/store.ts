import { computed, reactive } from 'vue'
import { api, errText } from './api'
import type { Config, InitInfo, WordEntry } from './types'

interface Store {
  init: InitInfo | null
  words: WordEntry[]
  selectedId: string | null
  loadingWords: boolean
  draftConfig: Config | null
}

export const store = reactive<Store>({
  init: null,
  words: [],
  selectedId: null,
  loadingWords: false,
  draftConfig: null,
})

export const selectedWord = computed<WordEntry | null>(
  () => store.words.find((w) => w.id === store.selectedId) ?? null,
)

export async function loadInit() {
  store.init = await api.init()
  store.draftConfig = JSON.parse(JSON.stringify(store.init.config))
}

export async function loadWords() {
  store.loadingWords = true
  try {
    store.words = await api.vocabulary.list()
    if (store.selectedId && !store.words.some((w) => w.id === store.selectedId)) {
      store.selectedId = null
    }
  } catch (e) {
    throw new Error(errText(e))
  } finally {
    store.loadingWords = false
  }
}
