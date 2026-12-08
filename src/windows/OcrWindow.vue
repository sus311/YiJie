<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { NButton, NIcon, NInput, NSpin } from 'naive-ui'
import { X, Copy, Crop, ChevronDown, ChevronUp, ArrowsMaximize, ArrowsMinimize, Pinned } from '@vicons/tabler'
import TranslateIcon from '../components/TranslateIcon.vue'
import { getCurrentWindow, monitorFromPoint } from '@tauri-apps/api/window'
import { LogicalSize, PhysicalPosition, PhysicalSize } from '@tauri-apps/api/dpi'
import { writeText } from '@tauri-apps/plugin-clipboard-manager'
import { api, errText } from '../lib/api'
import { emit } from '@tauri-apps/api/event'
import type { QueryResponse, ScreenshotInfo } from '../lib/types'
import { message } from '../lib/feedback'
import ResultCard from '../components/ResultCard.vue'
import type { OcrLanguage } from '../lib/screenshot-ocr'
import { planWordList, briefMeaning, type WordListRow } from '../lib/wordlist'

const win = getCurrentWindow()

type Mode = 'overlay' | 'result'
const mode = ref<Mode>('overlay')
const shot = ref<ScreenshotInfo | null>(null)
const dragStart = ref<{ id: number; x: number; y: number } | null>(null)
const rect = ref({ x: 0, y: 0, w: 0, h: 0 })
const ocrLoading = ref(false)
const ocrText = ref('')
const ocrLang = ref<OcrLanguage>('eng')
const recognitionError = ref('')
const languages = { eng: '英语', chi_sim: '简体中文' }
const preview = ref('')
const response = ref<QueryResponse | null>(null)
const loading = ref(false)
const error = ref<string | null>(null)
const captureError = ref<string | null>(null)
const regionError = ref<string | null>(null)
const lastQuery = ref('')
const content = ref<HTMLElement | null>(null)
// 原文在上、译文在下。原文可以收起，识别失败时自动展开，方便手动输入。
const originalOpen = ref(true)
const wide = ref(false)
const ON_TOP_STORAGE_KEY = 'ocr-panel-on-top'
const onTop = ref(localStorage.getItem(ON_TOP_STORAGE_KEY) === '1')
const listRows = ref<WordListRow[]>([])
let request = 0
let selectedText = ''
let closing = false
let contentObserver: ResizeObserver | undefined
let unlistenResize: (() => void) | undefined

const DEFAULT_PANEL_WIDTH = 450
const PANEL_MIN_WIDTH = 360
const PANEL_MIN_HEIGHT = 200
const WIDE_SHARE = 0.6
const RESIZE_SETTLE_MS = 250
const WIDTH_STORAGE_KEY = 'ocr-panel-width'
// 标题栏 36px + 正文上下内边距 20px + 边框 2px
const PANEL_CHROME_HEIGHT = 58

// 宽度由用户决定并记住，文字按宽度换行；高度始终跟随内容，所以文字总是完整可见，不出现滚动条。
let panelWidth = Number(localStorage.getItem(WIDTH_STORAGE_KEY)) || DEFAULT_PANEL_WIDTH
let widthBeforeWide: number | null = null
let settleTimer: ReturnType<typeof setTimeout> | undefined
// 程序自己最近一次设置的窗口尺寸（逻辑像素），用来分辨窗口尺寸变化是不是用户拖出来的。
let appliedSize: { width: number; height: number } | null = null
// 用户正在拖动改变窗口大小。此时不能自动改尺寸，否则会和用户的拖动抢控制权，造成抖动。
let userResizing = false

async function setPanelSize(width: number, height: number) {
  appliedSize = { width: Math.round(width), height: Math.round(height) }
  await win.setSize(new LogicalSize(appliedSize.width, appliedSize.height))
}

function scheduleSettle() {
  clearTimeout(settleTimer)
  settleTimer = setTimeout(() => {
    void settleWidth().catch((problem) => {
      if (!closing) console.warn(problem)
    })
  }, RESIZE_SETTLE_MS)
}

