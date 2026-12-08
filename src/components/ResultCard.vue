<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { NButton, NIcon, NTag, NSpin, NTooltip } from 'naive-ui'
import { Star, Refresh, Copy, ChevronDown, ChevronUp } from '@vicons/tabler'
import { writeText } from '@tauri-apps/plugin-clipboard-manager'
import type { QueryResponse } from '../lib/types'
import { message } from '../lib/feedback'
import { formatMeaning } from '../lib/meaning'

const props = defineProps<{
  response: QueryResponse | null
  loading?: boolean
  error?: string | null
  /** 紧凑模式（浮窗） */
  compact?: boolean
}>()

const emit = defineEmits<{
  (e: 'collect', lookup: QueryResponse['lookup']): void
  (e: 'open-entry', id: string): void
  (e: 'retry'): void
  (e: 'requery'): void
}>()

const isWord = computed(() => props.response?.lookup.kind === 'word')
const wordEntry = computed(() => {
  const l = props.response?.lookup
  return l?.kind === 'word' ? l : null
})

// 例句默认收起，需要时再展开。每次换成新的查询结果都重新收起。
const examplesOpen = ref(false)
watch(() => props.response, () => {
  examplesOpen.value = false
})

async function copy(text: string) {
  if (!text) return
  await writeText(text)
  message.success('已复制')
}
</script>

<template>
  <div class="result" :class="{ compact }">
    <div v-if="loading" class="state">
      <NSpin size="small" />
      <span class="muted">正在查询，请稍候</span>
    </div>
    <div v-else-if="error && !response" class="state error">
      <div>{{ error }}</div>
      <NButton size="small" tertiary @click="emit('retry')">重试</NButton>
    </div>
    <template v-else-if="response">
      <div v-if="response.notice" class="notice">{{ response.notice }}</div>

      <!-- 单词 -->
      <template v-if="isWord && wordEntry">
        <div class="head">
          <div class="word">{{ wordEntry.word }}</div>
          <NButton quaternary circle size="tiny" aria-label="复制单词" @click="copy(wordEntry.word)">
            <template #icon><NIcon :component="Copy" /></template>
          </NButton>
          <div v-if="wordEntry.phonetic" class="phonetic">{{ wordEntry.phonetic }}</div>
          <NTag v-if="wordEntry.part_of_speech" size="small" :bordered="false" round>{{ wordEntry.part_of_speech }}</NTag>
          <div class="spacer" />
          <NButton
            v-if="response.in_vocabulary"
            size="small"
            type="success"
            secondary
            @click="response.vocabulary && emit('open-entry', response.vocabulary.id)"
          >
            <template #icon><NIcon :component="Star" /></template>
            已收藏
          </NButton>
          <NButton v-else size="small" type="primary" secondary @click="emit('collect', response.lookup)">
            <template #icon><NIcon :component="Star" /></template>
            收藏
          </NButton>
        </div>
        <div class="meaning">{{ formatMeaning(wordEntry.meaning) }}</div>
        <template v-if="wordEntry.examples.length">
          <NButton
            class="examples-toggle"
            quaternary
            size="tiny"
            :aria-expanded="examplesOpen"
            @click="examplesOpen = !examplesOpen"
          >
            <template #icon><NIcon :component="examplesOpen ? ChevronUp : ChevronDown" /></template>
            {{ examplesOpen ? '收起例句' : `例句（${wordEntry.examples.length}）` }}
          </NButton>
          <div v-if="examplesOpen" class="examples">
            <div v-for="(ex, i) in wordEntry.examples" :key="i" class="example">
              <div class="en">{{ ex.english }}</div>
              <div v-if="ex.chinese" class="zh secondary">{{ ex.chinese }}</div>
            </div>
          </div>
        </template>
        <div class="actions">
          <NTooltip trigger="hover">
            <template #trigger>
              <NButton quaternary size="tiny" :loading="loading" @click="emit('requery')">
                <template #icon><NIcon :component="Refresh" /></template>
                重新查询
              </NButton>
            </template>
            重新离线翻译
          </NTooltip>
        </div>
      </template>

      <!-- 短语 -->
      <template v-else-if="response.lookup.kind === 'phrase'">
        <div class="head">
          <div class="word phrase">{{ response.lookup.text }}</div>
          <NTag size="small" :bordered="false" round>短语</NTag>
        </div>
        <div class="meaning">{{ formatMeaning(response.lookup.meaning) }}</div>
        <div v-if="response.lookup.note" class="note secondary">{{ response.lookup.note }}</div>
        <div class="actions">
          <NButton quaternary size="tiny" @click="copy(response.lookup.text)">复制原文</NButton>
          <NButton quaternary size="tiny" @click="copy(response.lookup.meaning)">复制释义</NButton>
        </div>
      </template>

      <!-- 句子 -->
      <template v-else-if="response.lookup.kind === 'sentence'">
        <div class="translation">{{ response.lookup.translation }}</div>
        <div class="actions">
          <NButton quaternary size="tiny" @click="copy(response.lookup.translation)">复制译文</NButton>
        </div>
      </template>

      <div class="meta">
        <span v-if="response.from_cache" class="muted">来自缓存</span>
        <span v-if="isWord && response.in_vocabulary && response.vocabulary" class="muted">
          词条更新于 {{ response.vocabulary.updated_at }}
        </span>
      </div>
    </template>
    <div v-else class="state muted">没有内容</div>
  </div>
</template>

<style scoped>
.result {
  display: flex;
  flex-direction: column;
  gap: 10px;
}
.state {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 18px 4px;
}
.state.error {
  color: var(--danger);
  justify-content: space-between;
}
.notice {
  background: var(--warn-soft);
  color: var(--warn);
  padding: 6px 10px;
  border-radius: 6px;
  font-size: 13px;
}
.head {
  display: flex;
  align-items: center;
  gap: 10px;
  flex-wrap: wrap;
}
.word {
  font-size: 24px;
  font-weight: 600;
  letter-spacing: 0.2px;
}
.compact .word {
  font-size: 21px;
}
.word.phrase {
  font-size: 19px;
}
.meaning {
  font-size: 15px;
  white-space: pre-line;
}
.examples {
  display: flex;
  flex-direction: column;
  gap: 4px;
  padding: 8px 12px;
  background: var(--bg);
  border-radius: 6px;
}
.examples-toggle {
  align-self: flex-start;
  margin: -4px 0 0 -6px;
}
.example .en {
  color: var(--text);
}
.example .zh {
  font-size: 13px;
}
.note {
  font-size: 13px;
}
.diff {
  display: flex;
  align-items: center;
  gap: 10px;
  font-size: 13px;
  padding: 6px 10px;
  background: var(--bg);
  border-radius: 6px;
}
.actions {
  display: flex;
  gap: 4px;
  margin-top: -4px;
}
.meta {
  display: flex;
  gap: 12px;
  font-size: 12px;
}
.source {
  font-size: 13px;
}
.translation {
  font-size: 15px;
}
.result .source, .translation {
  white-space: pre-wrap;
  overflow-wrap: anywhere;
}
</style>
