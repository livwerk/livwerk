import * as T from 'three/webgpu'
import type { Live } from '../live/live'
import type { Setting, Triple } from '../live/setting'
import type { World } from './stream'

const REACH = 190, FROM: Triple = [-0.5, 0.62, 0.6]

export function outdoor(world: World): Setting {
  const { start, size } = world.index.file.world, high = Math.max(...world.index.roots.map(r => r.info.box[4]), 1)
  const flip = (p: readonly number[] | undefined, other: Triple): Triple => (p ? [-p[0]!, p[1]!, p[2]!] : other)
  const eye = flip(start?.eye, [0, high * 1.5 + 40, size * 0.6]), look = flip(start?.look, [0, high * 0.3, 0])
  return {
    name: 'world',
    sky: { kind: 'gradient', low: 0xdbe7f6, high: 0x3f7fd0, ground: 0x8296a8 },
    environment: 0.5,
    sun: { at: FROM.map(v => v * 900) as Triple, target: [0, 0, 0], color: 0xffedd2, power: 4.3, reach: REACH, depth: 2200, soft: 2, bias: -0.0002, normalBias: 0.25 },
    fill: { sky: 0xdce9ff, ground: 0x8d8a6e, power: 0.8 },
    bounce: { from: [1, 1, 1], color: 0xffffff, power: 0 },
    lamps: [],
    haze: { color: 0xc5d8ee, density: 0.42 / size },
    floor: null,
    occlusion: { radius: 1.6, thickness: 1, amount: 0.8 },
    glow: { power: 0.1, radius: 0.35, from: 1.5 },
    tone: 'filmic',
    exposure: 1,
    surfaces: {},
    views: { start: { eye, look, lens: 24 } },
    lens: 24,
    camera: { near: 0.12, far: size * 8, closest: 0.5, farthest: size * 2 },
  }
}

export class Scenery {
  private sea?: T.Mesh<T.CircleGeometry, T.MeshStandardNodeMaterial>
  private at = new T.Vector3(NaN)
  private off: () => void

  constructor(private live: Live, private world: World) {
    const level = world.index.file.world.sea
    if (level !== undefined) {
      const mat = new T.MeshStandardNodeMaterial({ color: 0x0e3445, roughness: 0.16, metalness: 0 })
      this.sea = new T.Mesh(new T.CircleGeometry(world.index.file.world.size * 6, 96).rotateX(-Math.PI / 2), mat)
      this.sea.position.y = level
      this.sea.receiveShadow = false
      this.sea.name = 'sea'
      void live.blocks.add('world/sea', this.sea, { box: new T.Box3(), compile: true })
    }
    this.off = live.every(() => this.follow(), 45)
  }

  private follow() {
    const { camera, sun } = this.live, way = camera.getWorldDirection(new T.Vector3()), texel = REACH * 2 / 4096 * 64
    const ground = Math.min(camera.position.y, 400)
    const mid = camera.position.clone().addScaledVector(way.setY(0).normalize(), REACH * 0.55)
    mid.y = camera.position.y - Math.min(ground, 60)
    for (const k of ['x', 'y', 'z'] as const) mid[k] = Math.round(mid[k] / texel / 4) * texel * 4
    if (this.sea) this.sea.position.set(Math.round(camera.position.x / 100) * 100, this.sea.position.y, Math.round(camera.position.z / 100) * 100), this.sea.updateMatrixWorld()
    if (mid.equals(this.at)) return false
    this.at.copy(mid)
    sun.target.position.copy(mid)
    sun.position.copy(mid).add(new T.Vector3(...FROM).multiplyScalar(900))
    sun.updateMatrixWorld()
    sun.target.updateMatrixWorld()
    this.live.shade()
    return true
  }

  dispose() {
    this.off()
    if (!this.sea) return
    this.live.blocks.remove('world/sea')
    this.sea.geometry.dispose()
    this.sea.material.dispose()
  }
}
