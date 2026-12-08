<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { NButton, NIcon, NEmpty, NSwitch, NRadioGroup, NRadioButton } from 'naive-ui'
import { ChevronLeft, ChevronRight, Eye, EyeOff, PictureInPicture } from '@vicons/tabler'
import { loadWords } from '../lib/store'
import { useLearnDeck, type LearnMode } from '../lib/learnDeck'
import { api } from '../lib/api'
import { formatMeaning } from '../lib/meaning'

const hideMeaning = ref(true)
const revealed = ref(false)
const { mode, setMode, position, total, current, canPrev, canNext, next: goNext, prev: goPrev } = useLearnDeck()

const progressPercent = computed(() => (total.value ? ((position.value + 1) / total.value) * 100 : 0))

// 词性已经包含在释义第一行时（如“n. 关系…”），不再单独显示
const showPartOfSpeech = computed(() => {
  const entry = current.value
  return !!entry?.part_of_speech && !entry.meaning.trimStart().startsWith(entry.part_of_speech)
})

function resetReveal() {
  revealed.value = !hideMeaning.value
}
function next() {
  goNext()
  resetReveal()
}
function prev() {
  goPrev()
  resetReveal()
}
function toggleReveal() {
  revealed.value = !revealed.value
}

watch([hideMeaning, mode], resetReveal)

function onKey(e: KeyboardEvent) {
  if (e.key === 'ArrowRight') next()
  else if (e.key === 'ArrowLeft') prev()
  else if (e.key === ' ') {
    e.preventDefault()
    toggleReveal()
  }
}

onMounted(async () => {
  await loadWords()
  resetReveal()
  window.addEventListener('keydown', onKey)
})
onBeforeUnmount(() => window.removeEventListener('keydown', onKey))
</script>

<template>
  <div class="learn">
    <div class="top">
      <NRadioGroup :value="mode" size="small" @update:value="(value: LearnMode) => setMode(value)">
        <NRadioButton value="order">按顺序</NRadioButton>
        <NRadioButton value="random">随机</NRadioButton>
      </NRadioGroup>
      <NSwitch v-model:value="hideMeaning" size="small">
        <template #checked>先隐藏释义</template>
        <template #unchecked>直接显示释义</template>
      </NSwitch>
      <div class="spacer" />
      <span class="keys muted">空格 显示 / 隐藏　← → 切换</span>
      <NButton size="small" quaternary @click="api.openLearnMini()">
        <template #icon><NIcon :component="PictureInPicture" /></template>
        小窗学习
      </NButton>
    </div>

    <NEmpty v-if="!current" description="词库为空，先去收藏几个单词吧" style="margin-top: 80px" />
    <div v-else class="card stage">
      <div class="bar"><div class="bar-fill" :style="{ width: progressPercent + '%' }" /></div>

      <div class="head">
        <span class="word">{{ current.word }}</span>
        <span class="phonetic">{{ current.phonetic }}</span>
        <span v-if="showPartOfSpeech" class="pos muted">{{ current.part_of_speech }}</span>
        <span class="progress muted">{{ position + 1 }} / {{ total }}</span>
      </div>

      <div class="meaning-area">
        <template v-if="revealed">
          <div class="meaning">{{ formatMeaning(current.meaning) }}</div>
          <div v-for="(ex, i) in current.examples" :key="i" class="example">
            <div class="en">{{ ex.english }}</div>
            <div v-if="ex.chinese" class="zh">{{ ex.chinese }}</div>
          </div>
        </template>
        <div v-else class="hidden-tip muted">释义已隐藏</div>
      </div>

      <div class="controls">
        <NButton class="ctl" :disabled="!canPrev" @click="prev">
          <template #icon><NIcon :component="ChevronLeft" /></template>
          上一个
        </NButton>
        <NButton class="ctl main" :type="revealed ? 'default' : 'primary'" :secondary="revealed" @click="toggleReveal">
          <template #icon><NIcon :component="revealed ? EyeOff : Eye" /></template>
          {{ revealed ? '隐藏释义' : '显示释义' }}
        </NButton>
        <NButton class="ctl" :disabled="!canNext" icon-placement="right" @click="next">
          下一个
          <template #icon><NIcon :component="ChevronRight" /></template>
        </NButton>
      </div>
    </div>
  </div>
</template>

<style scoped>
.learn {
  padding: 10px 18px 12px;
  height: 100%;
  min-height: 0;
  display: flex;
  flex-direction: column;
  gap: 8px;
}
.top {
  flex: none;
  display: flex;
  align-items: center;
  gap: 14px;
}
.keys {
  font-size: 12px;
  white-space: nowrap;
}
.stage {
  position: relative;
  flex: 1;
  min-height: 0;
  padding: 14px 22px 12px;
  display: flex;
  flex-direction: column;
  gap: 4px;
  max-width: 780px;
  width: 100%;
  margin: 0 auto;
  overflow: hidden;
}
.bar {
  position: absolute;
  top: 0;
  left: 0;
  right: 0;
  height: 3px;
  background: var(--border);
}
.bar-fill {
  height: 100%;
  background: var(--accent);
  transition: width 0.2s ease;
}
.head {
  flex: none;
  display: flex;
  align-items: baseline;
  gap: 12px;
}
.word {
  font-size: 30px;
  font-weight: 600;
  letter-spacing: 0.3px;
}
.phonetic {
  font-size: 15px;
  color: var(--text-2);
}
.pos {
  font-size: 13px;
}
.progress {
  margin-left: auto;
  font-size: 12px;
}
.meaning-area {
  flex: 1;
  min-height: 0;
  margin-top: 6px;
  display: flex;
  flex-direction: column;
  gap: 6px;
  overflow-y: auto;
}
.hidden-tip {
  margin: auto;
  font-size: 14px;
}
.meaning {
  font-size: 16px;
  line-height: 1.45;
  white-space: pre-line;
}
.example {
  flex: none;
  padding: 5px 12px;
  background: var(--bg);
  border-radius: 6px;
  line-height: 1.35;
}
.example .en {
  font-size: 14px;
}
.example .zh {
  font-size: 13px;
  color: var(--text-2);
}
.controls {
  flex: none;
  display: flex;
  justify-content: center;
  gap: 10px;
  padding-top: 8px;
}
.ctl {
  width: 118px;
}
.ctl.main {
  width: 138px;
}

/* 窄窗口（放在屏幕旁边背单词）：只留单词、释义和切换按钮 */
@media (max-width: 520px) {
  .learn {
    padding: 10px;
    gap: 8px;
  }
  .top {
    display: none;
  }
  .stage {
    padding: 14px;
  }
  .head {
    flex-wrap: wrap;
    gap: 4px 10px;
  }
  .word {
    font-size: 24px;
  }
  .meaning {
    font-size: 15px;
  }
  .ctl,
  .ctl.main {
    width: auto;
    flex: 1;
  }
}
</style>
