import { cameraPosition, perspectiveDepthToViewZ, positionWorld, sampler, screenUV, texture3D, uniform, vec4, viewportDepthTexture, cameraNear, cameraFar, wgsl, wgslFn } from 'three/tsl'
import * as T from 'three/webgpu'
import { drift } from './air/air'
import type { Live } from './live'
import code from './plume.wgsl?raw'
import { grain } from './shadow'

const [density, march] = code.trim().split(/\n(?=fn )/) as [string, string]
const run = wgslFn(march, [wgsl(density)])

export interface PlumeOptions { at: [number, number, number]; height: number; width?: number; color?: number; thick?: number; speed?: number }

export class Plume {
  readonly mesh: T.Mesh<T.BoxGeometry, T.NodeMaterial>
  private form = uniform(new T.Vector4())
  private time = uniform(0)
  private stop: () => void

  constructor(live: Live, o: PlumeOptions) {
    const { heaven } = live, tall = o.height, wide = tall * 1.1, low = new T.Vector3(o.at[0] - wide / 2, o.at[1], o.at[2] - wide / 2)
    if (!heaven) throw new Error('Smoke needs a sky of kind air')
    const material = new T.NodeMaterial()
    Object.assign(material, { name: 'smoke', transparent: true, depthWrite: false, depthTest: false, side: T.BackSide, fog: false, lights: false })
    const noise = heaven.gpu.noise, eye = cameraPosition
    const copy = viewportDepthTexture as unknown as (uv: T.Node, level: null, into: T.DepthTexture) => T.TextureNode
    const d = copy(screenUV, null, new T.DepthTexture(1, 1, T.FloatType)).r, z = perspectiveDepthToViewZ(d.max(1e-7) as unknown as T.Node<'float'>, cameraNear, cameraFar).negate()
    const v = positionWorld.sub(eye), ahead = v.normalize().dot(uniform(new T.Vector3()).onRenderUpdate((_, self) => live.camera.getWorldDirection(self.value)))
    const made = run({
      eye, spot: positionWorld, depth: z.div(ahead), jitter: grain(), time: this.time, low: uniform(low), size: uniform(new T.Vector3(wide, tall, wide)),
      noise: texture3D(noise as T.Data3DTexture), samp: sampler(texture3D(noise as T.Data3DTexture)), form: this.form, sun: heaven.toward, beam: heaven.beam,
      sky: heaven.look(uniform(new T.Vector3(0, 1, 0)) as unknown as T.Node<'vec3'>), tint: uniform(new T.Color(o.color ?? 0xd8d8d6)), thick: uniform((o.thick ?? 1) * 9 / tall),
    }) as unknown as T.Node<'vec4'>
    material.colorNode = vec4(made)
    this.mesh = new T.Mesh(new T.BoxGeometry(wide, tall, wide), material)
    this.mesh.position.copy(low).add(new T.Vector3(wide, tall, wide).multiplyScalar(0.5))
    Object.assign(this.mesh, { name: 'smoke', renderOrder: 20, raycast: () => {} })
    live.scene.add(this.mesh)
    this.stop = live.every(dt => {
      if (!live.playing) return false
      this.time.value += dt * (o.speed ?? 1)
      const sky = live.setting.sky, [x, y] = sky.kind === 'air' ? drift(sky.wind) : [0, 0]
      this.form.value.set((o.width ?? tall * 0.08) / wide, 0, T.MathUtils.clamp(x * 0.03, -0.3, 0.3), T.MathUtils.clamp(y * 0.03, -0.3, 0.3))
      return true
    }, 75)
  }

  dispose() {
    this.stop()
    this.mesh.removeFromParent()
    this.mesh.geometry.dispose()
    this.mesh.material.dispose()
  }
}