// 窗口尺寸变化时调用。与程序自己设置的尺寸一致就忽略，否则就是用户在拖动。
async function onWindowResized() {
  if (mode.value !== 'result') return
  const size = (await win.innerSize()).toLogical(await win.scaleFactor())
  const isOurOwnChange =
    appliedSize !== null &&
    Math.abs(size.width - appliedSize.width) <= 1 &&
    Math.abs(size.height - appliedSize.height) <= 1
  if (isOurOwnChange) return
  userResizing = true
  scheduleSettle()
}

// 用户停止拖动后，记住宽度，并一次性把高度收回到刚好放下内容。
async function settleWidth() {
  const size = (await win.innerSize()).toLogical(await win.scaleFactor())
  panelWidth = Math.max(PANEL_MIN_WIDTH, Math.round(size.width))
  localStorage.setItem(WIDTH_STORAGE_KEY, String(panelWidth))
  userResizing = false
  await fitPanel()
}

// 加宽到工作区宽度的 60%，再点一次还原。
async function toggleWide() {
  const pos = await win.outerPosition()
  const monitor = await monitorFromPoint(pos.x + 1, pos.y + 1)
  if (!monitor) return
  const scale = monitor.scaleFactor
  const { position, size } = monitor.workArea
  const current = (await win.innerSize()).toLogical(scale)
  let target: number
  if (wide.value && widthBeforeWide !== null) {
    target = widthBeforeWide
    wide.value = false
  } else {
    widthBeforeWide = current.width
    target = (size.width / scale) * WIDE_SHARE
    wide.value = true
  }
  await setPanelSize(target, current.height)
  const rightLimit = position.x + size.width - target * scale
  const x = Math.round(Math.max(position.x, Math.min(pos.x, rightLimit)))
  await win.setPosition(new PhysicalPosition(x, pos.y))
  await fitPanel()
}

function startResize() {
  userResizing = true
  scheduleSettle()
  void win.startResizeDragging('SouthEast')
}

async function toggleOnTop() {
  onTop.value = !onTop.value
  localStorage.setItem(ON_TOP_STORAGE_KEY, onTop.value ? '1' : '0')
  await win.setAlwaysOnTop(onTop.value)
}

const selStyle = computed(() => ({
  left: `${rect.value.x}px`,
  top: `${rect.value.y}px`,
  width: `${rect.value.w}px`,
  height: `${rect.value.h}px`,
}))

function onDown(e: PointerEvent) {
  if (e.button !== 0 || !e.isPrimary || mode.value !== 'overlay' || !shot.value || ocrLoading.value) return
  const surface = e.currentTarget as HTMLDivElement
  surface.setPointerCapture(e.pointerId)
  dragStart.value = { id: e.pointerId, x: e.clientX, y: e.clientY }
  rect.value = { x: e.clientX, y: e.clientY, w: 0, h: 0 }
  regionError.value = null
}

function onMove(e: PointerEvent) {
  const start = dragStart.value
  if (!start || start.id !== e.pointerId) return
  const x = Math.max(0, Math.min(e.clientX, window.innerWidth))
  const y = Math.max(0, Math.min(e.clientY, window.innerHeight))
  rect.value = {
    x: Math.min(start.x, x),
    y: Math.min(start.y, y),
    w: Math.abs(x - start.x),
    h: Math.abs(y - start.y),
  }
}

async function onUp(e: PointerEvent) {
  if (dragStart.value?.id !== e.pointerId) return
  onMove(e)
  dragStart.value = null
  const region = rect.value
  if (region.w >= 4 && region.h >= 4) await runOcr(region)
}

function onCancel(e: PointerEvent) {
  if (dragStart.value?.id !== e.pointerId) return
  dragStart.value = null
  rect.value = { x: 0, y: 0, w: 0, h: 0 }
}

async function runOcr(r: { x: number; y: number; w: number; h: number }) {
  const s = shot.value
  if (!s) return
  ocrLoading.value = true
  try {
    const scaleX = s.width / window.innerWidth
    const scaleY = s.height / window.innerHeight
    preview.value = await api.screenshot.crop(
      Math.round(r.x * scaleX),
      Math.round(r.y * scaleY),
      Math.round(r.w * scaleX),
      Math.round(r.h * scaleY),
    )
    await enterPanel(s.origin_x + (r.x + r.w / 2) * scaleX, s.origin_y + (r.y + r.h / 2) * scaleY)
    mode.value = 'result'
    await recognize()
  } catch (e) {
    regionError.value = errText(e)
  } finally {
    ocrLoading.value = false
  }
}

