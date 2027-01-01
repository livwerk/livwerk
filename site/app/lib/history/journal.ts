import { ref } from 'vue'
import type { Frame } from './frames'

interface Note {
  key: string
  id: string
  preview?: string
}

type Batch = { frame?: Frame; note: Note }

function open() {
  return new Promise<IDBDatabase>((resolve, reject) => {
    const req = indexedDB.open('livwerk-history', 1)
    req.onupgradeneeded = () => {
      req.result.createObjectStore('frames', { keyPath: 'id' })
      req.result.createObjectStore('notes', { keyPath: 'key' })
    }
    req.onsuccess = () => resolve(req.result)
    req.onerror = () => reject(req.error)
  })
}

function done(tx: IDBTransaction) {
  return new Promise<void>((resolve, reject) => {
    tx.oncomplete = () => resolve()
    tx.onabort = () => reject(tx.error)
  })
}

export class Journal {
  failed = ref(false)
  saving = ref(false)
  notes = new Map<string, Note>()
  private queue: Batch[] = []
  private db?: IDBDatabase
  private draining?: Promise<boolean>

  async load(): Promise<Frame[]> {
    this.db = await open()
    const tx = this.db.transaction(['frames', 'notes'])
    const frames = tx.objectStore('frames').getAll()
    const notes = tx.objectStore('notes').getAll()
    await done(tx)
    for (const note of notes.result as Note[]) this.notes.set(note.key, note)
    return (frames.result as Frame[]).sort((a, b) => a.depth - b.depth)
  }

  put(note: Note, frame?: Frame) {
    this.notes.set(note.key, note)
    this.queue.push({ note, frame })
    return this.flush()
  }

  private async drain() {
    this.saving.value = true
    try {
      while (this.queue.length) {
        const count = this.queue.length
        const tx = this.db!.transaction(['frames', 'notes'], 'readwrite')
        const completed = done(tx)
        for (const { note, frame } of this.queue) {
          if (frame) tx.objectStore('frames').put(frame)
          tx.objectStore('notes').put(note)
        }
        await completed
        this.queue.splice(0, count)
      }
      this.failed.value = false
      return true
    } catch {
      this.failed.value = true
      return false
    } finally {
      this.saving.value = false
      this.draining = undefined
    }
  }

  flush() {
    if (this.draining) return this.draining
    if (!this.queue.length) return Promise.resolve(!this.failed.value)
    const job = this.drain()
    if (this.saving.value) this.draining = job
    return job
  }
}
