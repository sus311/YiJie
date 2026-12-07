<script setup lang="ts">
import { defineAsyncComponent } from 'vue'
import { NConfigProvider, NMessageProvider, NDialogProvider, darkTheme, type GlobalThemeOverrides } from 'naive-ui'
import { getCurrentWindow } from '@tauri-apps/api/window'
const MainWindow = defineAsyncComponent(() => import('./windows/MainWindow.vue'))
const PopupWindow = defineAsyncComponent(() => import('./windows/PopupWindow.vue'))
const OcrWindow = defineAsyncComponent(() => import('./windows/OcrWindow.vue'))
const LearnMiniWindow = defineAsyncComponent(() => import('./windows/LearnMiniWindow.vue'))

const themeOverrides: GlobalThemeOverrides = {
  common: {
    primaryColor: '#5f70f5',
    bodyColor: '#1a1e42',
    cardColor: '#232857',
    modalColor: '#232857',
    popoverColor: '#262c63',
    tableColor: '#232857',
    inputColor: 'rgba(255, 255, 255, 0.05)',
    borderColor: '#303670',
    dividerColor: '#303670',
    primaryColorHover: '#7886ff',
    primaryColorPressed: '#4a5ae0',
    primaryColorSuppl: '#7886ff',
    successColor: '#5fd0a0',
    errorColor: '#ff7a7a',
    warningColor: '#ffb347',
    borderRadius: '8px',
    fontFamily: "'Segoe UI', 'Microsoft YaHei UI', 'Microsoft YaHei', system-ui, sans-serif",
    fontSizeMedium: '14px',
  },
}

const which = getCurrentWindow().label
if (which !== 'main') document.documentElement.classList.add('auxiliary-window')
</script>

<template>
  <NConfigProvider abstract :theme="darkTheme" :theme-overrides="themeOverrides">
    <NDialogProvider>
      <NMessageProvider>
        <PopupWindow v-if="which.startsWith('popup')" />
        <OcrWindow v-else-if="which === 'ocr'" />
        <LearnMiniWindow v-else-if="which === 'learn-mini'" />
        <MainWindow v-else />
      </NMessageProvider>
    </NDialogProvider>
  </NConfigProvider>
</template>
