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
    kernel.thread(data.id, data.arg)
  }
}
