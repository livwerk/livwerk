export interface Version { version: string; hash: string; wasm: number; kit: number }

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

export async function download(base: string, progress: (part: number) => void): Promise<{ module: WebAssembly.Module; kit: string; version: Version }> {
  const version = (await (await get(`${base}version.json`, { cache: 'no-cache' })).json()) as Version
  const kit = new URL(`${base}kit.js?v=${version.hash}`, location.href).href
  void fetch(kit).catch(() => undefined)
  const answer = await get(`${base}forge.wasm?v=${version.hash}`)
  let got = 0
  const counted = (answer.body as ReadableStream<Uint8Array<ArrayBuffer>>).pipeThrough(
    new TransformStream<Uint8Array<ArrayBuffer>, Uint8Array<ArrayBuffer>>({
      transform(chunk, to) {
        got += chunk.length
        progress(Math.min(1, got / version.wasm))
        to.enqueue(chunk)
      },
    }),
  )
  const module = await WebAssembly.compileStreaming(new Response(counted, { headers: { 'content-type': 'application/wasm' } }))
  return { module, kit, version }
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
