import type { WorldFile, WorldIndex } from './format'

export interface Source {
  index(signal?: AbortSignal): Promise<WorldFile>
  read(name: string, signal?: AbortSignal): Promise<ArrayBuffer>
  attach?(index: WorldIndex): void
  renew?: (key: string) => Promise<void>
  rank?: (key: string) => number
  dispose?(): void
}

export class FileSource implements Source {
  private base: string

  constructor(index: string) {
    this.base = new URL('.', new URL(index, location.href)).href
  }

  private async get(name: string, signal?: AbortSignal, cache: RequestCache = 'default') {
    const got = await fetch(this.base + name, { signal, cache })
    if (!got.ok) throw new Error(name + ': HTTP ' + got.status)
    return got
  }

  private opening?: Promise<WorldFile>

  index(signal?: AbortSignal) {
    return this.opening ??= this.get('world.json', signal, 'no-cache').then(r => r.json() as Promise<WorldFile>)
  }

  async read(name: string, signal?: AbortSignal) {
    return (await this.get(name, signal)).arrayBuffer()
  }
}
