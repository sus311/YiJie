<script setup lang="ts">
import { ref } from 'vue'
import { api, errText } from '../lib/api'

const model = defineModel<string>({ required: true })
// 另外两项功能已经用的组合键，录到重复的直接提示
const props = defineProps<{ others: string[] }>()

const recording = ref(false)
const preview = ref('')
const hint = ref('')

// KeyboardEvent.code → 后端 hotkeys::parse_key 认识的按键名（按物理键位，不受 Shift / 输入法影响）
const NAMED_KEYS: Record<string, string> = {
  Space: 'Space', Enter: 'Enter', Tab: 'Tab', Backspace: 'Backspace',
  ArrowUp: 'Up', ArrowDown: 'Down', ArrowLeft: 'Left', ArrowRight: 'Right',
  Home: 'Home', End: 'End', PageUp: 'PageUp', PageDown: 'PageDown', Insert: 'Insert', Delete: 'Delete',
  Comma: ',', Period: '.', Slash: '/', Semicolon: ';', Quote: "'",
  BracketLeft: '[', BracketRight: ']', Backslash: '\\', Minus: '-', Equal: '=', Backquote: '`',
}

// 部分输入工具（远程桌面、按键映射软件）发出的按键没有 code，退回用 Windows 虚拟键码
const NAMED_KEY_CODES: Record<number, string> = {
  32: 'Space', 13: 'Enter', 9: 'Tab', 8: 'Backspace', 38: 'Up', 40: 'Down', 37: 'Left', 39: 'Right',
  36: 'Home', 35: 'End', 33: 'PageUp', 34: 'PageDown', 45: 'Insert', 46: 'Delete',
  188: ',', 190: '.', 191: '/', 186: ';', 222: "'", 219: '[', 221: ']', 220: '\\', 189: '-', 187: '=', 192: '`',
}
const MODIFIER_KEY_CODES = [16, 17, 18, 91, 92]

function keyName(e: KeyboardEvent) {
  const code = e.code
  if (/^Key[A-Z]$/.test(code)) return code.slice(3)
  if (/^Digit[0-9]$/.test(code)) return code.slice(5)
  if (/^F([1-9]|1[0-2])$/.test(code)) return code
  if (NAMED_KEYS[code]) return NAMED_KEYS[code]
  const vk = e.keyCode
  if ((vk >= 65 && vk <= 90) || (vk >= 48 && vk <= 57)) return String.fromCharCode(vk)
  if (vk >= 112 && vk <= 123) return `F${vk - 111}`
  return NAMED_KEY_CODES[vk]
}

function isModifierKey(e: KeyboardEvent) {
  return /^(Control|Alt|Shift|Meta|OS)/.test(e.code) || MODIFIER_KEY_CODES.includes(e.keyCode)
}

function modifierText(e: KeyboardEvent) {
  const parts = []
  if (e.ctrlKey) parts.push('Ctrl')
  if (e.altKey) parts.push('Alt')
  if (e.shiftKey) parts.push('Shift')
  if (e.metaKey) parts.push('Win')
  return parts
}

async function start() {
  recording.value = true
  preview.value = ''
  hint.value = ''
  try {
    await api.suspendShortcuts()
  } catch (e) {
    hint.value = errText(e)
  }
}

async function stop() {
  if (!recording.value) return
  recording.value = false
  preview.value = ''
  await api.resumeShortcuts().catch(() => undefined)
}

async function onKeydown(e: KeyboardEvent) {
  if (!recording.value) return
  e.preventDefault()
  e.stopPropagation()
  const mods = modifierText(e)
  if ((e.code === 'Escape' || e.keyCode === 27) && mods.length === 0) {
    ;(e.currentTarget as HTMLElement).blur()
    return
  }
  const target = e.currentTarget as HTMLElement
  const key = keyName(e)
  if (!key) {
    // 只按了修饰键：实时显示已按下的部分
    preview.value = mods.length ? `${mods.join('+')}+` : ''
    if (!isModifierKey(e)) hint.value = '这个键不支持，请换一个'
    return
  }
  if (mods.length === 0) {
    preview.value = ''
    hint.value = '需要同时按住 Ctrl / Alt / Shift / Win 中的至少一个'
    return
  }
  const value = [...mods, key].join('+')
  if (props.others.some((other) => other.toLowerCase() === value.toLowerCase())) {
    preview.value = ''
    hint.value = `${value} 已用于本程序的其他功能，请换一个`
    return
  }
  const check = await api.probeShortcut(value)
  if (!check.ok) {
    preview.value = ''
    hint.value = `${value} ${check.message}，请换一个`
    return
  }
  model.value = value
  target.blur()
}

function onKeyup(e: KeyboardEvent) {
  if (!recording.value) return
  e.preventDefault()
  const mods = modifierText(e)
  preview.value = mods.length ? `${mods.join('+')}+` : ''
}
</script>

<template>
  <div class="recorder-wrap">
    <div
      class="recorder"
      :class="{ active: recording }"
      tabindex="0"
      role="button"
      aria-label="录制快捷键"
      @focus="start"
      @blur="stop"
      @keydown="onKeydown"
      @keyup="onKeyup"
    >
      <span v-if="recording" class="placeholder">{{ preview || '请直接按下组合键，Esc 取消' }}</span>
      <span v-else>{{ model }}</span>
    </div>
    <span v-if="hint" class="hint">{{ hint }}</span>
  </div>
</template>

<style scoped>
.recorder-wrap {
  display: flex;
  align-items: center;
  gap: 10px;
  width: 100%;
}
.recorder {
  flex: 1;
  min-height: 28px;
  padding: 3px 10px;
  border: 1px solid var(--n-border-color, #e0e0e6);
  border-radius: 3px;
  background: var(--surface);
  cursor: pointer;
  font-size: 13px;
  line-height: 20px;
  outline: none;
  user-select: none;
}
.recorder:hover {
  border-color: var(--accent);
}
.recorder.active {
  border-color: var(--accent);
  box-shadow: 0 0 0 2px var(--accent-soft);
}
.placeholder {
  color: var(--text-2);
}
.hint {
  font-size: 12px;
  color: #d03050;
  white-space: nowrap;
}
</style>
