import { Fn, luminance, rtt, uv, vec2, vec4 } from 'three/tsl'
import * as T from 'three/webgpu'
import { AT, type Step } from './steps'

const W = 32, H = 18

export const meter: Step = {
  order: AT.steady + 10,
  make(input, { live, color, keep, sync, later }) {
    if (!live.setting.adapt) { live.gain = 1; return null }
    const small = keep(rtt(Fn(() => {
      const sum = vec4(0).toVar()
      for (let i = 0; i < 4; i++) sum.addAssign(luminance(color.sample(uv().add(vec2(i % 2 - 0.5, (i >> 1) - 0.5).div(vec2(W * 2, H * 2)))).rgb).max(0.001).log2())
      return sum.div(4)
    })() as unknown as T.Node, W, H) as unknown as T.TextureNode & { renderTarget: T.RenderTarget })
    later(small, {})
    let busy = false, count = 0, goal = live.gain
    sync(() => {
      const plan = live.setting.adapt
      if (!plan) return
      live.gain += (goal - live.gain) * (live.cut ? 1 : 0.06)
      if (busy || ++count % 5) return
      busy = true
      live.renderer.readRenderTargetPixelsAsync(small.renderTarget, 0, 0, W, H).then(raw => {
        const data = raw as unknown as Uint16Array | Float32Array, row = data.length / H
        let sum = 0, weight = 0
        for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) {
          const v = data[y * row + x * 4]!, log = data instanceof Uint16Array ? T.DataUtils.fromHalfFloat(v) : v
          const w = Math.exp(-3 * ((x / W - 0.5) ** 2 + (y / H - 0.55) ** 2)) * (log > 1 ? 0.45 : 1)
          sum += log * w
          weight += w
        }
        const mean = 2 ** (sum / weight)
        if (Number.isFinite(mean)) {
          const want = plan.key / mean
          goal = Math.min(plan.high, Math.max(plan.low, want > 2 ? 2 * Math.sqrt(want / 2) : want))
        }
      }, () => {}).finally(() => { busy = false })
    })
    return null
  },
}
