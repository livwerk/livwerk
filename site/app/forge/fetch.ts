export interface Version { version: string; hash: string; wasm: number; threaded?: number; kit: number }

export class DownloadError extends Error {
  constructor(
    readonly file: string,
    why: string,
  ) {
    super(why)
  }
}

const get = async (url: string, options?: RequestInit): Promise<Response> => {
  const file = (url.split('/').pop() as string).split('?')[0] as string
  let answer: Response
  try {
    answer = await fetch(url, options)
  } catch (error) {
    throw new DownloadError(file, error instanceof Error ? error.message : String(error))
  }
  if (!answer.ok) throw new DownloadError(file, `HTTP ${answer.status}`)
  return answer
}

export const sharedMemory = (pages = 512) => new WebAssembly.Memory({ shared: true, initial: pages, maximum: 65536 })

const shareable = () => {
  try {
    return sharedMemory().buffer instanceof SharedArrayBuffer
  } catch {
    return false
  }
}

export interface Engine { threads: number; module: WebAssembly.Module; kit: string; version: Version }

const engines = new Map<string, Promise<Engine>>()

export function download(base: string, progress: (part: number) => void, parallel = true): Promise<Engine> {
  const key = base + parallel, had = engines.get(key)
  if (had) return had
  const own = load(base, progress, parallel)
  engines.set(key, own)
  own.catch(() => engines.delete(key))
  return own
}

async function load(base: string, progress: (part: number) => void, parallel: boolean): Promise<Engine> {
  const version = (await (await get(`${base}version.json`, { cache: 'no-cache' })).json()) as Version
  const kit = new URL(`${base}kit.js?v=${version.hash}`, location.href).href
  void fetch(kit, { priority: 'low' }).catch(() => undefined)
  const cores = navigator.hardwareConcurrency || 1
  const threads = parallel && version.threaded && globalThis.crossOriginIsolated && cores > 1 && shareable() ? Math.min(8, Math.max(2, cores - 1)) : 1
  if (threads > 1) {
    try {
      return { threads, kit, version, module: await compile('forge-threads', version.threaded!) }
    } catch {
      progress(0)
    }
  }
  return { threads: 1, kit, version, module: await compile('forge', version.wasm) }

  async function compile(name: string, length: number) {
    const answer = await get(`${base}${name}.wasm?v=${version.hash}`, { priority: 'low' })
    let got = 0
    const counted = (answer.body as ReadableStream<Uint8Array<ArrayBuffer>>).pipeThrough(
      new TransformStream<Uint8Array<ArrayBuffer>, Uint8Array<ArrayBuffer>>({
        transform(chunk, to) {
          got += chunk.length
          progress(Math.min(1, got / length))
          to.enqueue(chunk)
        },
      }),
    )
    return WebAssembly.compileStreaming(new Response(counted, { headers: { 'content-type': 'application/wasm' } }))
  }
}

export async function declarations(base: string, locale: string): Promise<{ path: string; text: string }[]> {
  for (const own of new Set([locale, locale.split('-')[0] as string, 'en'])) {
    try {
      const answer = await get(`${base}types/${own}/forge.d.ts`)
      if (answer.headers.get('content-type')?.includes('text/html')) continue
      return [{ path: 'file:///node_modules/@types/forge/index.d.ts', text: await answer.text() }]
    } catch (error) {
      if (own === 'en') throw error
    }
  }
  return []
}
