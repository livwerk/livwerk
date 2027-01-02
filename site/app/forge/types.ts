export type ForgeVar = number | string | boolean

export type RenderMode = 'image' | 'video'
export interface RenderFile { name: string; type: string; bytes: ArrayBuffer }

export interface RunRequest {
  files: Record<string, string>
  entry: string
  vars?: Record<string, ForgeVar>
  draft?: boolean
  sketch?: boolean
  check?: boolean
  detail?: number | string
  texture?: number
  render?: RenderMode
  preview?: boolean
  cold?: boolean
  isolate?: string
}

export interface ForgeError {
  message: string
  hint?: string
  file?: string
  line?: number
  column?: number
}

export interface ForgeParam {
  name: string
  type?: string
  value: ForgeVar
  min?: number
  max?: number
  step?: number
  of?: ForgeVar[]
  note?: string
  [key: string]: unknown
}

export interface ForgeIssue {
  kind: string
  who?: string
  with?: string
  text?: string
  file?: string
  line?: number
  [key: string]: unknown
}

export interface ForgeReport {
  tris: number
  size: [number, number, number]
  objects: { id: string; tris: number; size: [number, number, number]; [key: string]: unknown }[]
  warnings: string[]
  issues: ForgeIssue[]
  params: ForgeParam[]
  lines: Record<string, { file: string; line: number }>
  [key: string]: unknown
}

export interface RunResult {
  id: number
  ok: boolean
  cancelled: boolean
  glb: ArrayBuffer | null
  media?: RenderFile[]
  report: ForgeReport | null
  error: ForgeError | null
  ms: { total: number; script: number; [stage: string]: number }
}

export interface ForgeLog {
  run: number
  level: 'log' | 'info' | 'warn' | 'error'
  text: string
}

export type ForgeStage = 'download' | 'boot' | 'idle' | 'link' | 'script' | 'export' | 'failed'

export interface ForgeStatus {
  stage: ForgeStage
  progress?: number
  frames?: number
  message?: string
}

export interface ForgeRuntime {
  readonly ready: Promise<{ version: string }>
  run(request: RunRequest): Promise<RunResult>
  stop(): void
  reset(): void
  types(): Promise<{ path: string; text: string }[]>
  onLog(listener: (log: ForgeLog) => void): () => void
  onStatus(listener: (status: ForgeStatus) => void): () => void
  dispose(): void
}

export interface ForgeOptions {
  base?: string
  locale?: string
}

export type CreateForge = (options?: ForgeOptions) => ForgeRuntime
