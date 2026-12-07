<script setup lang="ts">
import { useId } from 'vue'

// 中英互译图标：左上描边对话气泡内是“中”，右下实心对话气泡内镂空“A”，两个气泡之间留出缝隙。
const iconId = useId()
const gapMaskId = `translate-icon-gap-${iconId}`
const letterMaskId = `translate-icon-letter-${iconId}`
const frontBubble =
  'M12 10H19A3 3 0 0 1 22 13V17A3 3 0 0 1 19 20V22.8L16 20H12A3 3 0 0 1 9 17V13A3 3 0 0 1 12 10Z'
</script>

<template>
  <svg
    xmlns="http://www.w3.org/2000/svg"
    width="1em"
    height="1em"
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="1.8"
    stroke-linecap="round"
    stroke-linejoin="round"
    aria-hidden="true"
  >
    <defs>
      <mask :id="gapMaskId">
        <rect width="24" height="24" fill="white" />
        <path :d="frontBubble" fill="black" stroke="black" stroke-width="3" />
      </mask>
      <mask :id="letterMaskId">
        <rect width="24" height="24" fill="white" />
        <path d="M13 18 15.5 12 18 18M13.9 16.2H17.1" stroke="black" stroke-width="1.8" />
      </mask>
    </defs>
    <g :mask="`url(#${gapMaskId})`">
      <path d="M5 2H13A3 3 0 0 1 16 5V11A3 3 0 0 1 13 14H8L5 16.8V14A3 3 0 0 1 2 11V5A3 3 0 0 1 5 2Z" />
      <path d="M4.8 4.6H10.4V8.2H4.8ZM7.6 3.4V9.8" stroke-width="1.5" />
    </g>
    <path :d="frontBubble" fill="currentColor" stroke="none" :mask="`url(#${letterMaskId})`" />
  </svg>
</template>
