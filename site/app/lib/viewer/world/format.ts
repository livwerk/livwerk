export const FORMAT = 'livwerk-world'
export const VERSION = 1

export type At = [level: number, column: number, row: number]
export type Point = [number, number, number]

export interface TileInfo {
  at: At
  file: string
  mark: string
  bytes: number
  gpu: number
  tris: number
  draws: number
  err: number
  origin: Point
  box: [number, number, number, number, number, number]
  uses: number[]
  kinds: Record<string, number>
}

export interface KindInfo {
  wide: number
  high: number
  mark: string
  inside?: boolean
  sway?: boolean
  lods: { err: number; tris: number; files: number[] }[]
  moves?: { of: string; tris: number; files: number[] }[]
}

export interface Sketch { name: string; size: number; sea?: number; start?: { eye?: Point; look?: Point }; n: number; high: number[]; tint: number[] }

export interface WorldFile {
  format: string
  version: number
  source: string
  world: { name: string; size: number; cell: number; step: number; top: number; seed: number; sea?: number; start?: { eye?: Point; look?: Point }; relief?: { cell: number; low: number[] }; sketch?: Sketch }
  files: [name: string, bytes: number, gpu: number, small?: string][]
  kinds: Record<string, KindInfo>
  tiles: TileInfo[]
}

export interface Node {
  key: string
  info: TileInfo
  level: number
  up: Node | null
  kids: Node[]
  mid: Point
  half: Point
  round: number
}

export const keyOf = (at: readonly number[]) => at.join('/')

export class WorldIndex {
  readonly nodes = new Map<string, Node>()
  readonly roots: Node[] = []
  readonly files = new Map<string, { bytes: number; gpu: number; small?: string }>()

  constructor(readonly file: WorldFile) {
    if (file.format !== FORMAT) throw new Error('This is not a Livwerk world index')
    if (file.version !== VERSION) throw new Error('World index version ' + file.version + ' is not supported. Export the world again')
    for (const [name, bytes, gpu, small] of file.files) this.files.set(name, { bytes, gpu, small })
    for (const info of file.tiles) {
      const b = info.box, half: Point = [(b[3] - b[0]) / 2, (b[4] - b[1]) / 2, (b[5] - b[2]) / 2]
      this.nodes.set(keyOf(info.at), { key: keyOf(info.at), info, level: info.at[0], up: null, kids: [], mid: [(b[0] + b[3]) / 2, (b[1] + b[4]) / 2, (b[2] + b[5]) / 2], half, round: Math.hypot(...half) })
    }
    for (const n of this.nodes.values()) {
      const [l, i, j] = n.info.at
      n.up = this.nodes.get(keyOf([l + 1, i >> 1, j >> 1])) ?? null
      if (n.up) n.up.kids.push(n)
      else this.roots.push(n)
    }
  }

  update(key: string, info: TileInfo) {
    const n = this.nodes.get(key)
    if (!n) return
    const b = info.box
    n.info = info
    n.half = [(b[3] - b[0]) / 2, (b[4] - b[1]) / 2, (b[5] - b[2]) / 2]
    n.mid = [(b[0] + b[3]) / 2, (b[1] + b[4]) / 2, (b[2] + b[5]) / 2]
    n.round = Math.hypot(...n.half)
  }

  name(file: number) {
    return this.file.files[file]![0]
  }
}
