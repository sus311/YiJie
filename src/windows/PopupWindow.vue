<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from 'vue'
import { NButton, NIcon } from 'naive-ui'
import { X, Copy, Minus, Pinned } from '@vicons/tabler'
import { getCurrentWindow, monitorFromPoint } from '@tauri-apps/api/window'
import { LogicalSize, PhysicalPosition } from '@tauri-apps/api/dpi'
import { listen, emit } from '@tauri-apps/api/event'
import { writeText } from '@tauri-apps/plugin-clipboard-manager'
import { api, errText } from '../lib/api'
import type { QueryResponse } from '../lib/types'
import { message } from '../lib/feedback'
import ResultCard from '../components/ResultCard.vue'

const win = getCurrentWindow()
const pinned = win.label.startsWith('popup-pinned-')
// 钉住的窗口可以随时取消或恢复置顶；窗口本身保留，直到手动关闭。
const alwaysOnTop = ref(true)
document.documentElement.classList.add('popup-window')
const text = ref('')
const response = ref<QueryResponse | null>(null)
const loading = ref(false)
const error = ref<string | null>(null)
const root = ref<HTMLElement | null>(null)

let unlisten: (() => void) | null = null
let request = 0
let closing = false
// 点击钉住后，原浮窗要保留到新窗口渲染完成，期间失去焦点也不能关闭。
let pinning = false
let pinReadyNotified = false

async function query(t: string, force = false) {
  if (!t) return
  const current = ++request
  text.value = t
  response.value = null
  error.value = null
  loading.value = true
  try {
    const r = await api.query(t, force)
    if (current === request) response.value = r
  } catch (e) {
    if (current === request) error.value = errText(e)
  } finally {
    if (current === request) loading.value = false
  }
  if (pinned && current === request && !pinReadyNotified) {
    pinReadyNotified = true
    await fitHeight().catch((problem) => console.warn(problem))
    await api.popupPinnedReady()
  }
}

const isWordResult = () => response.value?.lookup.kind === 'word'

async function fitHeight() {
  await nextFrame()
  const el = root.value
  if (!el || closing) return
  const pos = await win.outerPosition()
  const monitor = await monitorFromPoint(pos.x + 1, pos.y + 1)
  const maxHeight = monitor ? Math.floor(monitor.workArea.size.height / monitor.scaleFactor) : 640
  const target = Math.max(120, Math.min(el.scrollHeight + 2, maxHeight, 640))
  await win.setSize(new LogicalSize(480, target))
  if (monitor) {
    const { position, size } = monitor.workArea
    const y = Math.round(Math.max(position.y, Math.min(pos.y, position.y + size.height - target * monitor.scaleFactor)))
    if (y !== pos.y) await win.setPosition(new PhysicalPosition(pos.x, y))
  }
}

function nextFrame() {
  return new Promise<void>((r) => requestAnimationFrame(() => r()))
}

async function collect() {
  if (!response.value) return
  try {
    const r = await api.vocabulary.addFromLookup(response.value.lookup)
    if (r.status === 'added') await emit('vocabulary-changed')
    if (r.status === 'exists') {
      message.info('该单词已在词库中')
      response.value.in_vocabulary = true
      response.value.vocabulary = r.entry
    } else {
      message.success('已收藏到词库')
      response.value.in_vocabulary = true
      response.value.vocabulary = r.entry
    }
  } catch (e) {
    message.error(errText(e))
  }
}

async function togglePin() {
  pinning = true
  try {
    await api.pinPopup(text.value, `翻译 - ${text.value.slice(0, 30)}`)
    // 新窗口通知就绪后会关闭本窗口；万一没有通知，几秒后自行关闭。
    setTimeout(close, 4000)
  } catch (e) {
    pinning = false
    message.error(errText(e))
  }
}

async function toggleAlwaysOnTop() {
  alwaysOnTop.value = !alwaysOnTop.value
  await win.setAlwaysOnTop(alwaysOnTop.value)
}

async function openEntry(id: string) {
  await emit('open-entry', id)
  await api.showMain()
  close()
}

async function copyText(t: string) {
  if (!t) return
  await writeText(t)
  message.success('已复制')
}

function close() {
  if (!closing) {
    closing = true
    void win.close()
  }
}

let observer: ResizeObserver | undefined

