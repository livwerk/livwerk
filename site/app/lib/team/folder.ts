import { cleanPath, isScript, pickEntry, type Project } from '~/lib/project'

type Folder = FileSystemDirectoryHandle & { values(): AsyncIterableIterator<FileSystemHandle> }
type Picker = (options: { mode: 'read' }) => Promise<Folder>
export const picker = () => (window as Window & { showDirectoryPicker?: Picker }).showDirectoryPicker?.bind(window)
export interface Claim { agent: string; file: string; part?: string; expires: number }
export interface Snapshot { project: Project; claims: Claim[]; revision: number }
const accepted = /.(?:m?js|ts|json|toml|lock|csv|txt|svg|obj)$/i
const skip = new Set(['node_modules', 'target', 'out', 'dist', '__MACOSX', 'build', 'coverage'])
const unsafe = new Set(['__proto__', 'constructor', 'prototype'])

async function board(root: Folder) {
  try {
    const d = await root.getDirectoryHandle('.livwerk-team')
    const file = await (await d.getFileHandle('status.json')).getFile()
    if (file.size > 1_000_000) throw new Error('Oversized activity log')
    const data = JSON.parse(await file.text())
    if (!Array.isArray(data.claims) || !Number.isSafeInteger(data.revision)) throw new Error('Invalid local activity log')
    const claims: Claim[] = data.claims.filter((c: Claim) => c && typeof c.agent === 'string' && typeof c.file === 'string' &&
      (!c.part || typeof c.part === 'string') && Number.isFinite(c.expires) && c.expires > Date.now())
    return { claims, revision: Number(data.revision) }
  } catch (e) {
    if (e instanceof DOMException && e.name === 'NotFoundError') return { claims: [], revision: 0 }
    throw e
  }
}

export async function readFolder(root: Folder, current: () => boolean): Promise<Snapshot> {
  const start = await board(root)
  const files: Project['files'] = Object.create(null)
  let count = 0, size = 0
  async function walk(dir: Folder, prefix: string, depth: number) {
    if (depth > 15) throw new Error('Choose a smaller model directory.')
    for await (const handle of dir.values()) {
      if (!current()) throw new DOMException('Stopped', 'AbortError')
      const name = handle.name
      if (name.startsWith('.') || skip.has(name) || unsafe.has(name)) continue
      const path = prefix + name
      if (cleanPath(path) !== path) throw new Error('Unsupported file path: ' + path)
      if (++count > 1500) throw new Error('Choose a model folder, not the whole repository.')
      if (handle.kind === 'directory') await walk(handle as Folder, path + '/', depth + 1)
      else if (accepted.test(name)) {
        const file = await (handle as FileSystemFileHandle).getFile()
        if ((size += file.size) > 20_000_000) throw new Error('Project source exceeds 20 MB.')
        files[path] = await file.text()
      }
    }
  }
  await walk(root, '', 0)
  const entry = pickEntry(Object.keys(files).sort(), files['package.json'])
  if (!entry || !isScript(entry)) throw new Error('No Livwerk entry script found.')
  const end = await board(root)
  if (start.revision !== end.revision) throw new Error('Files changed during the scan. Retrying…')
  return { ...end, project: { name: root.name, files, entry, vars: {}, from: 'local-team' } }
}

export function changed(before: Project, after: Project) {
  return [...new Set([...Object.keys(before.files), ...Object.keys(after.files)])]
    .filter(k => before.files[k] !== after.files[k] || (k === after.entry && before.entry !== after.entry))
}

export function incoming(base: Project, local: Project, disk: Project) {
  const files = { ...local.files }
  const conflicts: string[] = []
  const paths = changed(base, disk)
  for (const path of paths) {
    if (local.files[path] === disk.files[path]) continue
    if (local.files[path] !== base.files[path]) conflicts.push(path)
    else if (Object.hasOwn(disk.files, path)) files[path] = disk.files[path]!
    else delete files[path]
  }
  const entry = disk.entry === base.entry ? local.entry : disk.entry
  if ((local.entry !== base.entry && local.entry !== entry) || !Object.hasOwn(files, entry)) conflicts.push('Entry script')
  return { files, entry, paths, conflicts }
}
