import * as T from 'three/webgpu'
import { mix, screenUV, smoothstep, uniform, vec4 } from 'three/tsl'
import type { Air } from './air/air'
import { Heaven } from './air/heaven'
import { gradient, studio } from '../studio'
import type { Sky } from './setting'

export class Dome {
  private texture?: T.Texture
  private top = uniform(new T.Color())
  private low = uniform(new T.Color())
  private size: [number, number]
  heaven?: Heaven

  constructor(private scene: T.Scene, private device: GPUDevice, size: [number, number], private bolt: T.Node<'float'>) {
    this.size = size
  }

  backdrop() {
    return mix(this.top, this.low, smoothstep(0, 1, screenUV.y)) as unknown as T.Node<'vec3'>
  }

  set(sky: Sky, size = this.size) {
    const same = this.heaven && sky.kind === 'air' && size[0] === this.size[0]
    const resized = !!this.heaven && sky.kind === 'air'
    this.size = size
    if (same) return this.heaven!.set(sky as Air)
    this.clear()
    if (sky.kind === 'air') {
      this.heaven = new Heaven(this.device, sky, size, this.bolt)
      if (resized) this.heaven.fill()
      this.scene.add(this.heaven.mesh)
      this.scene.environment = this.heaven.gpu.env
      this.scene.fogNode = this.heaven.haze()
      return
    }
    this.texture = sky.kind === 'studio' ? studio(sky.dark) : gradient(sky)
    this.scene.environment = this.texture
    if (sky.kind === 'studio') {
      this.top.value.set(sky.top)
      this.low.value.set(sky.low)
      this.scene.backgroundNode = vec4(this.backdrop(), 1)
    } else this.scene.background = this.texture
  }

  private clear() {
    this.scene.background = null
    this.scene.backgroundNode = null
    this.scene.fogNode = null
    this.texture?.dispose()
    this.texture = undefined
    this.heaven?.dispose()
    this.heaven = undefined
  }

  dispose() {
    this.clear()
  }
}
