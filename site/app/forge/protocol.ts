import type { ForgeLog, ForgeVar } from './types'

export interface Spot { file: string; line?: number; column?: number }

export interface Mood { draft: boolean; detail: number | string | null; off: string | null }

export interface Ask extends Mood {
  id: number
  preview: boolean
  cold: boolean
  isolate?: string
  files: Record<string, string>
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
  | { type: 'wake'; memory: ArrayBuffer | null; mood: Mood }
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
  blocks?: Block[]
  split?: boolean
  report: Record<string, unknown> | null
  lines: Record<string, Spot>
  failure: Failure | null
  ms: Record<string, number>
}

export type FromWorker =
  | { type: 'opened' }
  | { type: 'back'; memory: ArrayBuffer }
  | { type: 'awake'; version: string; ms: { hydrate: number; boot: number } }
  | { type: 'broken'; text: string }
  | { type: 'stage'; stage: 'link' | 'script' | 'export' }
  | { type: 'log'; log: ForgeLog }
  | { type: 'done'; outcome: Outcome }
  | { type: 'kept'; memory: ArrayBuffer | null }
