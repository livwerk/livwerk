import { Kernel } from './kernel'

let kernel: Kernel
self.onmessage = ({ data }: MessageEvent<{ module: WebAssembly.Module; memory: WebAssembly.Memory } | { id: number; arg: number }>) => {
  if ('module' in data) {
    kernel = new Kernel(data.module, {
      scripts: () => { throw new Error('Model scripts run on the primary worker') },
      fault: String,
      print: () => {},
    }, null, data.memory, true)
  } else {
    try {
      kernel.thread(data.id, data.arg)
    } catch (error) {
      console.error('Forge thread', (error as Error)?.stack ?? error)
      throw error
    }
  }
}
