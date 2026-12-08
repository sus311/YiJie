<script setup lang="ts">
import { onMounted, ref } from 'vue'
import {
  NButton,
  NForm,
  NFormItem,
  NIcon,
  NInputNumber,
  NRadioButton,
  NRadioGroup,
  NSwitch,
  NDivider,
} from 'naive-ui'
import {
  ArrowBackUp,
  DeviceFloppy,
  Folder,
  Download,
  Upload,
  Eraser,
} from '@vicons/tabler'
import { open, save } from '@tauri-apps/plugin-dialog'
import { api, errText } from '../lib/api'
import { message, dialog } from '../lib/feedback'
import { loadInit, loadWords, store } from '../lib/store'
import type { Config } from '../lib/types'
import ShortcutRecorder from '../components/ShortcutRecorder.vue'

const DEFAULT_WINDOW = { width: 860, height: 470 }
const MIN_SCALE_PCT = 85
// 放大上限：窗口刚好铺满屏幕可用区域（相当于最大化）
const maxScalePct = Math.max(
  100,
  Math.floor(Math.max(screen.availWidth / DEFAULT_WINDOW.width, screen.availHeight / DEFAULT_WINDOW.height) * 100),
)

const cfg = ref<Config>(JSON.parse(JSON.stringify(store.init?.config ?? defaultConfig())))
const saving = ref(false)
const vocabPath = ref('')
const cacheCount = ref(0)

function defaultConfig(): Config {
  return {
    source_language: 'auto',
    shortcuts: { translate: 'Ctrl+Alt+D', screenshot: 'Ctrl+Alt+E', main_window: 'Ctrl+Alt+F' },
    behavior: { autostart: false, close_to_tray: true, start_minimized: false, minimize_to_tray: true },
    cache: { enabled: true, max_entries: 500 },
    vocabulary_path: null,
    window_scale_pct: 100,
    pin_limit: 5,
  }
}

onMounted(async () => {
  await loadInit()
  cfg.value = JSON.parse(JSON.stringify(store.init!.config))
  vocabPath.value = store.init!.vocab_path
  cacheCount.value = store.init!.cache_count
})

async function saveAll() {
  cfg.value.window_scale_pct = cfg.value.window_scale_pct ?? 100
  for (const f of ['translate', 'screenshot', 'main_window'] as const) {
    const c = await api.validateShortcut(cfg.value.shortcuts[f])
    if (!c.ok) {
      message.error(`快捷键无效：${c.message}`)
      return
    }
  }
  saving.value = true
  try {
    cfg.value = await api.saveConfig(JSON.parse(JSON.stringify(cfg.value)))
    // 主窗口底部的快捷键提示读取 store.init.config。存一份副本，没保存的改动不会提前显示在提示里。
    if (store.init) store.init.config = JSON.parse(JSON.stringify(cfg.value))
    message.success('设置已保存')
  } catch (e) {
    message.warning(errText(e))
  } finally {
    saving.value = false
  }
}

function resetToDefaults() {
  dialog.warning({
    title: '恢复默认设置？',
    content: '快捷键、窗口大小和程序行为都会恢复默认值。词库和已收藏的单词不受影响。',
    positiveText: '恢复默认',
    negativeText: '取消',
    onPositiveClick: async () => {
      cfg.value = { ...defaultConfig(), vocabulary_path: cfg.value.vocabulary_path }
      await saveAll()
    },
  })
}

async function changeVocabLocation() {
  const file = await save({ defaultPath: 'vocabulary.json', filters: [{ name: 'JSON', extensions: ['json'] }] })
  if (!file) return
  try {
    vocabPath.value = await api.vocabulary.setLocation(file)
    cfg.value.vocabulary_path = vocabPath.value
    if (store.init) store.init.vocab_path = vocabPath.value
    await loadWords()
    message.success('词库位置已更新')
  } catch (e) {
    message.error(errText(e))
  }
}

async function importJson() {
  const file = await open({ multiple: false, filters: [{ name: 'JSON', extensions: ['json'] }] })
  if (!file) return
  try {
    const r = await api.vocabulary.import(file as string)
    await loadWords()
    message.success(`导入完成：新增 ${r.imported} 个，跳过 ${r.skipped} 个重复单词`)
  } catch (e) {
    message.error(errText(e))
  }
}

async function exportJson() {
  const file = await save({ defaultPath: `vocabulary-${today()}.json`, filters: [{ name: 'JSON', extensions: ['json'] }] })
  if (!file) return
  try {
    await api.vocabulary.export(file as string)
    message.success(`已导出到 ${file}`)
  } catch (e) {
    message.error(errText(e))
  }
}

