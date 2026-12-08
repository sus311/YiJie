import { invoke } from '@tauri-apps/api/core'
import type {
  AddResult,
  Config,
  ImportResult,
  InitInfo,
  Lookup,
  PendingPopup,
  QueryResponse,
  ScreenshotInfo,
  ShortcutCheck,
  WordEntry,
} from './types'

export const api = {
  init: () => invoke<InitInfo>('get_init_info'),
  getConfig: () => invoke<Config>('get_config'),
  saveConfig: (config: Config) => invoke<Config>('save_config', { config }),
  validateShortcut: (value: string) => invoke<ShortcutCheck>('validate_shortcut', { value }),
  suspendShortcuts: () => invoke<void>('suspend_shortcuts'),
  resumeShortcuts: () => invoke<void>('resume_shortcuts'),
  probeShortcut: (value: string) => invoke<ShortcutCheck>('probe_shortcut', { value }),

  query: (text: string, force = false) => invoke<QueryResponse>('query_text', { text, force }),
  takePendingPopup: () => invoke<PendingPopup | null>('take_pending_popup'),
  openPopupWithText: (text: string) => invoke<void>('open_popup_with_text', { text }),
  showMain: () => invoke<void>('show_main_window'),
  pinPopup: (text: string, title: string) => invoke<void>('pin_popup', { text, title }),
  popupPinnedReady: () => invoke<void>('popup_pinned_ready'),
  openLearnMini: () => invoke<void>('open_learn_mini'),

  vocabulary: {
    list: () => invoke<WordEntry[]>('vocabulary_list'),
    get: (id: string) => invoke<WordEntry>('vocabulary_get', { id }),
    add: (entry: WordEntry) => invoke<AddResult>('vocabulary_add', { entry }),
    addFromLookup: (lookup: Lookup) => invoke<AddResult>('vocabulary_add_from_lookup', { lookup }),
    update: (id: string, patch: WordEntry) => invoke<WordEntry>('vocabulary_update', { id, patch }),
    remove: (id: string) => invoke<void>('vocabulary_delete', { id }),
    retranslate: (id: string, force = false) => invoke<WordEntry>('vocabulary_retranslate', { id, force }),
    import: (path: string) => invoke<ImportResult>('vocabulary_import', { path }),
    export: (path: string) => invoke<void>('vocabulary_export', { path }),
    setLocation: (path: string) => invoke<string>('vocabulary_set_location', { path }),
    clearCache: () => invoke<number>('clear_cache'),
    openPath: (path: string) => invoke<void>('open_path', { path }),
  },

  screenshot: {
    take: () => invoke<ScreenshotInfo>('take_screenshot'),
    crop: (x: number, y: number, w: number, h: number) => invoke<string>('crop_screenshot', { x, y, w, h }),
    release: () => invoke<void>('release_screenshot'),
  },
}

export function errText(e: unknown): string {
  if (typeof e === 'string') return e
  if (e && typeof e === 'object' && 'message' in e) return String((e as { message: unknown }).message)
  return String(e)
}