async function recognize() {
  ocrLoading.value = true
  ocrText.value = ''
  selectedText = ''
  recognitionError.value = ''
  originalOpen.value = true
  request++
  response.value = null
  error.value = null
  loading.value = false
  try {
    const { recognizeScreenshot } = await import('../lib/screenshot-ocr')
    const text = await recognizeScreenshot(`data:image/png;base64,${preview.value}`, ocrLang.value)
    if (closing) return
    // 英文词表在原文框里排成一段自动换行，不让每个词独占一行。
    const isEnglishWordList = /[A-Za-z]/.test(text) && planWordList(text) !== null
    ocrText.value = isEnglishWordList ? text.replace(/\s+/g, '  ') : text
    if (text) void doQuery(text)
    else {
      recognitionError.value = '未识别到文字，可以切换语言、手动修改或重新框选。'
      originalOpen.value = true
    }
  } catch (e) {
    recognitionError.value = `截图识别失败：${errText(e)}`
    originalOpen.value = true
  } finally {
    ocrLoading.value = false
  }
}

async function enterPanel(cx: number, cy: number) {
  const width = panelWidth
  const height = 365
  const monitor = await monitorFromPoint(cx, cy)
  if (monitor) {
    const { position, size } = monitor.workArea
    const w = Math.min(Math.round(width * monitor.scaleFactor), size.width)
    const h = Math.min(Math.round(height * monitor.scaleFactor), size.height)
    const x = Math.max(position.x, Math.min(cx - w / 2, position.x + size.width - w))
    const y = Math.max(position.y, Math.min(cy - h / 2, position.y + size.height - h))
    await win.setSize(new PhysicalSize(w, h))
    appliedSize = { width: Math.round(w / monitor.scaleFactor), height: Math.round(h / monitor.scaleFactor) }
    await win.setPosition(new PhysicalPosition(Math.round(x), Math.round(y)))
  } else {
    await setPanelSize(width, height)
  }
  await win.setAlwaysOnTop(onTop.value)
  await win.setResizable(true)
  await win.setMinSize(new LogicalSize(PANEL_MIN_WIDTH, PANEL_MIN_HEIGHT))
  wide.value = false
}

function changeLanguage(event: Event) {
  ocrLang.value = (event.target as HTMLSelectElement).value as OcrLanguage
  void recognize()
}

// 面板高度跟随内容：整段译文都能直接看到，不用滚动。内容超过屏幕时才出现滚动条。
async function fitPanel() {
  const el = content.value
  if (!el || closing || mode.value !== 'result' || userResizing) return
  const pos = await win.outerPosition()
  const monitor = await monitorFromPoint(pos.x + 1, pos.y + 1)
  const scale = monitor?.scaleFactor ?? 1
  const maxHeight = monitor ? Math.floor(monitor.workArea.size.height / scale) : 800
  const height = Math.max(PANEL_MIN_HEIGHT, Math.min(el.offsetHeight + PANEL_CHROME_HEIGHT, maxHeight))
  const width = (await win.innerSize()).toLogical(scale).width
  await setPanelSize(width, height)
  if (monitor) {
    const { position, size } = monitor.workArea
    const bottomLimit = position.y + size.height - height * scale
    const y = Math.round(Math.max(position.y, Math.min(pos.y, bottomLimit)))
    if (y !== pos.y) await win.setPosition(new PhysicalPosition(pos.x, y))
  }
}

watch(content, (element) => {
  contentObserver?.disconnect()
  if (!element) return
  contentObserver = new ResizeObserver(() => {
    void fitPanel().catch((problem) => {
      if (!closing) console.warn(problem)
    })
  })
  contentObserver.observe(element)
})

function translateText() {
  void doQuery((selectedText || ocrText.value).trim())
}

function rememberSelection(event: Event) {
  const input = event.target
  if (input instanceof HTMLTextAreaElement) {
    selectedText = input.value.slice(input.selectionStart, input.selectionEnd)
  }
}

