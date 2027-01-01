export interface Leaf { data: Uint8Array; size: number; at: bigint }
export interface Folder { kids: Map<string, Leaf | Folder>; at: bigint }
export type Node = Leaf | Folder

export const isFolder = (n: Node | undefined): n is Folder => n !== undefined && 'kids' in n

const steps = (path: string): string[] => {
  const out: string[] = []
  for (const part of path.split('/')) {
    if (part === '..') out.pop()
    else if (part !== '' && part !== '.') out.push(part)
  }
  return out
}

export class Disk {
  readonly root: Folder
  private readonly now: () => bigint

  constructor(now: () => bigint) {
    this.now = now
    this.root = { kids: new Map(), at: now() }
    for (const name of ['model', 'out', 'tmp', 'cache']) this.root.kids.set(name, { kids: new Map(), at: now() })
  }

  find(path: string): Node | undefined {
    let at: Node = this.root
    for (const part of steps(path)) {
      if (!isFolder(at)) return undefined
      const next = at.kids.get(part)
      if (!next) return undefined
      at = next
    }
    return at
  }

  home(path: string): { folder: Folder; name: string } | undefined {
    const parts = steps(path)
    const name = parts.pop()
    if (name === undefined) return undefined
    const folder = this.find(parts.join('/'))
    return isFolder(folder) ? { folder, name } : undefined
  }

  create(path: string): Leaf | undefined {
    const spot = this.home(path)
    if (!spot) return undefined
    const leaf: Leaf = { data: new Uint8Array(0), size: 0, at: this.now() }
    spot.folder.kids.set(spot.name, leaf)
    return leaf
  }

  mount(path: string, size: number, load: () => Uint8Array): void {
    let data: Uint8Array | undefined
    this.insert(path, {
      get data() { return data ??= load() },
      set data(next) { data = next },
      size, at: this.now(),
    })
  }

  write(path: string, data: Uint8Array): void {
    this.insert(path, { data, size: data.length, at: this.now() })
  }

  private insert(path: string, leaf: Leaf): void {
    let at = this.root
    const parts = steps(path)
    const name = parts.pop() as string
    for (const part of parts) {
      const next = at.kids.get(part)
      if (isFolder(next)) {
        at = next
        continue
      }
      const made: Folder = { kids: new Map(), at: this.now() }
      at.kids.set(part, made)
      at = made
    }
    at.kids.set(name, leaf)
  }

  read(path: string): Uint8Array | undefined {
    const leaf = this.find(path)
    return leaf && !isFolder(leaf) ? leaf.data.subarray(0, leaf.size) : undefined
  }

  names(path: string): string[] {
    const folder = this.find(path)
    return isFolder(folder) ? [...folder.kids.keys()] : []
  }

  remove(path: string): void {
    const spot = this.home(path)
    spot?.folder.kids.delete(spot.name)
  }

  put(leaf: Leaf, at: number, bytes: Uint8Array): void {
    this.size(leaf, Math.max(leaf.size, at + bytes.length))
    leaf.data.set(bytes, at)
  }

  size(leaf: Leaf, size: number): void {
    if (size > leaf.data.length) {
      const next = new Uint8Array(leaf.size === 0 ? size : Math.max(size, leaf.data.length * 2))
      next.set(leaf.data.subarray(0, leaf.size))
      leaf.data = next
    } else if (size > leaf.size) leaf.data.fill(0, leaf.size, size)
    leaf.size = size
    leaf.at = this.now()
  }
}
