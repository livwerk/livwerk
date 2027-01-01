import { computed, onBeforeUnmount, ref, shallowRef } from 'vue'
import { picker } from '~/lib/team/folder'
import { packZip, save } from '~/lib/zip'
import type { Project } from '~/lib/project'
import { message, registry, unpack } from './bundle'
import { check, key, type Release } from './card'

export type Offer = { release: Release; from: string }
type Directory = Awaited<ReturnType<NonNullable<ReturnType<typeof picker>>>> & {
  requestPermission?(options: { mode: 'readwrite' }): Promise<PermissionState>
}
const filename = (r: Release) => r.name.replace(/^@/, '').replace('/', '-') + '-' + r.version
const limit = 8_388_608
const suffix = '.livwerk.source.json'
export function asProject(r: Release): Project {
  const pkg = { name: r.name, version: r.version, license: r.license, private: true, exports: './' + r.entry, livwerk: { entry: './' + r.entry } }
  return { name: r.title, entry: r.entry, vars: {}, files: { ...r.files, 'package.json': JSON.stringify(pkg, null, 2) }, from: 'market:' + key(r) }
}
export function download(r: Release, zip: boolean) {
  if (zip) save(filename(r) + '.zip', packZip(asProject(r)) as BlobPart, 'application/zip')
  else {
    const text = registry(r)
    check(new Blob([text]).size <= limit, 'File exceeds 8 MiB. Use source ZIP instead.')
    save(filename(r) + suffix, text, 'application/json')
  }
}

async function read(list: File[], origin: string) {
  const items: Offer[] = [], errors: string[] = []
  check(list.length <= 64 && list.reduce((n, f) => n + f.size, 0) <= 24_000_000, 'Choose up to 64 packages (24 MB).')
  for (const file of list) {
    try {
      check(file.size <= limit, 'File exceeds 8 MiB.')
      const incoming = unpack(await file.text())
      items.push(...incoming.items.map(release => ({ release, from: origin + file.name })))
      errors.push(...incoming.errors.map(why => file.name + ': ' + why))
    } catch (e) { errors.push(file.name + ': ' + message(e)) }
    check(items.length + errors.length <= 256, 'Too many package entries.')
  }
  return { items, errors: errors.slice(0, 5).join(' · ') }
}

export function exchange() {
  const supported = typeof window !== 'undefined' && !!picker()
  const folder = shallowRef<Directory>()
  const local = shallowRef<Offer[]>([]), disk = shallowRef<Offer[]>([])
  const fileError = ref(''), folderError = ref(''), busy = ref(false)
  const offers = computed(() => [...local.value, ...disk.value])
  let timer: ReturnType<typeof setTimeout> | undefined, stamp = '', batch = 0, closed = false
  function clear() {
    batch++
    local.value = []
    fileError.value = ''
  }
  async function open(files: File[]) {
    clear()
    const current = batch
    try {
      const result = await read(files, '')
      if (batch !== current) return
      local.value = result.items
      fileError.value = result.errors
    } catch (e) { if (batch === current) fileError.value = message(e) }
  }
  function disconnect() {
    clearTimeout(timer)
    folder.value = undefined
    disk.value = []
    stamp = folderError.value = ''
    busy.value = false
  }
  async function scan(force = false) {
    const dir = folder.value
    if (!dir || busy.value) return
    clearTimeout(timer)
    busy.value = true
    try {
      const list: File[] = []
      let count = 0
      for await (const h of dir.values()) {
        if (folder.value !== dir) return
        check(++count <= 1000 && list.length <= 64, 'Choose a smaller exchange folder.')
        if (h.kind !== 'file' || !/(?:\.source|^registry|^livwerk\.source)\.json$/i.test(h.name)) continue
        list.push(await (h as FileSystemFileHandle).getFile())
      }
      list.sort((a, b) => a.name.localeCompare(b.name))
      const next = JSON.stringify(list.map(f => [f.name, f.size, f.lastModified]))
      if (next === stamp && !force) return
      const result = await read(list, dir.name + '/')
      if (folder.value !== dir) return
      disk.value = result.items
      folderError.value = result.errors
      stamp = next
    } catch (e) {
      if (folder.value === dir) {
        disk.value = []
        stamp = ''
        folderError.value = message(e)
      }
    } finally {
      if (folder.value === dir) {
        busy.value = false
        timer = setTimeout(() => scan(), document.hidden ? 12000 : 2500)
      }
    }
  }
  async function choose() {
    try {
      const dir = await picker()?.({ mode: 'read' })
      if (!dir || closed) return
      disconnect()
      folder.value = dir
      await scan()
    } catch (e) { if (!(e instanceof DOMException && e.name === 'AbortError')) folderError.value = message(e) }
  }
  async function share(r: Release) {
    const dir = folder.value
    check(dir, 'Choose an exchange folder first.')
    check(await dir.requestPermission?.({ mode: 'readwrite' }) === 'granted', 'Write access denied. Use Download instead.')
    const text = registry(r)
    check(new Blob([text]).size <= limit, 'File exceeds 8 MiB.')
    const name = filename(r) + '-' + crypto.randomUUID() + suffix
    check(folder.value === dir, 'Folder changed.')
    const handle = await dir.getFileHandle(name, { create: true })
    check(!(await handle.getFile()).size, 'File exists.')
    const stream = await handle.createWritable()
    try {
      await stream.write(text)
      await stream.close()
    } catch (e) { await stream.abort().catch(() => {}); throw e }
    void scan(true)
  }
  onBeforeUnmount(() => { closed = true; clear(); disconnect() })
  return { folder, supported, local, offers, busy, fileError, folderError, share, clear, choose, disconnect, open, scan }
}
