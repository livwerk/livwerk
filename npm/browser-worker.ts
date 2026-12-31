import { generate } from './model'

self.onmessage = async ({ data }) => {
  try {
    const response = await fetch(new URL('./model.wasm', import.meta.url))
    if (!response.ok) throw new Error('Livwerk kernel HTTP ' + response.status)
    const model = await generate(data, new Uint8Array(await response.arrayBuffer()))
    self.postMessage(model, { transfer: [model.glb.buffer] })
  } catch (error) {
    self.postMessage({ error: error instanceof Error ? error.message : String(error) })
  }
}
