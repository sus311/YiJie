<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from 'vue'
import { NIcon } from 'naive-ui'
import { ArrowsRight, ArrowsShuffle, ChevronLeft, ChevronRight, Minus, X } from '@vicons/tabler'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { loadWords } from '../lib/store'
import { useLearnDeck } from '../lib/learnDeck'
import { formatMeaning } from '../lib/meaning'

const win = getCurrentWindow()
const revealed = ref(false)
const { mode, setMode, position, total, current, canPrev, canNext, next, prev } = useLearnDeck()

function go(step: number) {
  if (step > 0) next()
  else prev()
  revealed.value = false
}

function toggleMode() {
  setMode(mode.value === 'order' ? 'random' : 'order')
  revealed.value = false
}

function onKey(event: KeyboardEvent) {
  if (event.key === 'ArrowRight') go(1)
  else if (event.key === 'ArrowLeft') go(-1)
  else if (event.key === ' ') {
    event.preventDefault()
    revealed.value = !revealed.value
  }
}

onMounted(async () => {
  await loadWords()
  window.addEventListener('keydown', onKey)
})
onBeforeUnmount(() => window.removeEventListener('keydown', onKey))
</script>

<template>
  <div class="mini">
    <div class="bar" data-tauri-drag-region>
      <span class="count muted" data-tauri-drag-region>{{ total ? position + 1 : 0 }} / {{ total }}</span>
      <button class="icon" :title="mode === 'order' ? '当前：按顺序，点击切换为随机' : '当前：随机，点击切换为按顺序'" @click="toggleMode">
        <NIcon :component="mode === 'order' ? ArrowsRight : ArrowsShuffle" />
      </button>
      <button class="icon" title="最小化" @click="win.minimize()"><NIcon :component="Minus" /></button>
      <button class="icon" title="关闭" @click="win.close()"><NIcon :component="X" /></button>
    </div>
    <div v-if="!current" class="empty muted">词库为空</div>
    <div v-else class="body" @click="revealed = !revealed">
      <div class="word">{{ current.word }}</div>
      <div class="phonetic">{{ current.phonetic }}</div>
      <div class="meaning" :class="{ hidden: !revealed }">
        {{ revealed ? formatMeaning(current.meaning) : '点击显示释义' }}
      </div>
    </div>
    <div class="nav">
      <button class="step" :disabled="!canPrev" @click="go(-1)"><NIcon :component="ChevronLeft" /></button>
      <button class="step" :disabled="!canNext" @click="go(1)"><NIcon :component="ChevronRight" /></button>
    </div>
  </div>
</template>

<style scoped>
.mini {
  height: 100vh;
  display: flex;
  flex-direction: column;
  background: var(--bg);
  border: 1px solid var(--border);
  overflow: hidden;
}
.bar {
  height: 26px;
  flex: none;
  display: flex;
  align-items: center;
  gap: 2px;
  padding: 0 4px 0 10px;
  background: var(--rail);
}
.count {
  flex: 1;
  font-size: 12px;
}
.icon {
  width: 24px;
  height: 22px;
  display: grid;
  place-items: center;
  border: 0;
  border-radius: 4px;
  background: transparent;
  color: var(--nav-text);
  cursor: pointer;
}
.icon:hover {
  background: var(--accent-soft);
}
.body {
  flex: 1;
  min-height: 0;
  padding: 8px 14px 0;
  overflow: hidden;
  cursor: pointer;
}
.word {
  font-size: 26px;
  font-weight: 600;
  line-height: 1.2;
}
.phonetic {
  font-size: 14px;
  color: var(--text-2);
}
.meaning {
  margin-top: 4px;
  font-size: 14px;
  display: -webkit-box;
  -webkit-line-clamp: 3;
  -webkit-box-orient: vertical;
  overflow: hidden;
}
.meaning.hidden {
  color: var(--text-3);
  font-size: 12px;
}
.empty {
  flex: 1;
  display: grid;
  place-items: center;
}
.nav {
  flex: none;
  display: flex;
  gap: 8px;
  padding: 6px 10px 8px;
}
.step {
  flex: 1;
  height: 26px;
  display: grid;
  place-items: center;
  border: 1px solid var(--border);
  border-radius: 6px;
  background: var(--surface);
  color: var(--text);
  cursor: pointer;
}
.step:disabled {
  opacity: 0.4;
  cursor: default;
}
</style>
