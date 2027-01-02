export class Pool {
  failed: (why: string) => void = () => undefined
  private members: Worker[] = []

  constructor(private readonly module: WebAssembly.Module, private readonly memory: WebAssembly.Memory, private readonly cache: ArrayBufferLike | undefined, private readonly width: number) {}

  run(message: { id: number; arg: number }) {
    if (!this.members.length) for (let i = 0; i < this.width; i++) this.members.push(this.member())
    this.members[(message.id - 3) % this.width]!.postMessage(message)
  }

  close() {
    for (const member of this.members) member.terminate()
    this.members = []
  }

  private member() {
    const worker = new Worker(new URL('./thread.ts', import.meta.url), { type: 'module' })
    worker.onerror = (event) => {
      event.preventDefault()
      this.failed(event.message)
    }
    worker.postMessage({ module: this.module, memory: this.memory, cache: this.cache })
    return worker
  }
}