function today() {
  const d = new Date()
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`
}

async function openFolder() {
  await api.vocabulary.openPath(vocabPath.value)
}

async function openLogDir() {
  if (store.init?.log_path) await api.vocabulary.openPath(store.init.log_path)
}

async function clearCache() {
  dialog.warning({
    title: '清空查询缓存？',
    content: '缓存只是 离线翻译结果的副本，清空后不影响词库。',
    positiveText: '清空',
    negativeText: '取消',
    onPositiveClick: async () => {
      const n = await api.vocabulary.clearCache()
      cacheCount.value = 0
      message.success(`已清空 ${n} 条缓存`)
    },
  })
}

</script>

<template>
  <div class="settings">
    <div class="head">
      <h2>设置</h2>
      <div class="spacer" />
      <NButton size="small" quaternary style="margin-right: 8px" @click="resetToDefaults">
        <template #icon><NIcon :component="ArrowBackUp" /></template>
        恢复默认设置
      </NButton>
      <NButton type="primary" size="small" :loading="saving" @click="saveAll">
        <template #icon><NIcon :component="DeviceFloppy" /></template>
        保存设置
      </NButton>
    </div>

    <div class="card section">
      <h3>快捷键</h3>
      <NForm label-placement="left" :label-width="120" size="small">
        <NFormItem label="划词翻译">
          <ShortcutRecorder v-model="cfg.shortcuts.translate" :others="[cfg.shortcuts.screenshot, cfg.shortcuts.main_window]" />
        </NFormItem>
        <NFormItem label="截图翻译">
          <ShortcutRecorder v-model="cfg.shortcuts.screenshot" :others="[cfg.shortcuts.translate, cfg.shortcuts.main_window]" />
        </NFormItem>
        <NFormItem label="打开主窗口">
          <ShortcutRecorder v-model="cfg.shortcuts.main_window" :others="[cfg.shortcuts.translate, cfg.shortcuts.screenshot]" />
        </NFormItem>
        <div class="muted small">点击框后直接按下组合键。可以同时按多个修饰键（如 Ctrl+Alt+Shift+X）减少和其他软件冲突，被占用的组合会提示换一个。保存后生效。</div>
      </NForm>
    </div>

    <div class="card section">
      <h3>程序行为</h3>
      <NForm label-placement="left" :label-width="120" size="small">
        <NFormItem label="钉住浮窗上限">
          <NInputNumber v-model:value="cfg.pin_limit" :min="1" :max="10" size="small" style="width: 90px" />
          <span class="muted small" style="margin-left: 10px">最多同时钉住几个翻译浮窗（1-10），超出后最早的自动关闭</span>
        </NFormItem>
        <NFormItem label="窗口大小">
          <NInputNumber
            v-model:value="cfg.window_scale_pct"
            :min="MIN_SCALE_PCT"
            :max="maxScalePct"
            size="small"
            style="width: 100px"
          />
          <span class="muted small" style="margin-left: 10px">
            %（100% 为 860×470，最小 {{ MIN_SCALE_PCT }}%，最大 {{ maxScalePct }}% 即铺满屏幕）
          </span>
        </NFormItem>
        <NFormItem label="开机自动启动">
          <NSwitch v-model:value="cfg.behavior.autostart" />
        </NFormItem>
        <NFormItem label="关闭到托盘">
          <NSwitch v-model:value="cfg.behavior.close_to_tray" />
          <span class="muted small" style="margin-left: 10px">关闭主窗口时程序继续在托盘运行，快捷键仍然可用</span>
        </NFormItem>
        <NFormItem label="最小化到托盘">
          <NSwitch v-model:value="cfg.behavior.minimize_to_tray" />
        </NFormItem>
        <NFormItem label="启动时最小化">
          <NSwitch v-model:value="cfg.behavior.start_minimized" />
          <span class="muted small" style="margin-left: 10px">开机自启时始终不弹出主窗口</span>
        </NFormItem>
      </NForm>
    </div>

    <div class="card section">
      <h3>离线翻译</h3>
      <NForm label-placement="left" :label-width="120" size="small">
        <NFormItem label="原文语言">
          <NRadioGroup v-model:value="cfg.source_language" size="small">
            <NRadioButton value="auto">自动</NRadioButton>
            <NRadioButton value="en">英语</NRadioButton>
            <NRadioButton value="zh">中文</NRadioButton>
          </NRadioGroup>
        </NFormItem>
        <div class="muted small" style="margin-bottom: 10px">
          支持英语和中文互译。此设置也用于划词和截图翻译。
        </div>
        <NFormItem label="查询缓存">
          <NSwitch v-model:value="cfg.cache.enabled" />
          <span class="muted small" style="margin-left: 10px">相同内容直接使用缓存，不重复查询（当前 {{ cacheCount }} 条）</span>
          <NButton size="tiny" quaternary style="margin-left: 8px" @click="clearCache">
            <template #icon><NIcon :component="Eraser" /></template>
            清空
          </NButton>
        </NFormItem>
      </NForm>
    </div>

    <div class="card section">
      <h3>词库与数据</h3>
      <NForm label-placement="left" :label-width="120" size="small">
        <NFormItem label="词库文件">
          <span class="path mono">{{ vocabPath }}</span>
          <NButton size="small" tertiary style="margin-left: 8px" @click="openFolder">
            <template #icon><NIcon :component="Folder" /></template>
            打开目录
          </NButton>
          <NButton size="small" tertiary @click="changeVocabLocation">更改位置</NButton>
        </NFormItem>
        <NFormItem label="导入 / 导出">
          <NButton size="small" tertiary @click="importJson">
            <template #icon><NIcon :component="Upload" /></template>
            导入 JSON
          </NButton>
          <NButton size="small" tertiary @click="exportJson">
            <template #icon><NIcon :component="Download" /></template>
            导出 JSON
          </NButton>
        </NFormItem>
        <NFormItem label="日志">
          <NButton size="small" quaternary @click="openLogDir">打开日志目录</NButton>
        </NFormItem>
      </NForm>
      <NDivider style="margin: 8px 0" />
      <div class="muted small">
        词库是标准 JSON 文件，可以直接复制到另一台电脑后通过「更改位置」或「导入」使用。应用会定期在 backups 目录保存备份。
      </div>
    </div>
  </div>
</template>

<style scoped>
.settings {
  padding: 20px 24px 40px;
  overflow: auto;
  height: 100%;
  display: flex;
  flex-direction: column;
  gap: 14px;
}
.head {
  display: flex;
  align-items: center;
}
h2 {
  margin: 0;
  font-size: 20px;
}
.section {
  padding: 16px 20px 12px;
}
h3 {
  margin: 0 0 12px;
  font-size: 15px;
}
.small {
  font-size: 12px;
}
.path {
  font-size: 12px;
  color: var(--text-2);
  word-break: break-all;
}
</style>
