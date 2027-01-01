import { type Coarse, type Shape, coarsen } from './lods'

self.onmessage = async (e: MessageEvent<{ id: number; shape: Shape }>) => {
  const { id, shape } = e.data
  let made: Coarse | null = null
  try { made = await coarsen(shape) } catch {}
  self.postMessage({ id, made })
}
