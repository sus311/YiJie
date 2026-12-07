export interface Example {
  english: string
  chinese: string
}

export interface WordEntry {
  id: string
  word: string
  phonetic: string
  meaning: string
  part_of_speech?: string | null
  examples: Example[]
  created_at: string
  updated_at: string
  edited: boolean
}

export type ContentKind = 'word' | 'phrase' | 'sentence'

export type Lookup =
  | ({ kind: 'word' } & WordEntry)
  | { kind: 'phrase'; text: string; meaning: string; note: string }
  | { kind: 'sentence'; text: string; translation: string }

export interface QueryResponse {
  lookup: Lookup
  from_cache: boolean
  in_vocabulary: boolean
  vocabulary: WordEntry | null
  vocab_differs: boolean
  notice: string | null
}

export interface Shortcuts {
  translate: string
  screenshot: string
  main_window: string
}

export interface Behavior {
  autostart: boolean
  close_to_tray: boolean
  start_minimized: boolean
  minimize_to_tray: boolean
}

export interface CacheConfig {
  enabled: boolean
  max_entries: number
}

export interface Config {
  source_language: 'auto' | 'en' | 'zh'
  shortcuts: Shortcuts
  behavior: Behavior
  cache: CacheConfig
  vocabulary_path: string | null
  window_scale_pct: number
  pin_limit: number
}

export interface InitInfo {
  config: Config
  vocab_count: number
  vocab_path: string
  cache_count: number
  notice: string | null
  log_path: string
  autostart_supported: boolean
  pending_page: string | null
}

export interface AddResult {
  status: 'added' | 'exists'
  entry: WordEntry
}

export interface ImportResult {
  imported: number
  skipped: number
}

export interface ShortcutCheck {
  ok: boolean
  message: string
}

export interface PendingPopup {
  text: string | null
  error: string | null
  cursor_x: number
  cursor_y: number
}

export interface ScreenshotInfo {
  png_base64: string
  width: number
  height: number
  origin_x: number
  origin_y: number
}

export function emptyEntry(): WordEntry {
  return {
    id: '',
    word: '',
    phonetic: '',
    meaning: '',
    part_of_speech: null,
    examples: [],
    created_at: '',
    updated_at: '',
    edited: false,
  }
}
