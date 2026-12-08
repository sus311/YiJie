<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { NEmpty, NIcon, NInput, NPagination } from 'naive-ui'
import { Search, X } from '@vicons/tabler'
import WordDetail from '../components/WordDetail.vue'
import { store, selectedWord, loadWords } from '../lib/store'
import { api, errText } from '../lib/api'
import { message } from '../lib/feedback'
import { formatMeaning } from '../lib/meaning'

const PAGE_SIZE = 25
const keyword = ref('')
const pageNumber = ref(1)
const filtered = computed(() => {
  const k = keyword.value.trim().toLowerCase()
  if (!k) return store.words
  return store.words.filter(
    (w) => w.word.toLowerCase().includes(k) || w.meaning.toLowerCase().includes(k),
  )
})
const pageWords = computed(() =>
  filtered.value.slice((pageNumber.value - 1) * PAGE_SIZE, pageNumber.value * PAGE_SIZE),
)
const pageCount = computed(() => Math.max(1, Math.ceil(filtered.value.length / PAGE_SIZE)))

// 搜索词变化或删除后页数减少时，回到有效页
watch(
  () => [keyword.value, filtered.value.length],
  () => {
    const lastPage = Math.max(1, Math.ceil(filtered.value.length / PAGE_SIZE))
    if (pageNumber.value > lastPage) pageNumber.value = lastPage
  },
)
watch(keyword, () => {
  pageNumber.value = 1
})

function firstSense(meaning: string) {
  return formatMeaning(meaning.split('\n')[0])
}

const detailOpen = ref(false)

function openDetail(id: string) {
  store.selectedId = id
  detailOpen.value = true
}

function closeDetail() {
  detailOpen.value = false
}

// 详情浮层内翻页：按当前过滤结果顺序切换
function navDetail(dir: number) {
  const list = filtered.value
  if (!list.length) return
  const idx = list.findIndex((w) => w.id === store.selectedId)
  const next = list[(idx + dir + list.length) % list.length]
  store.selectedId = next.id
}

// 其他窗口（划词浮窗等）选中词条时打开详情浮层
watch(
  () => store.selectedId,
  (id) => {
    if (id && store.words.some((w) => w.id === id)) detailOpen.value = true
  },
)

function onKey(e: KeyboardEvent) {
  if (e.key === 'Escape') closeDetail()
}

onMounted(async () => {
  window.addEventListener('keydown', onKey)
  try {
    await loadWords()
  } catch (e) {
    message.error(errText(e))
  }
})
onBeforeUnmount(() => window.removeEventListener('keydown', onKey))

async function remove(id: string) {
  try {
    await api.vocabulary.remove(id)
    if (store.selectedId === id) store.selectedId = null
    closeDetail()
    await loadWords()
    message.success('已删除')
  } catch (e) {
    message.error(errText(e))
  }
}
</script>

<template>
  <div class="vocab">
    <div class="toolbar">
      <NInput v-model:value="keyword" clearable size="small" placeholder="搜索单词或释义">
        <template #prefix><NIcon :component="Search" /></template>
      </NInput>
      <span class="count muted">{{ filtered.length }} / {{ store.words.length }} 个单词</span>
    </div>
    <div class="list-wrap">
      <div v-if="filtered.length" class="list">
        <button
          v-for="w in pageWords"
          :key="w.id"
          class="row-item"
          :class="{ active: detailOpen && w.id === store.selectedId }"
          type="button"
          @click="openDetail(w.id)"
        >
          <span class="w">{{ w.word }}</span>
          <span class="phonetic">{{ w.phonetic }}</span>
          <span class="gloss secondary">{{ firstSense(w.meaning) }}</span>
        </button>
      </div>
      <NEmpty
        v-else
        :description="keyword ? '没有匹配的单词' : '词库还是空的，查询单词后点击「收藏」'"
        style="margin-top: 60px"
      />
    </div>
    <div v-if="filtered.length" class="pager">
      <span class="muted pager-note">每页 {{ PAGE_SIZE }} 个 · 共 {{ pageCount }} 页</span>
      <NPagination v-model:page="pageNumber" :page-size="PAGE_SIZE" :item-count="filtered.length" size="small" />
    </div>

    <div v-if="detailOpen && selectedWord" class="overlay" @click.self="closeDetail">
      <div class="panel card" role="dialog" aria-modal="true" :aria-label="selectedWord.word">
        <button class="close" type="button" aria-label="关闭详情" @click="closeDetail">
          <NIcon :component="X" :size="16" />
        </button>
        <WordDetail
          :entry="selectedWord"
          @delete="remove"
          @prev="navDetail(-1)"
          @next="navDetail(1)"
        />
      </div>
    </div>

  </div>
</template>

<style scoped>
.vocab {
  display: flex;
  flex-direction: column;
  height: 100%;
  min-height: 0;
}
.toolbar {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 12px 14px;
  border-bottom: 1px solid var(--border);
  background: var(--surface);
}
.count {
  font-size: 12px;
  white-space: nowrap;
}
.list-wrap {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
}
.list {
  display: flex;
  flex-direction: column;
  padding: 4px 14px;
}
.row-item {
  content-visibility: auto;
  contain-intrinsic-size: auto 40px;
  display: grid;
  grid-template-columns: 150px 130px 1fr;
  align-items: baseline;
  gap: 18px;
  padding: 12px 16px;
  border: 0;
  border-bottom: 1px solid var(--border);
  border-radius: 8px;
  background: transparent;
  text-align: left;
  cursor: pointer;
  font: inherit;
  color: inherit;
}
.row-item:hover {
  background: var(--accent-soft);
}
.row-item.active {
  background: var(--accent-soft);
}
.w {
  font-weight: 600;
  font-size: 15px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.phonetic {
  font-size: 13px;
  color: var(--text-2);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.gloss {
  font-size: 13px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.pager {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 14px;
  padding: 8px;
  border-top: 1px solid var(--border);
  background: var(--surface);
}
.pager-note {
  font-size: 12px;
}
.overlay {
  position: fixed;
  inset: 0;
  z-index: 30;
  background: rgba(8, 10, 30, 0.6);
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 24px;
}
.panel {
  position: relative;
  width: 560px;
  max-width: 100%;
  max-height: 100%;
  overflow-y: auto;
  box-shadow: var(--shadow);
}
.close {
  position: absolute;
  top: 10px;
  right: 10px;
  z-index: 1;
  width: 28px;
  height: 28px;
  display: flex;
  align-items: center;
  justify-content: center;
  border: 0;
  border-radius: 6px;
  background: transparent;
  color: var(--text-3);
  cursor: pointer;
}
.close:hover {
  background: var(--bg);
  color: var(--text);
}
</style>