async function doQuery(t: string, force = false) {
  if (!t) {
    message.warning('没有可查询的文本')
    return
  }
  const current = ++request
  lastQuery.value = t
  response.value = null
  error.value = null
  listRows.value = []
  loading.value = true
  try {
    const plan = planWordList(t)
    if (plan?.mayBePhrase) {
      // 一行几个词可能是短语（machine learning），词典里有就按短语显示
      const whole = await api.query(t, force)
      if (current !== request) return
      if (whole.lookup.kind === 'phrase') {
        response.value = whole
        return
      }
    }
    if (plan) {
      await translateItems(plan.items, current, force)
      return
    }
    const result = await api.query(t, force)
    if (current === request) response.value = result
  } catch (e) {
    if (current === request) error.value = errText(e)
  } finally {
    if (current === request) loading.value = false
  }
}

// 词表：逐个查询，查到一个显示一个。
async function translateItems(items: string[], current: number, force: boolean) {
  for (const item of items) {
    if (current !== request) return
    let row: WordListRow
    try {
      const result = await api.query(item, force)
      const phonetic = result.lookup.kind === 'word' ? result.lookup.phonetic : ''
      row = { word: item, phonetic, meaning: briefMeaning(result.lookup) }
    } catch {
      row = { word: item, phonetic: '', meaning: '—' }
    }
    if (current === request) listRows.value.push(row)
  }
}

async function collect() {
  if (!response.value) return
  try {
    const r = await api.vocabulary.addFromLookup(response.value.lookup)
    if (r.status === 'added') await emit('vocabulary-changed')
    if (r.status === 'exists') message.info('该单词已在词库中')
    else message.success('已收藏到词库')
    response.value.in_vocabulary = true
    response.value.vocabulary = r.entry
  } catch (e) {
    message.error(errText(e))
  }
}

async function retranslate(id: string, confirmed: boolean) {
  try {
    const entry = await api.vocabulary.retranslate(id, confirmed)
    await emit('vocabulary-changed')
    if (response.value) {
      response.value.vocabulary = entry
      response.value.vocab_differs = false
      response.value.lookup = { kind: 'word', ...entry }
    }
    message.success('已更新词条')
  } catch (e) {
    message.error(errText(e))
  }
}

async function copyText() {
  await writeText(ocrText.value)
  message.success('已复制')
}

async function openEntry(id: string) {
  await emit('open-entry', id)
  await api.showMain()
}

async function reselect() {
  request++
  loading.value = false
  mode.value = 'overlay'
  response.value = null
  listRows.value = []
  error.value = null
  regionError.value = null
  recognitionError.value = ''
  selectedText = ''
  ocrText.value = ''
  preview.value = ''
  rect.value = { x: 0, y: 0, w: 0, h: 0 }
  // 恢复全屏遮罩（物理尺寸）
  const s = shot.value
  if (!s) return
  await win.setAlwaysOnTop(true)
  await win.setMinSize(null)
  await win.setResizable(false)
  await win.setPosition(new PhysicalPosition(s.origin_x, s.origin_y))
  await win.setSize(new PhysicalSize(s.width, s.height))
  await win.setFocus()
}

async function close() {
  closing = true
  await win.close()
}

function onKey(e: KeyboardEvent) {
  if (e.key === 'Escape') close()
}

onMounted(async () => {
  window.addEventListener('keydown', onKey)
  unlistenResize = await win.onResized(() => void onWindowResized())
  try {
    const [screen, config] = await Promise.all([api.screenshot.take(), api.getConfig()])
    ocrLang.value = config.source_language === 'zh' ? 'chi_sim' : 'eng'
    shot.value = screen
  } catch (e) {
    captureError.value = errText(e)
  }
})

onBeforeUnmount(() => {
  window.removeEventListener('keydown', onKey)
  contentObserver?.disconnect()
  unlistenResize?.()
  clearTimeout(settleTimer)
})
</script>

