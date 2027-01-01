import * as THREE from 'three'
import type { GLTF } from 'three/examples/jsm/loaders/GLTFLoader.js'
import type { Model } from './model'

export interface Tint {
  mats: (THREE.MeshStandardMaterial | THREE.Light)[]
  prop: 'color' | 'rough' | 'metal' | 'glow' | 'power'
  track: THREE.Interpolant
}

const PROPS: Record<string, Tint['prop']> = {
  'pbrMetallicRoughness/baseColorFactor': 'color',
  'pbrMetallicRoughness/roughnessFactor': 'rough',
  'pbrMetallicRoughness/metallicFactor': 'metal',
  emissiveFactor: 'glow',
}

type Channel = { sampler: number; target: { extensions?: { KHR_animation_pointer?: { pointer: string } } } }

export async function readTints(gltf: GLTF): Promise<Tint[]> {
  const { parser } = gltf
  const clip = parser.json.animations?.[0] as { channels: Channel[]; samplers: { input: number; output: number }[] } | undefined
  const out: Tint[] = []
  for (const c of clip?.channels ?? []) {
    const [, kind, index, ...rest] = c.target.extensions?.KHR_animation_pointer?.pointer.replace('extensions/KHR_lights_punctual/', '').split('/') ?? []
    const prop = kind === 'lights' ? (rest[0] === 'color' ? 'color' : 'power') : PROPS[rest.join('/')]
    const sampler = clip!.samplers[c.sampler]
    if (!prop || !sampler) continue
    const mats = new Set<THREE.MeshStandardMaterial | THREE.Light>()
    gltf.scene.traverse((o) => {
      const node = parser.associations.get(o)?.nodes
      if (kind === 'lights') {
        if (o instanceof THREE.Light && node !== undefined && parser.json.nodes[node]?.extensions?.KHR_lights_punctual?.light === Number(index)) mats.add(o)
      } else if (o instanceof THREE.Mesh) for (const m of [o.material].flat()) if (parser.associations.get(m)?.materials === Number(index)) mats.add(m)
    })
    const [times, values] = await Promise.all([sampler.input, sampler.output].map(i => parser.getDependency('accessor', i) as Promise<THREE.BufferAttribute>))
    out.push({ mats: [...mats], prop, track: new THREE.LinearInterpolant(times!.array, values!.array, values!.itemSize) })
  }
  return out
}

export class Player {
  private mixer: THREE.AnimationMixer
  private action: THREE.AnimationAction
  readonly secs: number

  constructor(private model: Model, phase = 0) {
    this.mixer = new THREE.AnimationMixer(model.root)
    this.action = this.mixer.clipAction(model.clips[0]!)
    this.secs = model.clips[0]!.duration
    this.action.play()
    this.seek(phase * this.secs)
  }

  get time() {
    return this.action.time
  }

  seek(time: number) {
    this.mixer.setTime(Math.min(Math.max(time, 0), this.secs * (1 - 1e-6)))
    this.paint()
    this.model.root.updateMatrixWorld(true)
  }

  step(dt: number) {
    this.mixer.update(dt)
    this.paint()
  }

  stop() {
    this.mixer.stopAllAction()
  }

  private paint() {
    for (const { mats, prop, track } of this.model.tints ?? []) {
      const v = track.evaluate(this.time) as ArrayLike<number>
      for (const m of mats) {
        if (prop === 'color') m.color.setRGB(v[0]!, v[1]!, v[2]!)
        else if (m instanceof THREE.Light) m.intensity = v[0]!
        else if (prop === 'glow') m.emissive.setRGB(v[0]!, v[1]!, v[2]!)
        else if (prop === 'rough') m.roughness = v[0]!
        else m.metalness = v[0]!
      }
    }
  }
}
