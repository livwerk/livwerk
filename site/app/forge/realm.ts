import type { Kernel, KernelHost } from './kernel'
import type { ForgeLog, ForgeVar } from './types'

export interface KitFile {
  scripts: [size: number, run: () => unknown][]
  extra: Record<string, () => unknown>
}

interface Engine { call: (name: string, args?: unknown) => unknown }

const realm = globalThis as unknown as Record<string, unknown> & { engine: Engine }
const PRELUDE = 1

const LEVELS: [string, ForgeLog['level']][] = [['[警告] ', 'warn'], ['[错误] ', 'error']]

export class Realm {
  kernel: Kernel | null = null
  readonly vars: Record<string, ForgeVar> = {}
  private at = 0
  private plain: Engine['call'] | null = null
  private readonly native: Record<string, unknown>

  constructor(
    private readonly kit: KitFile,
    private readonly log: (level: ForgeLog['level'], text: string) => void,
  ) {
    const tick = performance.now.bind(performance)
    const none = () => undefined
    this.native = {
      call: (name: string, args: string) => (this.kernel as Kernel).call(String(name), args === undefined ? '' : String(args)),
      now: () => tick() - start,
      log: (text: string) => this.say(String(text)),
      heap: () => '{"used":0,"total":0,"external":0,"malloced":0}',
      info: () => 'livwerk',
      mathNames: () => '',
      blobPut: none,
      blobTake: none,
      readFile: () => {
        throw new Error('engine.loadBlob')
      },
      systemAdd: none,
      systemGate: none,
      commandAdd: none,
      stateAdd: none,
      viewAdd: none,
      systemsClear: none,
      stepRev: none,
      stepLocal: none,
      stepBulk: none,
      stepCall: none,
      stepMath: none,
    }
    const start = tick()
  }

  readonly run: KernelHost['scripts'] = (code) => {
    const extra = this.kit.extra[code]
    if (extra) return extra()
    const next = this.kit.scripts[this.at]
    if (!next || next[0] !== code.length) throw new Error('kit.js and forge.wasm come from different builds')
    const got = next[1]()
    if (this.at++ === PRELUDE) {
      const { engine } = realm
      const plain = (this.plain = engine.call)
      engine.call = (name, args) => (name === '__vars' ? this.vars : plain(name, args))
    }
    return got
  }

  install(): void {
    realm.__native = this.native
  }

  sketch(): void {
    ;(realm.__kit as { shading?: boolean }).shading = false
  }

  settle(): void {
    if (this.plain) realm.engine.call = this.plain
  }

  private say(text: string): void {
    const level = LEVELS.find(([mark]) => text.startsWith(mark))
    if (level) this.log(level[1], text.slice(level[0].length))
    else if (!text.startsWith('[脚本] 没人接的 Promise 出错')) this.log('log', text)
  }
}

interface Piece { ids?: string[]; site?: Error; kids?: Piece[]; seal?: unknown; name?: string }
interface Kit { all: Piece[]; sites: Map<string, Error> }

export function places(find: (stack: string) => { file: string; line?: number; column?: number } | null): Record<string, { file: string; line?: number; column?: number }> {
  const out: Record<string, { file: string; line?: number; column?: number }> = {}
  const kit = realm.__kit as Kit | undefined
  if (!kit) return out
  for (const [id, error] of kit.sites) {
    const at = find(String(error.stack ?? ''))
    if (at) out[id] = at
  }
  for (const piece of kit.all) {
    if (!piece.ids?.length || !piece.site) continue
    const at = find(String(piece.site.stack ?? ''))
    if (at) for (const id of piece.ids) out[id] = at
  }
  return out
}
