import { attribute, cameraWorldMatrix, positionGeometry, uniform, varying, vec3, wgsl, wgslFn } from 'three/tsl'
import * as T from 'three/webgpu'
import type { Live } from '../live'
import type { Crag } from './shore'
import code from './spray.wgsl?raw'

const parts = code.trim().split(/\n(?=fn )/), need = parts.slice(0, 3).map(p => wgsl(p))
const place = wgslFn(parts[3]!, need), tone = wgslFn(parts[4]!, need)
const EACH = 34, MOST = 360

export class Spray {
  private mesh: T.Mesh<T.InstancedBufferGeometry, T.NodeMaterial>
  private base = new T.InstancedBufferAttribute(new Float32Array(MOST * EACH * 4), 4)
  private way = new T.InstancedBufferAttribute(new Float32Array(MOST * EACH * 4), 4)

  constructor(live: Live, form: T.Vector4) {
    const heaven = live.heaven!, g = new T.InstancedBufferGeometry()
    g.setAttribute('position', new T.Float32BufferAttribute([-1, -1, 0, 1, -1, 0, 1, 1, 0, -1, 1, 0], 3))
    g.setIndex([0, 1, 2, 0, 2, 3])
    g.setAttribute('base', this.base)
    g.setAttribute('way', this.way)
    g.instanceCount = 0
    const material = new T.NodeMaterial()
    Object.assign(material, { name: 'spray', transparent: true, depthWrite: false, lights: false, side: T.DoubleSide })
    const base = attribute<'vec4'>('base', 'vec4'), way = attribute<'vec4'>('way', 'vec4'), shape = uniform(form), corner = positionGeometry.xy
    const light = vec3(heaven.beam as unknown as T.Node<'vec3'>).mul(0.34).add((heaven.look(uniform(new T.Vector3(0, 1, 0)) as unknown as T.Node<'vec3'>) as T.Node<'vec3'>).mul(1.7))
    material.positionNode = place({ base, way, k: way.w, corner, time: live.clock, form: shape, right: cameraWorldMatrix.mul(uniform(new T.Vector4(1, 0, 0, 0))).xyz, up: cameraWorldMatrix.mul(uniform(new T.Vector4(0, 1, 0, 0))).xyz }) as unknown as T.Node<'vec3'>
    material.colorNode = tone({ base: varying(base), k: varying(way.w), corner: varying(corner), time: live.clock, form: shape, light }) as unknown as T.Node<'vec4'>
    this.mesh = new T.Mesh(g, material)
    Object.assign(this.mesh, { name: 'spray', frustumCulled: false, renderOrder: 12, raycast: () => {} })
    live.scene.add(this.mesh)
  }

  set(crags: Crag[]) {
    const list = crags.slice(0, MOST)
    list.forEach((c, i) => {
      for (let k = 0; k < EACH; k++) {
        this.base.setXYZW(i * EACH + k, c.x, c.y, c.z, c.steep)
        this.way.setXYZW(i * EACH + k, c.outX, c.outZ, 0, k + 1)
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
