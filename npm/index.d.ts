export declare const version: string
export type Project = { cwd?: string; trust?: boolean; entry?: string; vars?: Record<string, string | number | boolean>; draft?: boolean; check?: boolean; timeout?: number } & (
  { source: string; files?: never; file?: never } | { files: Record<string, string>; source?: never; file?: never } |
  { file: string; source?: never; files?: never }
)
export interface Result {
  glb: Uint8Array
  report: Record<string, unknown> & { tris?: number; size?: number[] }
  logs: { level: string; text: string }[]
}
export declare function run(input: string | Project): Promise<Result>
