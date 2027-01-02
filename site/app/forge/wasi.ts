import { type Disk, type Folder, type Leaf, type Node, isFolder } from './disk'

const OK = 0
const EBADF = 8
const EEXIST = 20
const EINVAL = 28
const EISDIR = 31
const ENOENT = 44
const ENOTDIR = 54
const ENOTEMPTY = 55
const ALL = 0xffffffffffffffffn

interface Handle { node: Node; path: string; at: number; append: boolean }

const settings = new TextEncoder().encode('RUST_MIN_STACK=8388608\0')

export class Exit extends Error {}

export interface WasiHost {
  memory: () => ArrayBuffer
  disk: Disk
  real: () => bigint
  mono: () => bigint
  random: (bytes: Uint8Array<ArrayBuffer>) => void
  print: (fd: 1 | 2, text: string) => void
}

export function wasi(host: WasiHost): Record<string, (...args: never[]) => number> {
  const { disk } = host
  const decoder = new TextDecoder()
  const encoder = new TextEncoder()
  const open = new Map<number, Handle>([[3, { node: disk.root, path: '/', at: 0, append: false }]])
  const partial: Record<1 | 2, string> = { 1: '', 2: '' }
  let next = 4
  const view = () => new DataView(host.memory())
  const bytes = (ptr: number, len: number) => new Uint8Array(host.memory(), ptr >>> 0, len >>> 0)
  const text = (ptr: number, len: number) => decoder.decode(bytes(ptr, len).slice())
  const under = (fd: number, ptr: number, len: number) => {
    const base = open.get(fd)
    return base ? `${base.path}/${text(ptr, len)}` : undefined
  }
  const stat = (ptr: number, node: Node) => {
    const v = view()
    bytes(ptr, 64).fill(0)
    ptr >>>= 0
    v.setUint8(ptr + 16, isFolder(node) ? 3 : 4)
    v.setBigUint64(ptr + 24, 1n, true)
    v.setBigUint64(ptr + 32, BigInt(isFolder(node) ? 0 : node.size), true)
    for (const k of [40, 48, 56]) v.setBigUint64(ptr + k, node.at, true)
    return OK
  }
  const vectors = (ptr: number, n: number) => {
    const v = view()
    return Array.from({ length: n }, (_, i) => bytes(v.getUint32((ptr >>> 0) + i * 8, true), v.getUint32((ptr >>> 0) + i * 8 + 4, true)))
  }
  const say = (fd: 1 | 2, piece: string) => {
    const lines = (partial[fd] + piece).split('\n')
    partial[fd] = lines.pop() as string
    for (const line of lines) host.print(fd, line)
  }
  const pull = (h: Handle, ptr: number, n: number, at: number) => {
    const leaf = h.node as Leaf
    let got = 0
    for (const to of vectors(ptr, n)) {
      const part = leaf.data.subarray(Math.min(leaf.size, at + got), Math.min(leaf.size, at + got + to.length))
      to.set(part)
      got += part.length
      if (part.length < to.length) break
    }
    return got
  }
  const push = (h: Handle, ptr: number, n: number, at: number) => {
    let done = 0
    for (const from of vectors(ptr, n)) {
      disk.put(h.node as Leaf, at + done, from)
      done += from.length
    }
    return done
  }
  const remove = (fd: number, ptr: number, len: number, folder: boolean) => {
    const path = under(fd, ptr, len)
    const spot = path === undefined ? undefined : disk.home(path)
    const node = spot?.folder.kids.get(spot.name)
    if (!spot || !node) return ENOENT
    if (isFolder(node) !== folder) return folder ? ENOTDIR : EISDIR
    if (isFolder(node) && node.kids.size > 0) return ENOTEMPTY
    spot.folder.kids.delete(spot.name)
    return OK
  }
  const zero = (a: number, b: number) => {
    view().setUint32(a >>> 0, 0, true)
    view().setUint32(b >>> 0, 0, true)
    return OK
  }

  return {
    args_sizes_get: zero,
    args_get: () => OK,
    environ_sizes_get(count: number, size: number) {
      view().setUint32(count >>> 0, 1, true)
      view().setUint32(size >>> 0, settings.length, true)
      return OK
    },
    environ_get(list: number, text: number) {
      view().setUint32(list >>> 0, text, true)
      bytes(text, settings.length).set(settings)
      return OK
    },
    sched_yield: () => OK,
    clock_res_get: (_id: number, out: number) => (view().setBigUint64(out >>> 0, 1000n, true), OK),
    clock_time_get: (id: number, _precision: bigint, out: number) => (view().setBigUint64(out >>> 0, id === 0 ? host.real() : host.mono(), true), OK),
    random_get(ptr: number, len: number) {
      for (let at = 0; at < len; at += 65536) {
        const part = new Uint8Array(Math.min(65536, len - at))
        host.random(part)
        bytes(ptr + at, part.length).set(part)
      }
      return OK
    },
    proc_exit(code: number) {
      throw new Exit(`exit ${code}`)
    },
    fd_prestat_get(fd: number, out: number) {
      if (fd !== 3) return EBADF
      view().setUint32(out >>> 0, 0, true)
      view().setUint32((out >>> 0) + 4, 1, true)
      return OK
    },
    fd_prestat_dir_name(fd: number, ptr: number) {
      if (fd !== 3) return EBADF
      bytes(ptr, 1)[0] = 47
      return OK
    },
    fd_fdstat_get(fd: number, out: number) {
      const h = open.get(fd)
      if (!h && fd > 2) return EBADF
      const v = view()
      bytes(out, 24).fill(0)
      out >>>= 0
      v.setUint8(out, h ? (isFolder(h.node) ? 3 : 4) : 2)
      v.setUint16(out + 2, h?.append ? 1 : 0, true)
      v.setBigUint64(out + 8, ALL, true)
      v.setBigUint64(out + 16, ALL, true)
      return OK
    },
    fd_fdstat_set_flags: () => OK,
    fd_sync: () => OK,
    fd_datasync: () => OK,
    fd_close: (fd: number) => (open.delete(fd) ? OK : EBADF),
    fd_filestat_get(fd: number, out: number) {
      const h = open.get(fd)
      return h ? stat(out, h.node) : EBADF
    },
    fd_filestat_set_times(fd: number, _access: bigint, modified: bigint, flags: number) {
      const h = open.get(fd)
      if (!h) return EBADF
      h.node.at = flags & 8 ? host.real() : flags & 4 ? modified : h.node.at
      return OK
    },
    fd_filestat_set_size(fd: number, size: bigint) {
      const h = open.get(fd)
      if (!h || isFolder(h.node)) return EBADF
      disk.size(h.node, Number(size))
      return OK
    },
    fd_read(fd: number, ptr: number, n: number, out: number) {
      const h = open.get(fd)
      if (!h) return EBADF
      if (isFolder(h.node)) return EISDIR
      const got = pull(h, ptr, n, h.at)
      h.at += got
      view().setUint32(out >>> 0, got, true)
      return OK
    },
    fd_pread(fd: number, ptr: number, n: number, at: bigint, out: number) {
      const h = open.get(fd)
      if (!h || isFolder(h.node)) return EBADF
      view().setUint32(out >>> 0, pull(h, ptr, n, Number(at)), true)
      return OK
    },
    fd_write(fd: number, ptr: number, n: number, out: number) {
      let done = 0
      if (fd === 1 || fd === 2) {
        for (const from of vectors(ptr, n)) {
          say(fd, decoder.decode(from.slice()))
          done += from.length
        }
      } else {
        const h = open.get(fd)
        if (!h || isFolder(h.node)) return EBADF
        if (h.append) h.at = h.node.size
        done = push(h, ptr, n, h.at)
        h.at += done
      }
      view().setUint32(out >>> 0, done, true)
      return OK
    },
    fd_pwrite(fd: number, ptr: number, n: number, at: bigint, out: number) {
      const h = open.get(fd)
      if (!h || isFolder(h.node)) return EBADF
      view().setUint32(out >>> 0, push(h, ptr, n, Number(at)), true)
      return OK
    },
    fd_seek(fd: number, offset: bigint, whence: number, out: number) {
      const h = open.get(fd)
      if (!h || isFolder(h.node)) return EBADF
      const at = Number(offset) + (whence === 0 ? 0 : whence === 1 ? h.at : h.node.size)
      if (at < 0) return EINVAL
      h.at = at
      view().setBigUint64(out >>> 0, BigInt(at), true)
      return OK
    },
    fd_tell(fd: number, out: number) {
      const h = open.get(fd)
      if (!h) return EBADF
      view().setBigUint64(out >>> 0, BigInt(h.at), true)
      return OK
    },
    fd_readdir(fd: number, ptr: number, len: number, cookie: bigint, out: number) {
      const h = open.get(fd)
      if (!h || !isFolder(h.node)) return EBADF
      const all = [...(h.node as Folder).kids]
      const to = bytes(ptr, len)
      let used = 0
      for (let i = Number(cookie); i < all.length && used < len; i++) {
        const [name, node] = all[i] as [string, Node]
        const label = encoder.encode(name)
        const row = new Uint8Array(24 + label.length)
        const v = new DataView(row.buffer)
        v.setBigUint64(0, BigInt(i + 1), true)
        v.setUint32(16, label.length, true)
        v.setUint8(20, isFolder(node) ? 3 : 4)
        row.set(label, 24)
        to.set(row.subarray(0, len - used), used)
        used += Math.min(row.length, len - used)
      }
      view().setUint32(out >>> 0, used, true)
      return OK
    },
    path_open(fd: number, _follow: number, ptr: number, len: number, create: number, _base: bigint, _inherit: bigint, flags: number, out: number) {
      const path = under(fd, ptr, len)
      if (path === undefined) return EBADF
      let node = disk.find(path)
      if (node && create & 1 && create & 4) return EEXIST
      if (!node && create & 1) node = disk.create(path)
      if (!node) return ENOENT
      if (create & 2 && !isFolder(node)) return ENOTDIR
      if (create & 8 && !isFolder(node)) disk.size(node, 0)
      open.set(next, { node, path, at: 0, append: (flags & 1) === 1 })
      view().setUint32(out >>> 0, next++, true)
      return OK
    },
    path_filestat_get(fd: number, _follow: number, ptr: number, len: number, out: number) {
      const path = under(fd, ptr, len)
      const node = path === undefined ? undefined : disk.find(path)
      return node ? stat(out, node) : ENOENT
    },
    path_readlink(fd: number, ptr: number, len: number) {
      const path = under(fd, ptr, len)
      return path !== undefined && disk.find(path) ? EINVAL : ENOENT
    },
    path_create_directory(fd: number, ptr: number, len: number) {
      const path = under(fd, ptr, len)
      const spot = path === undefined ? undefined : disk.home(path)
      if (!spot) return path !== undefined && disk.find(path) ? EEXIST : ENOENT
      if (spot.folder.kids.has(spot.name)) return EEXIST
      spot.folder.kids.set(spot.name, { kids: new Map(), at: host.real() })
      return OK
    },
    path_unlink_file: (fd: number, ptr: number, len: number) => remove(fd, ptr, len, false),
    path_remove_directory: (fd: number, ptr: number, len: number) => remove(fd, ptr, len, true),
    path_rename(fd: number, ptr: number, len: number, to: number, toPtr: number, toLen: number) {
      const a = under(fd, ptr, len)
      const b = under(to, toPtr, toLen)
      const from = a === undefined ? undefined : disk.home(a)
      const into = b === undefined ? undefined : disk.home(b)
      const node = from?.folder.kids.get(from.name)
      if (!from || !into || !node) return ENOENT
      from.folder.kids.delete(from.name)
      into.folder.kids.set(into.name, node)
      return OK
    },
  } as Record<string, (...args: never[]) => number>
}
