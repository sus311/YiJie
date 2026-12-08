<script setup lang="ts">
import { NButton, NIcon, NTag } from 'naive-ui'
import { Trash, Copy, ChevronLeft, ChevronRight } from '@vicons/tabler'
import { writeText } from '@tauri-apps/plugin-clipboard-manager'
import type { WordEntry } from '../lib/types'
import { message, dialog } from '../lib/feedback'
import { formatMeaning } from '../lib/meaning'

const props = defineProps<{ entry: WordEntry | null }>()
const emit = defineEmits<{
  (e: 'edit', entry: WordEntry): void
  (e: 'delete', id: string): void
  (e: 'prev'): void
  (e: 'next'): void
}>()

async function copy(t: string) {
  await writeText(t)
  message.success('已复制')
}

function confirmDelete() {
  const entry = props.entry
  if (!entry) return
  dialog.warning({
    title: '删除词条',
    content: `确定删除「${entry.word}」吗？`,
    positiveText: '删除',
    negativeText: '取消',
    onPositiveClick: () => emit('delete', entry.id),
  })
}
</script>

<template>
  <div class="detail">
    <template v-if="entry">
      <div class="head">
        <div class="word">{{ entry.word }}</div>
        <div class="phonetic">{{ entry.phonetic }}</div>
        <NTag v-if="entry.part_of_speech" size="small" :bordered="false" round>{{ entry.part_of_speech }}</NTag>
        <NTag v-if="entry.edited" size="small" :bordered="false" round type="warning">已手动编辑</NTag>
      </div>
      <div class="section">
        <div class="label">中文释义</div>
        <div class="meaning">{{ formatMeaning(entry.meaning) }}</div>
      </div>
      <div v-if="entry.examples.length" class="section">
        <div class="label">例句</div>
        <div v-for="(ex, i) in entry.examples" :key="i" class="example">
          <div class="en">{{ ex.english }}</div>
          <div v-if="ex.chinese" class="zh secondary">{{ ex.chinese }}</div>
        </div>
      </div>
      <div class="meta muted">
        收藏于 {{ entry.created_at }}
        <span v-if="entry.updated_at !== entry.created_at">，更新于 {{ entry.updated_at }}</span>
      </div>
      <div class="actions">
        <NButton size="small" tertiary @click="emit('prev')">
          <template #icon><NIcon :component="ChevronLeft" /></template>
          上一个
        </NButton>
        <NButton size="small" tertiary @click="emit('next')">
          下一个
          <template #icon><NIcon :component="ChevronRight" /></template>
        </NButton>
        <div class="spacer" />
        <NButton size="small" tertiary @click="copy(`${entry.word} ${entry.meaning}`)">
          <template #icon><NIcon :component="Copy" /></template>
          复制
        </NButton>
        <NButton size="small" type="error" ghost @click="confirmDelete">
          <template #icon><NIcon :component="Trash" /></template>
          删除
        </NButton>
      </div>
    </template>
    <div v-else class="empty muted">在左侧选择一个单词查看详情</div>
  </div>
</template>

<style scoped>
.detail {
  padding: 20px 22px;
  display: flex;
  flex-direction: column;
  gap: 16px;
  height: 100%;
  overflow: auto;
}
.head {
  display: flex;
  align-items: center;
  gap: 10px;
  flex-wrap: wrap;
}
.word {
  font-size: 26px;
  font-weight: 600;
}
.section .label {
  font-size: 12px;
  color: var(--text-3);
  margin-bottom: 4px;
}
.meaning {
  font-size: 15px;
  white-space: pre-line;
}
.example {
  padding: 8px 12px;
  background: var(--bg);
  border-radius: 6px;
  margin-bottom: 6px;
}
.example .zh {
  font-size: 13px;
}
.meta {
  font-size: 12px;
}
.actions {
  display: flex;
  gap: 8px;
  flex-wrap: wrap;
  margin-top: auto;
  padding-top: 12px;
  border-top: 1px solid var(--border);
}
.empty {
  padding: 40px;
  text-align: center;
}
</style>
