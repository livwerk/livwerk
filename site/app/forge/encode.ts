import { BufferTarget, canEncodeVideo, Mp4OutputFormat, Output, QUALITY_HIGH, VideoSample, VideoSampleSource, WebMOutputFormat } from 'mediabunny'
import type { VideoFrameData } from './protocol'

const port = self as unknown as { postMessage(data: unknown, transfer?: Transferable[]): void }
async function recording({ width, height, fps }: VideoFrameData) {
  const options = { width, height, frameRate: fps, quality: QUALITY_HIGH }
  const mp4 = await canEncodeVideo('avc', options)
  if (!mp4 && !await canEncodeVideo('vp9', options)) throw new Error('Use a browser with H.264 or VP9 video encoding support.')
  const source = new VideoSampleSource({ codec: mp4 ? 'avc' : 'vp9', quality: QUALITY_HIGH })
  const output = new Output({ format: mp4 ? new Mp4OutputFormat() : new WebMOutputFormat(), target: new BufferTarget() })
  output.addVideoTrack(source, { frameRate: fps })
  await output.start()
  let index = 0
  return {
    async add(data: VideoFrameData) {
      if (data.width !== width || data.height !== height || data.fps !== fps) throw new Error('Use the same resolution and frame rate for all shots.')
      const rgb = new Uint8Array(data.rgb)
      const rgba = new Uint8Array(width * height * 4)
      for (let i = 0, j = 0; i < rgb.length; i += 3, j += 4) {
        rgba[j] = rgb[i]!
        rgba[j + 1] = rgb[i + 1]!
        rgba[j + 2] = rgb[i + 2]!
        rgba[j + 3] = 255
      }
      for (let i = 0; i < data.count; i++) {
        const sample = new VideoSample(rgba, { format: 'RGBA', codedWidth: width, codedHeight: height, timestamp: index++ / fps, duration: 1 / fps })
        try {
          await source.add(sample)
        } finally {
          sample.close()
        }
      }
      port.postMessage({ used: rgb.length })
    },
    async finish() {
      await output.finalize()
      const bytes = output.target.buffer
      if (!bytes?.byteLength) throw new Error('Empty video output')
      const ext = mp4 ? 'mp4' : 'webm'
      port.postMessage({ file: { name: 'film.' + ext, type: 'video/' + ext, bytes } }, [bytes])
    },
  }
}

let movie: Awaited<ReturnType<typeof recording>> | undefined
let queue = Promise.resolve()
self.onmessage = ({ data }: MessageEvent<VideoFrameData | null>) => {
  queue = queue.then(async () => {
    if (!data) {
      if (!movie) throw new Error('Add a shot() to your script to render a video.')
      return movie.finish()
    }
    movie ??= await recording(data)
    await movie.add(data)
  }).catch(error => port.postMessage({ error: String(error.message ?? error) }))
}
