import { invoke } from '@tauri-apps/api/core'
import type { Settings, Task, Init, Selection, Action, Preview, Request } from './types'
export const api = {
  configure: (mode: 'check' | 'choose' | 'forget') => invoke<Init>('configure_media', { mode }),
  init: () => invoke<Init>('init'),
  save: (settings: Settings) => invoke<void>('save', { settings }),
  pick: (folder = false) => invoke<string[]>('pick', { folder }),
  scan: (dir: string, recursive: boolean) => invoke<string[]>('scan', { dir, recursive }),
  output: () => invoke<string | null>('output'),
  inspect: (paths: string[]) => invoke<Selection>('inspect_files', { paths }),
  preview: (path: string, action: Action | null) => invoke<Preview>('preview', { path, action }),
  submit: (request: Request, passwords?: Record<string, string>) =>
    invoke<string>('submit', { request, passwords }),
  mapping: (request: Request) => invoke<import('./documents').Mapping[]>('mapping', { request }),
  active: () => invoke<Task[]>('active'),
  history: (offset = 0, count = 100) => invoke<Task[]>('history', { offset, count }),
  cancel: (id: string, batch = false) => invoke<number>('cancel', { id, batch }),
  retry: (id: string) => invoke<string>('retry', { id }),
  clear: () => invoke<boolean>('clear_history'),
  reveal: (id: string) => invoke<void>('reveal', { id }),
  quit: () => invoke<void>('quit'),
}
