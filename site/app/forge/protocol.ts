import type { Import } from 'es-module-lexer'
import type { ForgeLog, ForgeVar, RenderFile, RenderMode } from './types'

export interface Scan { imports: readonly Import[]; globals: string }
export type Scans = Map<string, Scan>

export interface Spot { file: string; line?: number; column?: number }

export interface Mood { draft: boolean; detail: number | string | null; off: string | null }

export interface Ask extends Mood {
  id: number
  render?: RenderMode
  texture?: number
  preview: boolean
  cold: boolean
  isolate?: string
  files: Record<string, string>
  scans: Scans
  invalid: Record<string, { line: number; column: number; text: string }>
  entry: string
  vars: Record<string, ForgeVar>
  check: boolean
  sketch: boolean
}

export interface Block { key: string; bytes?: ArrayBuffer; length?: number }
export type Work = Omit<Ask, 'files'> & { sources: [string, Blob][]; reuse: string[] }

export type ToWorker =
  | { type: 'open'; module: WebAssembly.Module; kit: string }
  | { type: 'wake'; tls?: number; shared?: WebAssembly.Memory; seed?: WebAssembly.Memory; threads: number; memory: ArrayBuffer | null; mood: Mood }
  | { type: 'run'; ask: Work }

export interface Failure {
  key: string
  vars: Record<string, string>
  at: Spot | null
  hint: string
  modules: string[]
  crash: boolean
}

export interface Outcome {
  id: number
  glb: ArrayBuffer | null
  media?: RenderFile[]
  blocks?: Block[]
  split?: boolean
  report: Record<string, unknown> | null
  scans?: Scans
  lines: Record<string, Spot>
  failure: Failure | null
  ms: Record<string, number>
}

export interface VideoFrameData { rgb: ArrayBuffer; width: number; height: number; fps: number; count: number }

export type FromWorker =
  | { type: 'frame'; data: VideoFrameData }
  | { type: 'spawn'; id: number; arg: number }
  | { type: 'opened' }
  | { type: 'back'; memory: ArrayBuffer }
  | { type: 'awake'; version: string; ms: { hydrate: number; boot: number } }
  | { type: 'broken'; text: string }
  | { type: 'stage'; stage: 'link' | 'script' | 'export' }
  | { type: 'log'; log: ForgeLog }
  | { type: 'done'; outcome: Outcome }
  | { type: 'kept'; tls?: number; memory: ArrayBuffer | null }
