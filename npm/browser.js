import { request, listen } from './shared.js'
export { version } from './shared.js'

export async function run(input) {
  const payload = request(input)
  const worker = new Worker(new URL('./dist/browser-worker.js', import.meta.url), { type: 'module' })
  try {
    return await listen(payload, (receive, fail) => {
      worker.onmessage = event => receive(event.data)
      worker.onerror = event => fail(event.message || 'Livwerk worker unavailable')
      worker.postMessage(payload)
    })
  } finally { worker.terminate() }
}
