const DB = 'site-playground'
const TABLE = 'keep'

let opened: Promise<IDBDatabase> | undefined

function base() {
  opened ??= new Promise((yes, no) => {
    const ask = indexedDB.open(DB, 1)
    ask.onupgradeneeded = () => ask.result.createObjectStore(TABLE)
    ask.onsuccess = () => yes(ask.result)
    ask.onerror = () => no(ask.error)
  })
  return opened
}

async function use<T>(mode: IDBTransactionMode, run: (s: IDBObjectStore) => IDBRequest<T>) {
  const db = await base()
  return new Promise<T>((yes, no) => {
    const ask = run(db.transaction(TABLE, mode).objectStore(TABLE))
    ask.onsuccess = () => yes(ask.result)
    ask.onerror = () => no(ask.error)
  })
}

export const vault = {
  get: <T>(key: string) => use<T | undefined>('readonly', (s) => s.get(key)).catch(() => undefined),
  set: (key: string, value: unknown) => use('readwrite', (s) => s.put(value, key)).then(() => true, () => false),
}
