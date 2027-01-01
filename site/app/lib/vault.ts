import type { Project } from './project'

export interface SavedProject {
  id: string
  project: Project
  origin: string
  at: number
}

export function summary({ id, project, at }: SavedProject) {
  return { id, name: project.name, count: Object.keys(project.files).length, at }
}

export type ProjectInfo = ReturnType<typeof summary>

export const projectId = () => Array.from(crypto.getRandomValues(new Uint32Array(4)), n => n.toString(16).padStart(8, '0')).join('')

const TABLE = 'keep'
let opened: Promise<IDBDatabase> | undefined

function base() {
  opened ??= new Promise<IDBDatabase>((resolve, reject) => {
    const ask = indexedDB.open('site-playground', 1)
    ask.onupgradeneeded = () => ask.result.createObjectStore(TABLE)
    ask.onsuccess = () => {
      const db = ask.result
      db.onversionchange = () => { db.close(); opened = undefined }
      db.onclose = () => { opened = undefined }
      resolve(db)
    }
    ask.onerror = () => reject(ask.error)
  }).catch(error => { opened = undefined; throw error })
  return opened
}

async function use<T>(mode: IDBTransactionMode, run: (s: IDBObjectStore) => () => T) {
  const db = await base()
  return new Promise<T>((resolve, reject) => {
    const tx = db.transaction(TABLE, mode)
    tx.onabort = () => reject(tx.error)
    try {
      const result = run(tx.objectStore(TABLE))
      tx.oncomplete = () => resolve(result())
    } catch (error) {
      tx.abort()
      reject(error)
    }
  })
}

function put(s: IDBObjectStore, saved: SavedProject) {
  s.put(saved, 'project:' + saved.id)
  s.put(summary(saved), 'info:' + saved.id)
}

function restore() {
  return use('readwrite', s => {
    let active: SavedProject | undefined
    const last = s.get('active')
    last.onsuccess = () => {
      if (last.result) {
        const item = s.get('project:' + last.result)
        item.onsuccess = () => { active = item.result }
        return
      }
      const current = s.get('current')
      const origin = s.get('origin')
      const shelf = s.get('shelf')
      shelf.onsuccess = () => {
        for (const { at, ...project } of shelf.result ?? []) {
          put(s, { id: projectId(), at, project, origin: '' })
        }
        const project = current.result
        if (project?.files && Object.hasOwn(project.files, project.entry)) {
          active = { id: projectId(), at: Date.now(), project, origin: origin.result ?? '' }
          put(s, active)
          s.put(active.id, 'active')
        }
        for (const key of ['current', 'origin', 'shelf']) s.delete(key)
      }
    }
    return () => active
  })
}

export const vault = {
  restore,
  list: () => use('readonly', s => {
    const rows = s.getAll(IDBKeyRange.bound('info:', 'info:\uffff'))
    return () => rows.result as ProjectInfo[]
  }),
  read: (id: string) => use('readonly', s => {
    const item = s.get('project:' + id)
    return () => item.result as SavedProject | undefined
  }),
  save: (item: SavedProject, active: boolean) => use('readwrite', s => {
    put(s, item)
    if (active) s.put(item.id, 'active')
    return () => true
  }),
  remove: (id: string) => use('readwrite', s => {
    s.delete('project:' + id)
    s.delete('info:' + id)
    return () => true
  }),
}
