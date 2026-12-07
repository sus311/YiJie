<script setup lang="ts">
import { defineAsyncComponent, onBeforeUnmount, onMounted, ref } from 'vue'
import { NIcon } from 'naive-ui'
import { Book, Copy, Minus, School, Settings, Square, X } from '@vicons/tabler'
import TranslateIcon from '../components/TranslateIcon.vue'
import { listen } from '@tauri-apps/api/event'
import { getCurrentWindow } from '@tauri-apps/api/window'
import logoUrl from '../assets/logo.png'
import VocabularyPage from '../pages/VocabularyPage.vue'
import TranslatePage from '../pages/TranslatePage.vue'
import LearnPage from '../pages/LearnPage.vue'
const SettingsPage = defineAsyncComponent(() => import('../pages/SettingsPage.vue'))
import { loadInit, store, loadWords } from '../lib/store'
import { message } from '../lib/feedback'
import { errText } from '../lib/api'

type Page = 'vocab' | 'translate' | 'learn' | 'settings'
const page = ref<Page>('vocab')
const navs: { key: Page; label: string; icon: typeof Book; bottom?: boolean }[] = [
  { key: 'vocab', label: '词库', icon: Book },
  { key: 'translate', label: '翻译', icon: TranslateIcon },
  { key: 'learn', label: '学习', icon: School },
  { key: 'settings', label: '设置', icon: Settings, bottom: true },
]

const appWindow = getCurrentWindow()
const maximized = ref(false)
let stopResizeListener: (() => void) | undefined

async function syncMaximized() {
  maximized.value = await appWindow.isMaximized()
}

onMounted(async () => {
  syncMaximized()
  stopResizeListener = await appWindow.onResized(syncMaximized)
  try {
    await loadInit()
    if (store.init?.notice) message.warning(store.init.notice)
    if (store.init?.pending_page === 'settings') page.value = 'settings'
  } catch (e) {
    message.error(errText(e))
  }
  await listen<string>('open-entry', async ({ payload }) => {
    try {
      await loadWords()
      store.selectedId = payload
      page.value = 'vocab'
    } catch (e) {
      message.error(errText(e))
    }
  })
  await listen('open-settings', () => {
    page.value = 'settings'
  })
  await listen('vocabulary-changed', () => loadWords().catch((e) => message.error(errText(e))))
})

onBeforeUnmount(() => stopResizeListener?.())
</script>

<template>
  <div class="main">
    <header class="titlebar" data-tauri-drag-region>
      <img class="logo" :src="logoUrl" alt="" width="30" height="30" />
      <span class="app-name">译界</span>
      <div class="window-controls">
        <button type="button" aria-label="最小化" @click="appWindow.minimize()">
          <NIcon :component="Minus" :size="16" />
        </button>
        <button type="button" :aria-label="maximized ? '还原' : '最大化'" @click="appWindow.toggleMaximize()">
          <NIcon :component="maximized ? Copy : Square" :size="14" />
        </button>
        <button type="button" class="close" aria-label="关闭" @click="appWindow.close()">
          <NIcon :component="X" :size="16" />
        </button>
      </div>
    </header>
    <div class="body">
      <aside class="rail">
        <button
          v-for="n in navs"
          :key="n.key"
          class="rail-item"
          :class="{ active: page === n.key, bottom: n.bottom }"
          @click="page = n.key"
        >
          <span class="icon-box">
            <NIcon :component="n.icon" :size="24" />
            <span v-if="n.key === 'vocab' && store.words.length" class="badge">{{ store.words.length }}</span>
          </span>
          <span class="rail-label">{{ n.label }}</span>
        </button>
      </aside>
      <main class="content">
        <section class="page">
          <VocabularyPage v-if="page === 'vocab'" />
          <TranslatePage v-else-if="page === 'translate'" />
          <LearnPage v-else-if="page === 'learn'" />
          <SettingsPage v-else />
        </section>
        <button
          v-if="store.init"
          class="shortcuts"
          type="button"
          title="先在任意应用选中文字，再按划词快捷键。点击此处修改快捷键。"
          aria-label="修改全局快捷键"
          @click="page = 'settings'"
        >
          <span>划词翻译 <kbd>{{ store.init.config.shortcuts.translate }}</kbd></span>
          <span>截图翻译 <kbd>{{ store.init.config.shortcuts.screenshot }}</kbd></span>
          <span>打开主窗口 <kbd>{{ store.init.config.shortcuts.main_window }}</kbd></span>
        </button>
      </main>
    </div>
  </div>
</template>

<style scoped>
.main {
  display: flex;
  flex-direction: column;
  height: 100%;
  background: var(--bg);
}
.titlebar {
  display: flex;
  align-items: center;
  gap: 10px;
  height: 46px;
  flex-shrink: 0;
  padding-left: 14px;
  background: var(--rail);
  border-bottom: 1px solid var(--border);
  user-select: none;
}
.logo,
.app-name {
  pointer-events: none;
}
.logo {
  border-radius: 8px;
}
.app-name {
  color: #fff;
  font-size: 15px;
  font-weight: 600;
  letter-spacing: 2px;
}
.window-controls {
  display: flex;
  align-self: stretch;
  margin-left: auto;
}
.window-controls button {
  width: 46px;
  display: flex;
  align-items: center;
  justify-content: center;
  border: 0;
  background: transparent;
  color: var(--nav-text);
  cursor: pointer;
}
.window-controls button:hover {
  background: rgba(255, 255, 255, 0.1);
  color: #fff;
}
.window-controls button.close:hover {
  background: #e5484d;
}
.body {
  flex: 1;
  display: flex;
  min-height: 0;
}
.rail {
  width: 84px;
  flex-shrink: 0;
  background: var(--rail);
  border-right: 1px solid var(--border);
  display: flex;
  flex-direction: column;
  padding: 14px 8px;
  gap: 10px;
}
.rail-item {
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 5px;
  padding: 11px 0 9px;
  border: 0;
  border-radius: 12px;
  background: transparent;
  color: var(--nav-text);
  cursor: pointer;
  font: inherit;
  font-size: 13px;
}
.rail-item.bottom {
  margin-top: auto;
}
.rail-item:hover {
  background: rgba(255, 255, 255, 0.07);
  color: #fff;
}
.rail-item.active {
  background: var(--nav-active);
  color: #fff;
}
.icon-box {
  position: relative;
  display: flex;
}
.badge {
  position: absolute;
  top: -8px;
  left: 16px;
  min-width: 17px;
  height: 17px;
  padding: 0 5px;
  border-radius: 9px;
  background: #ffb347;
  color: #1a1e42;
  font-size: 10px;
  font-weight: 700;
  line-height: 17px;
  text-align: center;
}
.content {
  flex: 1;
  display: flex;
  flex-direction: column;
  min-width: 0;
  min-height: 0;
}
.shortcuts {
  display: flex;
  flex-wrap: wrap;
  gap: 4px 18px;
  align-items: center;
  padding: 6px 14px;
  border: 0;
  border-top: 1px solid var(--border);
  background: var(--rail);
  color: var(--text-2);
  font-size: 11px;
  cursor: pointer;
  text-align: left;
}
.shortcuts kbd {
  margin-left: 4px;
  padding: 1px 5px;
  border: 1px solid var(--border);
  border-radius: 4px;
  color: var(--accent);
  font: inherit;
}
.page {
  flex: 1;
  min-height: 0;
  min-width: 0;
}
</style>