async function loadPending(initial = false) {
  const pending = await api.takePendingPopup()
  if (pending?.text) {
    void query(pending.text)
  } else if (pending?.error || initial) {
    request++
    text.value = ''
    loading.value = false
    error.value = pending?.error ?? '没有待查询的内容'
    response.value = null
  }
}

onMounted(async () => {
  window.addEventListener('keydown', onKey)
  if (root.value) {
    observer = new ResizeObserver(() => {
      void fitHeight().catch((error) => {
        if (!closing) console.warn(error)
      })
    })
    observer.observe(root.value)
  }
  let hasFocused = false
  const un1 = await win.onFocusChanged(({ payload: focused }) => {
    if (focused) hasFocused = true
    else if (hasFocused && !pinned && !pinning) close()
  })
  hasFocused = hasFocused || await win.isFocused()
  const un2 = await listen('popup-request', () => loadPending())
  unlisten = () => { un1(); un2() }
  await loadPending(true)
})

function onKey(e: KeyboardEvent) {
  if (e.key === 'Escape') close()
}

onBeforeUnmount(() => {
  observer?.disconnect()
  unlisten?.()
  window.removeEventListener('keydown', onKey)
})

// 标题栏拖动
function startDrag() {
  win.startDragging()
}
</script>

<template>
  <div ref="root" class="popup">
    <div class="titlebar" @mousedown="startDrag">
      <NButton
        v-if="pinned"
        class="pin-toggle"
        :class="{ on: alwaysOnTop }"
        quaternary
        circle
        size="tiny"
        :aria-label="alwaysOnTop ? '取消置顶' : '置顶'"
        :aria-pressed="alwaysOnTop"
        :title="alwaysOnTop ? '已置顶，点击取消置顶' : '点击置顶'"
        @mousedown.stop
        @click="toggleAlwaysOnTop"
      >
        <template #icon><NIcon :component="Pinned" /></template>
      </NButton>
      <span class="title">翻译</span>
      <div class="spacer" />
      <NButton v-if="!pinned" quaternary circle size="tiny" aria-label="钉住" title="钉住（置顶保留）" @mousedown.stop @click="togglePin">
        <template #icon><NIcon :component="Pinned" /></template>
      </NButton>
      <NButton v-else quaternary circle size="tiny" aria-label="最小化" title="最小化到任务栏" @mousedown.stop @click="win.minimize()">
        <template #icon><NIcon :component="Minus" /></template>
      </NButton>
      <NButton quaternary circle size="tiny" aria-label="关闭" @mousedown.stop @click="close">
        <template #icon><NIcon :component="X" /></template>
      </NButton>
    </div>
    <div v-if="text && !isWordResult()" class="source">
      <span class="muted">原文</span>
      <span class="text">{{ text }}</span>
      <NButton quaternary size="tiny" @click="copyText(text)">
        <template #icon><NIcon :component="Copy" /></template>
      </NButton>
    </div>
    <ResultCard
      :response="response"
      :loading="loading"
      :error="error"
      compact
      @collect="collect"
      @open-entry="openEntry"
      @retry="query(text)"
      @requery="query(text, true)"
    />
    <div v-if="response?.in_vocabulary" class="hint muted">点击「已收藏」可在主窗口查看词条</div>
  </div>
</template>

<style scoped>
.popup {
  background: var(--surface);
  border: 1px solid var(--border);
  border-radius: 10px;
  box-shadow: 0 10px 30px rgba(31, 36, 48, 0.18);
  padding: 0 16px 14px;
  display: flex;
  flex-direction: column;
  gap: 8px;
  overflow: hidden;
}
.titlebar {
  display: flex;
  align-items: center;
  min-height: 38px;
  cursor: default;
  user-select: none;
  margin: 0 -16px;
  padding: 0 10px 0 16px;
  border-bottom: 1px solid var(--border);
  background: var(--surface);
  border-radius: 10px 10px 0 0;
}
.title {
  font-size: 13px;
  color: var(--text-2);
}
.pin-toggle {
  margin-right: 4px;
  color: var(--text-2);
}
.pin-toggle.on {
  color: var(--accent);
}
.source {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 8px 10px;
  background: var(--bg);
  border-radius: 6px;
  font-size: 13px;
}
.source .text {
  flex: 1;
  max-height: 72px;
  white-space: pre-wrap;
  overflow-wrap: anywhere;
  min-width: 0;
  overflow: auto;
}
.hint {
  font-size: 12px;
}
</style>
