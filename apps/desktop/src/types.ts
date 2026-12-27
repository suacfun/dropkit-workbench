export type Kind = 'image' | 'video' | 'audio' | 'pdf' | 'other'
export type Page =
  | 'home'
  | 'image'
  | 'video'
  | 'audio'
  | 'pdf'
  | 'files'
  | 'workflow'
  | 'queue'
  | 'history'
  | 'settings'
  | 'help'
export type Policy = 'number' | 'skip' | 'ask' | 'overwrite'
export type Status =
  | 'Pending'
  | 'Preparing'
  | 'Running'
  | 'Completed'
  | 'Failed'
  | 'Cancelled'
  | 'Cancelling'
  | 'Interrupted'
export interface Problem {
  code: string
  detail: string
  retryable: boolean
}
export interface FileInfo {
  name: string
  path: string
  kind: Kind
  size: number
  mime: string
  extension: string
  created: number | null
  modified: number | null
  readable: boolean
  symlink: boolean
  supported: boolean
  recommended: string[]
  problem: Problem | null
  properties: Record<string, unknown> | null
}
export type Field = number | string | null | boolean
export type Options = Record<string, Field>
export interface Action {
  tool: string
  options: Options
}
export interface Step {
  enabled: boolean
  action: Action
}
export interface Plan {
  version: 1
  id: string
  name: string
  steps: Step[]
  failure: 'continue' | 'stopBatch'
}
export interface Spec {
  id: string
  category: Page
  icon: string
  inputs: Kind[]
  output: Kind | null
  engine: string
  group: boolean
  batch: boolean
  preview: boolean
  cancel: boolean
  available: boolean
  version: number
  defaults: Action
  schema: string
  resources: { cpu: boolean; memoryMb: number; external: boolean }
}
export interface Request {
  files: string[]
  plan: Plan
  policy: Policy
  directory: string | null
  suffix: string
  priority: number
}
export interface Outcome {
  outputFiles: string[]
  outputBytes: number
  warnings: string[]
  data: Record<string, unknown> | null
}
export interface Task {
  id: string
  batchId: string
  request: Request
  toolId: string
  status: Status
  progress: number | null
  step: number
  stage: string
  error: Problem | null
  inputBytes: number
  outcome: Outcome
  createdAt: number
  startedAt: number | null
  finishedAt: number | null
  retryOf: string | null
}
export interface Settings {
  language: 'system' | 'zh-CN' | 'en-US'
  theme: 'system' | 'light' | 'dark'
  compact: boolean
  scale: number
  notifications: boolean
  concurrency: number
  directory: string | null
  policy: Policy
  quality: number
  favorites: string[]
  presets: Record<string, Action>
  workflows: Plan[]
  startupPage: string
  startMaximized: boolean
}
export interface Media {
  identity: { directory: string; ffmpegHash: string; ffprobeHash: string }
  ffmpeg: string
  ffprobe: string
  encoders: string[]
  videoEncoders: string[]
  videoFormats: { name: string; video: string[]; audio: string[] }[]
  muxers: string[]
  audioFormats: string[]
  gif: boolean
}
export interface Init {
  media: Media | null
  tools: Spec[]
  settings: Settings
  version: string
}
export interface Preview {
  thumbnail: string
  size?: number
  data?: Record<string, unknown>
}
export type Selection = { files: FileInfo[]; folders: string[] }

export interface Delta {
  cursor: number
  order: string[] | null
  updates: Task[]
  storageError: Problem | null
}
