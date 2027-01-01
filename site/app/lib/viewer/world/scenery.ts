import * as T from 'three/webgpu'
import { clear } from '../live/air/air'
import type { Live } from '../live/live'
import type { Setting, Triple } from '../live/setting'
import type { World } from './stream'

export function outdoor(world: World): Setting {
  const { start, size } = world.index.file.world, high = Math.max(...world.index.roots.map(r => r.info.box[4]), 1)
  const flip = (p: readonly number[] | undefined, other: Triple): Triple => (p ? [-p[0]!, p[1]!, p[2]!] : other)
  const eye = flip(start?.eye, [0, high * 1.5 + 40, size * 0.6]), look = flip(start?.look, [0, high * 0.3, 0])
  return {
    name: 'world',
    sky: { ...clear, sun: { azimuth: -42, up: 36, power: 5.2, tint: [1, 0.98, 0.95] }, haze: 1.5, clouds: { ...clear.clouds, cover: 0.3 }, fog: { density: 0, base: 0, height: 30, patch: 0.5 } },
    environment: 1,
    sun: { at: [-500, 620, 600], target: [0, 0, 0], color: 0xffedd2, power: 4.3, reach: 28, depth: 700, follow: true, levels: 3, bias: 0.06, normalBias: 1.6 },
    fill: { sky: 0xffffff, ground: 0xffffff, power: 0 },
    bounce: { from: [1, 1, 1], color: 0xffffff, power: 0 },
    lamps: [],
    haze: { color: 0xffffff, density: 0 },
    floor: null,
    turf: null,
    rooms: null,
    mist: { density: 0, reach: 200, power: 1 },
    mirror: { reach: 40, thickness: 0.4, power: 1 },
    optics: { aperture: 0, shutter: 0 },
    occlusion: { radius: 1.6, thickness: 1, amount: 0.8 },
    glow: { power: 0.14, radius: 0.35, from: 1.4 },
    tone: 'filmic',
    exposure: 1,
    adapt: null,
    surfaces: {},
    views: { start: { eye, look, lens: 24 } },
    lens: 24,
    camera: { near: 0.12, far: size * 8, closest: 0.5, farthest: size * 2 },
  }
}

export class Scenery {
  private sea?: T.Mesh<T.CircleGeometry, T.MeshStandardNodeMaterial>
  private way = new T.Vector3()
  private off: () => void

  constructor(private live: Live, private world: World) {
    const level = world.index.file.world.sea
    if (level !== undefined) {
      const mat = new T.MeshStandardNodeMaterial({ color: 0x0e3445, roughness: 0.16, metalness: 0 })
      this.sea = new T.Mesh(new T.CircleGeometry(world.index.file.world.size * 6, 96).rotateX(-Math.PI / 2), mat)
      this.sea.position.y = level
      this.sea.receiveShadow = false
      this.sea.name = 'sea'
      void live.blocks.add('world/sea', this.sea, { box: new T.Box3(), compile: true, batch: false })
    }
    this.off = live.every(() => this.follow(), 45)
  }

  private follow() {
    const { camera } = this.live, way = camera.getWorldDirection(new T.Vector3())
    if (this.sea) this.sea.position.set(Math.round(camera.position.x / 100) * 100, this.sea.position.y, Math.round(camera.position.z / 100) * 100), this.sea.updateMatrixWorld()
    if (way.dot(this.way) > 0.97) return false
    this.way.copy(way)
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
