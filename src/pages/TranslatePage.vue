<script setup lang="ts">
import { ref } from 'vue'
import { NButton, NInput, NIcon, NRadioGroup, NRadioButton } from 'naive-ui'
import { Eraser } from '@vicons/tabler'
import TranslateIcon from '../components/TranslateIcon.vue'
import { emit } from '@tauri-apps/api/event'
import ResultCard from '../components/ResultCard.vue'
import { api, errText } from '../lib/api'
import { message } from '../lib/feedback'
import type { QueryResponse } from '../lib/types'
import { loadWords } from '../lib/store'

const text = ref('')
const response = ref<QueryResponse | null>(null)
const loading = ref(false)
const error = ref<string | null>(null)
const place = ref<'inline' | 'popup'>('inline')

async function query(force = false) {
  const t = text.value.trim()
  if (!t) {
    message.warning('请输入要查询的英文')
    return
  }
  if (place.value === 'popup' && !force) {
    try {
      await api.openPopupWithText(t)
    } catch (e) {
      message.error(errText(e))
    }
    return
  }
  response.value = null
  error.value = null
  loading.value = true
  try {
    response.value = await api.query(t, force)
  } catch (e) {
    error.value = errText(e)
  } finally {
    loading.value = false
  }
}

function openEntry(id: string) {
  emit('open-entry', id)
}

async function collect() {
  if (!response.value) return
  try {
    const r = await api.vocabulary.addFromLookup(response.value.lookup)
    if (r.status === 'exists') message.info('该单词已在词库中')
    else message.success('已收藏到词库')
    response.value.in_vocabulary = true
    response.value.vocabulary = r.entry
    await loadWords()
  } catch (e) {
    message.error(errText(e))
  }
}

function onKey(e: KeyboardEvent) {
  if ((e.ctrlKey || e.metaKey) && e.key === 'Enter') query()
}
</script>

<template>
  <div class="translate">
    <div class="card input-card">
      <NInput
        v-model:value="text"
        type="textarea"
        placeholder="输入英文单词、短语或句子，Ctrl + Enter 查询"
        :autosize="{ minRows: 4, maxRows: 10 }"
        @keydown="onKey"
      />
      <div class="bar">
        <span class="muted small">结果显示：</span>
        <NRadioGroup v-model:value="place" size="small">
          <NRadioButton value="inline">本页面</NRadioButton>
          <NRadioButton value="popup">浮窗</NRadioButton>
        </NRadioGroup>
        <div class="spacer" />
        <NButton quaternary size="small" @click="text = ''; response = null; error = null">
          <template #icon><NIcon :component="Eraser" /></template>
          清空
        </NButton>
        <NButton type="primary" size="small" :loading="loading" @click="query()">
          <template #icon><NIcon :component="TranslateIcon" /></template>
          查询
        </NButton>
      </div>
    </div>
    <div v-if="response || error || loading" class="card result-card">
      <ResultCard
        :response="response"
        :loading="loading"
        :error="error"
        @collect="collect"
        @open-entry="openEntry"
        @retry="query()"
        @requery="query(true)"
      />
    </div>
    <div v-else class="placeholder muted">
      日常使用时，在其他应用里选中英文后按快捷键即可弹出翻译浮窗。
    </div>
  </div>
</template>

<style scoped>
.translate {
  padding: 20px;
  display: flex;
  flex-direction: column;
  gap: 16px;
  height: 100%;
  overflow: auto;
}
.input-card {
  padding: 14px;
}
.bar {
  display: flex;
  align-items: center;
  gap: 10px;
  margin-top: 10px;
}
.small {
  font-size: 13px;
}
.result-card {
  padding: 18px 20px;
}
.placeholder {
  text-align: center;
  padding: 40px;
}
</style>
