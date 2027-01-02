import { Cache } from './cache'
import { Kernel } from './kernel'

let kernel: Kernel
self.onmessage = ({ data }: MessageEvent<{ module: WebAssembly.Module; memory: WebAssembly.Memory; cache?: ArrayBufferLike } | { id: number; arg: number }>) => {
  if ('module' in data) {
    kernel = new Kernel(data.module, {
      cache: data.cache && new Cache(data.cache),
      scripts: () => { throw new Error('Model scripts run on the primary worker') },
      fault: String,
      print: () => {},
    }, data.memory, true)
  } else {
    kernel.thread(data.id, data.arg)
  }
}
