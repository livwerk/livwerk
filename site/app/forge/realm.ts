import type { Kernel, KernelHost } from './kernel'
import type { ForgeLog, ForgeVar } from './types'

export interface KitFile {
  size: number
  create(native: object): Runtime
}

interface Runtime extends Kit {
  bindings: object
  builtins: object
  dispatch: (name: string, data: string) => string
  meta: (target: object, own: unknown) => void
  sketch: () => void
}

const LEVELS: [string, ForgeLog['level']][] = [['[warning] ', 'warn'], ['[error] ', 'error']]

export class Realm {
  kernel: Kernel | null = null
  readonly vars: Record<string, ForgeVar> = {}
  private runtime?: Runtime
  private readonly tick = performance.now.bind(performance)
  private readonly start = this.tick()

  constructor(private readonly kit: KitFile, private readonly log: (level: ForgeLog['level'], text: string) => void) {}

  initialize() {
    this.runtime = this.kit.create({
      call: (name: string, args: string) => (this.kernel as Kernel).call(name, args),
      vars: this.vars,
      now: () => this.tick() - this.start,
      log: (text: string) => this.say(text),
      heap: () => '{}',
    })
  }

  readonly run: KernelHost['scripts'] = (code) => {
    if (!this.runtime) {
      if (this.kit.size !== code.length) throw new Error('kit.js and forge.wasm come from different builds')
      this.initialize()
      return ''
    }
    const at = code.indexOf('\n')
    return this.runtime.dispatch(code.slice(0, at), code.slice(at + 1))
  }

  async connect(url: string, begin?: () => void): Promise<void> {
    const runtime = this.runtime
    if (!runtime) throw new Error('Model runtime not initialized')
    const scope = await import(url)
    scope.connect(runtime.bindings, runtime.builtins, (target: object, path: string, main: boolean, own: unknown) => {
      Object.assign(target, { main, path, dir: path.slice(0, path.lastIndexOf('/')) })
      runtime.meta(target, own)
    }, begin)
  }

  sketch(): void { this.runtime?.sketch() }

  narrow(id: string) {
    const kit = this.runtime
    if (!kit || kit.sites.has(id)) return 0
    const roots = kit.all.filter(p => !p.parent && !p.hidden)
    if (roots.some(p => p.shell || p.twin || p.name === 'pair' || p.game || p.added || p.ids)) return 0
    const matches = roots.filter(p => p.name && (id === p.name || id.startsWith(p.name + '.')))
    if (matches.length !== 1 || roots.some(p => !p.name || /[.#]|[0-9]$/.test(p.name))) return 0
    let skipped = 0
    for (const p of roots) {
      if (p === matches[0] || p.kind === 'mesh') continue
      p.hidden = true
      skipped++
    }
    return skipped
  }

  places(find: (stack: string) => { file: string; line?: number; column?: number } | null) {
    return places(this.runtime, find)
  }

  private say(text: string): void {
    const level = LEVELS.find(([mark]) => text.startsWith(mark))
    if (level) this.log(level[1], text.slice(level[0].length))
    else if (!text.startsWith('[脚本] 没人接的 Promise 出错')) this.log('log', text)
  }
}

interface Piece { parent?: Piece; kind?: string; shell?: boolean; game?: unknown; twin?: Piece; added?: boolean; hidden?: boolean; ids?: string[]; site?: Error; kids?: Piece[]; seal?: unknown; name?: string }
interface Kit { all: Piece[]; sites: Map<string, Error> }

function inside(piece: Piece, path: string[]): Piece {
  const [name, ...rest] = path
  if (!name || piece.seal) return piece
  for (const kid of piece.kids ?? []) {
    if (kid.shell || kid.name === 'pair') {
      const found = inside(kid, path)
      if (found !== kid) return found
    } else if (kid.name === name || kid.name === name.replace(/\d+$/, '')) return inside(kid, rest)
  }
  return piece
}

function places(kit: Kit | undefined, find: (stack: string) => { file: string; line?: number; column?: number } | null): Record<string, { file: string; line?: number; column?: number }> {
  const out: Record<string, { file: string; line?: number; column?: number }> = {}
  if (!kit) return out
  for (const [id, error] of kit.sites) {
    const at = find(String(error.stack ?? ''))
    if (at) out[id] = at
  }
  for (const piece of kit.all) {
    if (!piece.ids?.length || !piece.site) continue
    const seen = new Map<Piece, ReturnType<typeof find>>()
    for (const id of piece.ids) {
      const from = inside(piece, id.split('.').slice(1))
      if (!seen.has(from)) seen.set(from, find(String((from.site ?? piece.site).stack ?? '')))
      const at = seen.get(from)
      if (at) out[id] = at
    }
  }
  return out
}
