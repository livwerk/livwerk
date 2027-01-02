import { attribute, cameraPosition, positionGeometry, positionWorld, uniform, varying, vec3, wgsl, wgslFn } from 'three/tsl'
import * as T from 'three/webgpu'
import type { Live } from '../live'
import { behind } from '../veil'
import type { Crag } from './shore'
import code from './spray.wgsl?raw'

const parts = code.trim().split(/\n(?=fn |struct )/), need = parts.slice(0, 4).map(p => wgsl(p))
const place = wgslFn(parts[4]!, need), seen = wgslFn(parts[5]!, need), tone = wgslFn(parts[6]!, need)
const EACH = 56, MOST = 360

export class Spray {
  private mesh: T.Mesh<T.InstancedBufferGeometry, T.NodeMaterial>
  private base = new T.InstancedBufferAttribute(new Float32Array(MOST * EACH * 4), 4)
  private way = new T.InstancedBufferAttribute(new Float32Array(MOST * EACH * 4), 4)

  constructor(live: Live, form = new T.Vector4(1, 1, 1, 0)) {
    const heaven = live.heaven!, g = new T.InstancedBufferGeometry()
    g.setAttribute('position', new T.Float32BufferAttribute([-1, -1, 0, 1, -1, 0, 1, 1, 0, -1, 1, 0], 3))
    g.setIndex([0, 1, 2, 0, 2, 3])
    g.setAttribute('base', this.base)
    g.setAttribute('way', this.way)
    g.instanceCount = 0
    const material = new T.NodeMaterial()
    Object.assign(material, { name: 'spray', transparent: true, depthWrite: false, lights: false, side: T.DoubleSide })
    const base = attribute<'vec4'>('base', 'vec4'), way = attribute<'vec4'>('way', 'vec4'), shape = uniform(form), corner = positionGeometry.xy
    const light = vec3(heaven.beam as unknown as T.Node<'vec3'>).mul(0.14).add(heaven.even.mul(0.75))
    const given = { time: live.clock, form: shape }, away = positionWorld.sub(cameraPosition).length()
    material.positionNode = place({ ...given, base, way, k: way.w, corner, eye: cameraPosition }) as unknown as T.Node<'vec3'>
    material.colorNode = tone({ seen: varying(seen({ ...given, base, way, k: way.w }) as unknown as T.Node<'vec4'>), corner: varying(corner), light, gap: behind(live).sub(away), near: away }) as unknown as T.Node<'vec4'>
    this.mesh = new T.Mesh(g, material)
    Object.assign(this.mesh, { name: 'spray', frustumCulled: false, raycast: () => {} })
    live.veil(this.mesh)
  }

  set(crags: Crag[]) {
    const list = crags.slice(0, MOST)
    list.forEach((c, i) => {
      for (let k = 0; k < EACH; k++) {
        this.base.setXYZW(i * EACH + k, c.x, c.y, c.z, c.steep)
        this.way.setXYZW(i * EACH + k, c.outX, c.outZ, c.drop ?? 0, k + 1)
      }
    })
    this.base.needsUpdate = this.way.needsUpdate = true
    this.mesh.geometry.instanceCount = list.length * EACH
  }

  dispose() {
    this.mesh.removeFromParent()
    this.mesh.geometry.dispose()
    this.mesh.material.dispose()
  }
}
