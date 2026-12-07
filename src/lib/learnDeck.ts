import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { store } from './store'

export type LearnMode = 'order' | 'random'

const STORAGE_KEY = 'yijie.learn-mode'

function readSavedMode(): LearnMode {
  return localStorage.getItem(STORAGE_KEY) === 'random' ? 'random' : 'order'
}

function shuffle(length: number, avoidFirst: number | null): number[] {
  const indexes = Array.from({ length }, (_, i) => i)
  for (let i = length - 1; i > 0; i--) {
    const j = Math.floor(Math.random() * (i + 1))
    ;[indexes[i], indexes[j]] = [indexes[j], indexes[i]]
  }
  // 新一轮的第一个词不要和上一轮最后一个词相同
  if (length > 1 && indexes[0] === avoidFirst) {
    ;[indexes[0], indexes[1]] = [indexes[1], indexes[0]]
  }
  return indexes
}

/** 学习顺序：按词库顺序，或随机洗牌后逐个学（一轮内不重复，走完自动重新洗牌）。 */
export function useLearnDeck() {
  const mode = ref<LearnMode>(readSavedMode())
  const position = ref(0)
  const sequence = ref<number[]>([])

  const total = computed(() => store.words.length)
  const current = computed(() => store.words[sequence.value[position.value]] ?? null)
  const canPrev = computed(() => position.value > 0)
  const canNext = computed(() => (mode.value === 'random' ? total.value > 1 : position.value < total.value - 1))

  function rebuild() {
    sequence.value = mode.value === 'random' ? shuffle(total.value, null) : Array.from({ length: total.value }, (_, i) => i)
    position.value = 0
  }

  function next() {
    if (position.value < total.value - 1) {
      position.value++
    } else if (mode.value === 'random' && total.value > 1) {
      sequence.value = shuffle(total.value, sequence.value[position.value])
      position.value = 0
    }
  }

  function prev() {
    if (position.value > 0) position.value--
  }

  function setMode(value: LearnMode) {
    mode.value = value
    localStorage.setItem(STORAGE_KEY, value)
  }

  // 另一个窗口（主窗口或小窗）切换了模式时同步过来
  function onStorage(event: StorageEvent) {
    if (event.key === STORAGE_KEY) mode.value = readSavedMode()
  }

  watch([mode, total], rebuild, { immediate: true })
  onMounted(() => window.addEventListener('storage', onStorage))
  onBeforeUnmount(() => window.removeEventListener('storage', onStorage))

  return { mode, setMode, position, total, current, canPrev, canNext, next, prev }
}
