import { check, maxBytes, SceneData, type Input } from './mesh'
import { gltf } from './gltf'
import { obj, stl } from './other'
import { generate } from './generate'

self.onmessage = ({ data }: MessageEvent<Input>) => {
  try {
    check(data.bytes.byteLength > 0 && data.bytes.byteLength <= maxBytes, 'Choose a nonempty mesh up to 16 MiB.')
    const scene = new SceneData(data)
    if (/\.gl(tf|b)$/i.test(data.name)) gltf(scene)
    else if (/\.obj$/i.test(data.name)) obj(scene)
    else if (/\.stl$/i.test(data.name)) stl(scene)
    else throw new Error('Choose a GLB, embedded glTF, OBJ or STL file.')
    const result = generate(scene)
    self.postMessage({ result })
  } catch (e) {
    self.postMessage({ error: e instanceof Error ? e.message.slice(0, 220) : 'Cannot read this mesh.' })
  }
}
