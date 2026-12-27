import { create } from 'zustand'
import { api } from './services'
import type {
  Delta,
  FileInfo,
  Page,
  Init,
  Problem,
  Task,
  Settings,
  Action,
  Spec,
  Plan,
} from './types'
import { z } from 'zod'

interface State {
  usage: Record<string, number>
  page: Page
  init?: Init
  files: FileInfo[]
  folders: string[]
  inspecting: number
  active: Task[]
  history: Task[]
  action?: Action
  plan?: Plan
  error?: Problem
  storageError?: Problem | null
  hover: boolean
  thumbs: Record<string, string | null>
}
export const useApp = create<State>(() => ({
  usage: {},
  page: 'home',
  files: [],
  folders: [],
  inspecting: 0,
  active: [],
  history: [],
  hover: false,
  thumbs: {},
}))
export const get = useApp.getState
export const set = useApp.setState
const problem = z.object({ code: z.string(), detail: z.string(), retryable: z.boolean() })
export function report(e: unknown) {
  const parsed = problem.safeParse(e)
  if (parsed.success && parsed.data.code === 'Cancelled') return
  set({
    error: parsed.success
      ? parsed.data
      : { code: 'InternalError', detail: String(e).slice(0, 500), retryable: true },
  })
}
export async function run(fn: () => Promise<unknown>) {
  try {
    await fn()
  } catch (e) {
    report(e)
  }
}
export function mergeDelta(current: Task[], delta: Delta) {
  if (!delta.order && !delta.updates.length) return current
  const byId = new Map(current.map((x) => [x.id, x]))
  for (const row of delta.updates) byId.set(row.id, row)
  return delta.order ? delta.order.map((id) => byId.get(id)!) : current.map((t) => byId.get(t.id)!)
}
let cursor = 0
let refreshId = 0,
  historyId = 0
export async function refresh(history = true) {
  const id = ++refreshId
  const hid = history ? ++historyId : historyId
  const delta = await api.active(cursor)
  if (id === refreshId) {
    cursor = delta.cursor
    set((s) => ({ active: mergeDelta(s.active, delta), storageError: delta.storageError }))
  }
  if (history) {
    const [tasks, usage] = await Promise.all([api.history(0, 100), api.usage()])
    if (hid === historyId) set({ history: tasks, usage })
  }
}
export function navigate(page: Page) {
  set({ page, action: undefined })
}
export function choose(s: Spec) {
  const action = structuredClone(s.defaults)
  if ('quality' in action.options && s.category === 'image')
    action.options.quality = get().init?.settings.quality ?? 85
  set({ page: s.category, action })
}
export function mergeFiles(a: FileInfo[], b: FileInfo[]) {
  const map = new Map(a.map((x) => [x.path.toLocaleUpperCase('en-US'), x]))
  for (const f of b) map.set(f.path.toLocaleUpperCase('en-US'), f)
  return [...map.values()]
}
export async function addFiles(paths: string[]) {
  if (paths.length + get().files.length > 5000)
    throw { code: 'ResourceLimitExceeded', detail: '5000', retryable: false }
  set((s) => ({ inspecting: s.inspecting + 1 }))
  try {
    for (let i = 0; i < paths.length; i += 32) {
      const { files, folders } = await api.inspect(paths.slice(i, i + 32))
      set((s) => {
        // A re-inspected file may have changed on disk: drop its cached list thumbnail.
        const thumbs = { ...s.thumbs }
        for (const f of files) delete thumbs[f.path]
        return {
          files: mergeFiles(s.files, files),
          folders: [...s.folders, ...folders],
          page: s.action || s.page === 'workflow' ? s.page : 'home',
          thumbs,
        }
      })
    }
  } finally {
    set((s) => ({ inspecting: s.inspecting - 1 }))
  }
}
export function pasteFiles() {
  return run(async () => addFiles(await api.paste()))
}
/** Lazily fetch one list thumbnail through the cached Rust preview command. */
export function loadThumb(path: string) {
  if (path in get().thumbs) return
  set((s) => ({ thumbs: { ...s.thumbs, [path]: null } }))
  void api.preview(path, null).then(
    (p) => set((s) => ({ thumbs: { ...s.thumbs, [path]: p.thumbnail } })),
    () => {},
  )
}
export function pick(folder = false) {
  return run(async () => addFiles(await api.pick(folder)))
}
let pending = Promise.resolve()
export function save(patch: Partial<Settings>) {
  pending = pending
    .then(async () => {
      const init = get().init
      if (!init) return
      const settings = { ...init.settings, ...patch }
      await api.save(settings)
      set({ init: { ...init, settings } })
    })
    .catch(report)
  return pending
}
export function one(action: Action): Plan {
  return {
    id: 'single',
    version: 1,
    name: '',
    steps: [{ action, enabled: true }],
    failure: 'continue',
  }
}
export function displayName(path: string | undefined) {
  return path?.split(/[\\/]/).pop() ?? ''
}