<template>
  <div
    class="ocr"
    :class="mode"
    @pointerdown="onDown"
    @pointermove="onMove"
    @pointerup="onUp"
    @lostpointercapture="onCancel"
  >
    <template v-if="mode === 'overlay'">
      <img v-if="shot" class="bg" :src="`data:image/png;base64,${shot.png_base64}`" draggable="false" />
      <div class="dim"></div>
      <div class="tip">
        <NIcon :component="Crop" />
        {{ captureError ?? regionError ?? (shot ? '拖动框选要识别的区域，按 Esc 取消' : '正在读取截图，按 Esc 取消') }}
      </div>
      <div v-if="rect.w > 0" class="sel" :style="selStyle"></div>
      <div v-if="ocrLoading" class="loading"><NSpin size="small" /> 正在读取选区…</div>
    </template>

    <template v-else>
      <div class="panel">
        <header class="titlebar" title="拖动标题栏移动窗口" data-tauri-drag-region>
          <span class="title" data-tauri-drag-region>截图翻译</span>
          <div class="spacer" data-tauri-drag-region />
          <NButton
            quaternary
            circle
            size="tiny"
            class="pin-toggle"
            :class="{ on: onTop }"
            :aria-label="onTop ? '取消置顶' : '置顶'"
            :aria-pressed="onTop"
            :title="onTop ? '已置顶，点击取消置顶' : '置顶窗口'"
            @click="toggleOnTop"
          >
            <template #icon><NIcon :component="Pinned" /></template>
          </NButton>
          <NButton
            quaternary
            circle
            size="tiny"
            :aria-label="wide ? '还原' : '加宽'"
            :title="wide ? '还原窗口宽度' : '加宽窗口'"
            @click="toggleWide"
          >
            <template #icon><NIcon :component="wide ? ArrowsMinimize : ArrowsMaximize" /></template>
          </NButton>
          <NButton quaternary circle size="tiny" aria-label="关闭" @click="close">
            <template #icon><NIcon :component="X" /></template>
          </NButton>
        </header>
        <div class="body">
          <div ref="content" class="content">
            <div class="tools">
              <img v-if="preview" class="preview" :src="`data:image/png;base64,${preview}`" alt="框选截图" />
              <label>
                识别语言
                <select :value="ocrLang" :disabled="ocrLoading" @change="changeLanguage">
                  <option v-for="(name, code) in languages" :key="code" :value="code">{{ name }}</option>
                </select>
              </label>
            </div>
            <p v-if="ocrLoading" class="status" role="status"><NSpin size="small" /> 正在离线识别</p>
            <p v-else-if="recognitionError" class="status" role="status">{{ recognitionError }}</p>
            <div class="actions">
              <NButton
                size="small"
                quaternary
                :aria-expanded="originalOpen"
                @click="originalOpen = !originalOpen"
              >
                <template #icon><NIcon :component="originalOpen ? ChevronUp : ChevronDown" /></template>
                原文
              </NButton>
              <div class="spacer" />
              <NButton size="small" tertiary :disabled="!ocrText.trim()" @click="copyText">
                <template #icon><NIcon :component="Copy" /></template>
                复制原文
              </NButton>
              <NButton size="small" tertiary :disabled="ocrLoading" @click="reselect">重新框选</NButton>
              <NButton size="small" type="primary" :disabled="!ocrText.trim()" @click="translateText">
                <template #icon><NIcon :component="TranslateIcon" /></template>
                翻译
              </NButton>
            </div>
            <div v-if="originalOpen" @select="rememberSelection">
              <NInput
                v-model:value="ocrText"
                type="textarea"
                aria-label="识别文字"
                placeholder="识别文字"
                :disabled="ocrLoading"
                :autosize="{ minRows: 2 }"
                @update:value="selectedText = ''"
              />
            </div>
            <template v-if="listRows.length || response || loading || error">
              <div class="section-label">译文</div>
              <div v-if="listRows.length" class="wordlist" aria-label="逐词翻译">
                <div v-for="row in listRows" :key="row.word" class="row">
                  <span class="w">{{ row.word }}</span>
                  <span class="p">{{ row.phonetic }}</span>
                  <span class="m">{{ row.meaning }}</span>
                </div>
              </div>
              <ResultCard
                v-else
                :response="response"
                :loading="loading"
                :error="error"
                @collect="collect"
                @retranslate="retranslate"
                @open-entry="openEntry"
                @retry="doQuery(lastQuery)"
                @requery="doQuery(lastQuery, true)"
              />
            </template>
          </div>
        </div>
        <div class="grip" title="拖动调整窗口大小" aria-hidden="true" @pointerdown.prevent="startResize"></div>
      </div>
    </template>
  </div>
