import type { VideoFrameData } from './protocol'
import type { RenderFile } from './types'

export class Movie {
  private readonly encoder = new Worker(new URL('./encode.ts', import.meta.url), { type: 'module' })
  private pending = 0
  private readonly output: Promise<RenderFile>
  private reject!: (err: Error) => void

  constructor(failed: (err: Error) => void) {
    this.output = new Promise((resolve, reject) => {
      this.reject = reject
      this.encoder.onmessage = ({ data }) => {
        if (data.error) reject(new Error(data.error))
        else if (data.file) resolve(data.file)
        else this.pending -= data.used
      }
      this.encoder.onerror = event => {
        event.preventDefault()
        reject(new Error(event.message || 'Video encoder failed'))
      }
    })
    void this.output.catch(failed)
  }

  add(data: VideoFrameData) {
    this.pending += data.rgb.byteLength
    if (this.pending > 192 * 1024 * 1024) {
      this.reject(new Error('The video encoder cannot keep up. Try a lower resolution.'))
      return
    }
    this.encoder.postMessage(data, [data.rgb])
  }

  finish() {
    this.encoder.postMessage(null)
    return this.output
  }

  close() {
    this.encoder.terminate()
    this.reject(new Error('Video encoding stopped'))
  }
}
