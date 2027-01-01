import { bundle } from './bundle'
import { key, type Release } from './card'

const sources = import.meta.glob<string>([
  '../../../examples/tide-lamp/*.livwerk.js',
  '../../../examples/platform-shelter/packages/tideline/*.livwerk.js',
], { query: '?raw', import: 'default', eager: true })

export function samples() {
  const files = Object.fromEntries(Object.entries(sources).map(([p, code]) => [p.split('/').pop()!, code]))
  return ['bench', 'lamp', 'moon-dial'].map(id => {
    const entry = id + '.livwerk.js'
    return bundle({ entry, files }, entry, '@starter/' + id, '1.0.0', 'UNLICENSED')
  })
}

const table = 'approved'
export function storage() {
  const opened = new Promise<IDBDatabase>((resolve, reject) => {
    const request = indexedDB.open('livwerk-market', 1)
    request.onupgradeneeded = () => request.result.createObjectStore(table)
    request.onsuccess = () => resolve(request.result)
    request.onerror = () => reject(request.error)
  })
  async function request<T>(mode: IDBTransactionMode, job: (s: IDBObjectStore) => IDBRequest<T>) {
    const db = await opened
    return new Promise<T>((resolve, reject) => {
      const tx = db.transaction(table, mode)
      const result = job(tx.objectStore(table))
      tx.oncomplete = () => resolve(result.result)
      tx.onabort = () => reject(tx.error ?? new Error('Library write failed.'))
    })
  }
  return {
    list: () => request<Release[]>('readonly', s => s.getAll()),
    add: (r: Release) => request('readwrite', s => s.add(r, key(r))),
    close: () => opened.then(db => db.close(), () => {}),
  }
}