</template>

<style scoped>
.ocr.overlay {
  position: fixed;
  inset: 0;
  cursor: crosshair;
  touch-action: none;
  user-select: none;
  overflow: hidden;
}
.bg {
  position: absolute;
  left: 0;
  top: 0;
  width: 100%;
  height: 100%;
  pointer-events: none;
}
.dim {
  position: absolute;
  inset: 0;
  background: rgba(0, 0, 0, 0.25);
  pointer-events: none;
}
.sel {
  position: absolute;
  border: 2px solid var(--accent);
  background: rgba(37, 99, 235, 0.08);
  pointer-events: none;
}
.tip {
  position: absolute;
  top: 24px;
  left: 50%;
  transform: translateX(-50%);
  display: flex;
  align-items: center;
  gap: 8px;
  max-width: 90%;
  padding: 6px 14px;
  background: rgba(31, 36, 48, 0.85);
  color: #fff;
  border-radius: 6px;
  font-size: 13px;
  pointer-events: none;
}
.loading {
  position: absolute;
  left: 50%;
  top: 50%;
  transform: translate(-50%, -50%);
  background: var(--surface);
  padding: 10px 16px;
  border-radius: 8px;
  display: flex;
  gap: 8px;
  align-items: center;
  box-shadow: var(--shadow);
}
.panel {
  position: fixed;
  inset: 0;
  background: var(--surface);
  border: 1px solid var(--border);
  border-radius: 10px;
  box-shadow: 0 10px 30px rgba(31, 36, 48, 0.18);
  display: flex;
  flex-direction: column;
  overflow: hidden;
}
.titlebar {
  display: flex;
  align-items: center;
  gap: 10px;
  flex: 0 0 36px;
  padding: 0 9px 0 12px;
  border-bottom: 1px solid var(--border);
  background: var(--surface);
  user-select: none;
  cursor: move;
}
.title {
  font-size: 13px;
  color: var(--text-2);
}
.body {
  flex: 1;
  display: flex;
  flex-direction: column;
  gap: 8px;
  padding: 10px 12px;
  min-height: 0;
  overflow: auto;
}
.content {
  flex: 0 0 auto;
  display: flex;
  flex-direction: column;
  gap: 8px;
}
.tools,
.actions {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
  align-items: center;
}
.tools {
  justify-content: space-between;
}
.tools label {
  white-space: nowrap;
  font-size: 12px;
  color: var(--text-2);
}
select {
  padding: 3px 5px;
  border: 1px solid var(--border);
  background: var(--surface);
  color: inherit;
  border-radius: 5px;
}
.status {
  display: flex;
  align-items: center;
  gap: 7px;
  margin: 0;
  font-size: 12px;
  color: var(--text-2);
}
.preview {
  max-width: 55%;
  max-height: 46px;
  object-fit: contain;
  border: 1px solid var(--border);
  border-radius: 5px;
}
.grip {
  position: absolute;
  right: 2px;
  bottom: 2px;
  width: 16px;
  height: 16px;
  cursor: nwse-resize;
  background: linear-gradient(135deg, transparent 50%, var(--text-2) 50%, var(--text-2) 56%, transparent 56%,
    transparent 68%, var(--text-2) 68%, var(--text-2) 74%, transparent 74%);
  opacity: 0.55;
}
.grip:hover {
  opacity: 1;
}
.pin-toggle {
  color: var(--text-2);
}
.pin-toggle.on {
  color: var(--accent);
}
.section-label {
  font-size: 12px;
  color: var(--text-2);
  margin-top: 2px;
}
.wordlist {
  display: grid;
  grid-template-columns: max-content max-content 1fr;
  column-gap: 12px;
  row-gap: 6px;
  font-size: 14px;
}
.wordlist .row {
  display: contents;
}
.wordlist .w {
  font-weight: 600;
}
.wordlist .p {
  color: var(--text-2);
  font-size: 13px;
}
.wordlist .m {
  min-width: 0;
  overflow-wrap: anywhere;
}
</style>
