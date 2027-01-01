import * as T from 'three/webgpu'
import { Fn, attribute, int, instanceIndex, ivec2, mat4, mix, mrt, normalLocal, positionGeometry, storage, textureLoad, transformNormalToView, uniform, vec4 } from 'three/tsl'
import { type Made, coarse } from './batch/coarse'
import type { Live } from './live'

type Mat = T.Node<'mat4'>
export interface Member { matrix: T.Matrix4; phase?: number; speed?: number }

interface Skin { texture: T.DataTexture; frames: number; secs: number }

function bake(mesh: T.SkinnedMesh, root: T.Object3D, clip: T.AnimationClip | undefined, rate: number): Skin {
  const secs = clip?.duration || 1, frames = clip ? Math.max(2, Math.round(secs * rate)) : 1, bones = mesh.skeleton.bones.length
  const data = new Float32Array(bones * 16 * frames), mixer = new T.AnimationMixer(root), m = new T.Matrix4()
  const into = mesh.matrixWorld.clone().invert()
  if (clip) mixer.clipAction(clip).play()
  for (let f = 0; f < frames; f++) {
    if (clip) mixer.setTime(f / frames * secs)
    root.updateMatrixWorld(true)
    mesh.skeleton.bones.forEach((bone, i) => {
      m.multiplyMatrices(into, bone.matrixWorld).multiply(mesh.skeleton.boneInverses[i]!).multiply(mesh.bindMatrix)
      m.toArray(data, (f * bones + i) * 16)
    })
  }
  mixer.stopAllAction()
  const texture = new T.DataTexture(data, bones * 4, frames, T.RGBAFormat, T.FloatType)
  texture.needsUpdate = true
  return { texture, frames, secs }
}

export class Crowd {
  readonly root = new T.Group()
  readonly members: Member[]
  private now: T.StorageInstancedBufferAttribute
  private old: T.StorageInstancedBufferAttribute
  private beat: T.StorageInstancedBufferAttribute
  private meshes: { mesh: T.Mesh; level: number; skip: T.UniformNode<'uint', number> }[] = []
  private levels: { error: number }[] = [{ error: 0 }]
  private model: { root: T.Object3D; clips?: T.AnimationClip[] }
  private skins: Skin[] = []
  private was = uniform(new T.Matrix4())
  private ball: T.Sphere
  private stop: () => void
  private last = new Map<Member, T.Matrix4>()
  visible = 0

  constructor(private live: Live, model: { root: T.Object3D; clips?: T.AnimationClip[] }, members: Member[], private rate = 24) {
    this.members = members
    const n = members.length
    this.now = new T.StorageInstancedBufferAttribute(n, 16)
    this.old = new T.StorageInstancedBufferAttribute(n, 16)
    this.beat = new T.StorageInstancedBufferAttribute(n, 4)
    this.ball = new T.Box3().setFromObject(model.root).getBoundingSphere(new T.Sphere())
    model.root.updateMatrixWorld(true)
    this.model = model
    this.stop = live.every(() => { this.pack(); return live.playing }, 70)
    live.scene.add(this.root)
  }

  async build() {
    const parts: T.Mesh[] = []
    this.model.root.traverse(o => { if (o instanceof T.Mesh && !Array.isArray(o.material)) parts.push(o) })
    const fine = await Promise.all(parts.map(p => p instanceof T.SkinnedMesh ? null : coarse(p.geometry)))
    for (let k = 1; k < 4; k++) {
      const error = Math.max(...fine.map(f => f?.ranges[Math.min(k, f.ranges.length - 1)]!.error ?? 0))
      if (error > this.levels.at(-1)!.error) this.levels.push({ error })
    }
    parts.forEach((p, i) => this.levels.forEach((_, k) => this.add(p, this.model, fine[i] ?? null, k)))
    return this
  }

  private add(mesh: T.Mesh, model: { root: T.Object3D; clips?: T.AnimationClip[] }, fine: Made | null, level: number) {
    const { renderer, clock } = this.live
    const library = renderer.library as unknown as { fromMaterial(m: T.Material): T.NodeMaterial }
    const material = library.fromMaterial(mesh.material as T.Material).clone()
    const place = uniform(mesh.matrixWorld.clone())
    const skin = mesh instanceof T.SkinnedMesh ? bake(mesh, model.root, model.clips?.[0], this.rate) : null
    if (skin) this.skins.push(skin)
    const skip = uniform(0, 'uint'), who = instanceIndex.add(skip)
    const beat = storage(this.beat, 'vec4').toReadOnly().element(who)
    const posed = (at: T.Node<'float'>): Mat => {
      if (!skin) return mat4(new T.Matrix4()) as unknown as Mat
      const spot = at.mul(beat.y).div(skin.secs).add(beat.x).fract().mul(skin.frames).toVar(), a = spot.floor(), part = spot.fract()
      const joint = attribute<'uvec4'>('skinIndex', 'uvec4'), weight = attribute<'vec4'>('skinWeight', 'vec4')
      const row = (bone: T.Node, frame: T.Node, k: number) => textureLoad(skin.texture, ivec2(int(bone as T.Node<'int'>).mul(4).add(k), int(frame as T.Node<'int'>)))
      const sum = (k: number) => {
        const one = (f: T.Node) => row(joint.x, f, k).mul(weight.x).add(row(joint.y, f, k).mul(weight.y)).add(row(joint.z, f, k).mul(weight.z)).add(row(joint.w, f, k).mul(weight.w))
        return mix(one(a), one(a.add(1).mod(skin.frames)), part)
      }
      return mat4(sum(0), sum(1), sum(2), sum(3)) as unknown as Mat
    }
    const world = storage(this.now, 'mat4').toReadOnly().element(who), before = storage(this.old, 'mat4').toReadOnly().element(who)
    const body = (at: T.Node<'float'>, where: T.Node) => (where as unknown as Mat).mul(place).mul(posed(at)) as unknown as Mat
    material.positionNode = Fn(() => {
      const m = body(clock as unknown as T.Node<'float'>, world).toVar()
      normalLocal.assign(m.mul(vec4(normalLocal, 0)).xyz.normalize())
      return m.mul(vec4(positionGeometry, 1)).xyz
    })() as unknown as T.Node<'vec3'>
    material.normalNode = transformNormalToView(normalLocal)
    const then = body(clock.sub(this.step) as unknown as T.Node<'float'>, before).mul(vec4(positionGeometry, 1)).toVarying('crowdThen')
    const here = body(clock as unknown as T.Node<'float'>, world).mul(vec4(positionGeometry, 1)).toVarying('crowdHere')
    const a = this.live.now.mul(here), b = this.live.before.mul(then)
    material.mrtNode = mrt({ velocity: vec4(a.xy.div(a.w).sub(b.xy.div(b.w)), 0, 1) })
    const shape = new T.InstancedBufferGeometry()
    const source = fine?.geometry ?? mesh.geometry
    for (const [name, value] of Object.entries(source.attributes)) shape.setAttribute(name, value)
    shape.setIndex(source.index)
    if (fine) {
      const r = fine.ranges[Math.min(level, fine.ranges.length - 1)]!
      shape.setDrawRange(r.start, r.count)
    }
    const copy = new T.Mesh(shape, material)
    Object.assign(copy, { castShadow: mesh.castShadow, receiveShadow: mesh.receiveShadow, frustumCulled: false, raycast: () => {}, name: 'crowd' })
    this.meshes.push({ mesh: copy, level, skip })
    this.root.add(copy)
  }

  private step = uniform(1 / 60)
  private time = 0

  private pack() {
    const { frustum, position, hidden } = this.live.eye, far = new T.Sphere(), now = this.now.array as Float32Array, old = this.old.array as Float32Array, beat = this.beat.array as Float32Array
    this.step.value = Math.max(0, this.live.time - this.time)
    this.time = this.live.time
    const seen: { m: Member; d: number }[] = []
    for (const m of this.members) {
      far.copy(this.ball).applyMatrix4(m.matrix)
      far.radius *= 1.6
      if (frustum.intersectsSphere(far) && !hidden?.covers(far.center, far.radius)) seen.push({ m, d: far.center.distanceToSquared(position) })
    }
    seen.sort((a, b) => a.d - b.d).forEach(({ m }, i) => {
      m.matrix.toArray(now, i * 16)
      const before = this.last.get(m)
      ;(before ?? m.matrix).toArray(old, i * 16)
      beat[i * 4] = m.phase ?? 0
      beat[i * 4 + 1] = m.speed ?? 1
    })
    for (const { m } of seen) this.last.set(m, (this.last.get(m) ?? new T.Matrix4()).copy(m.matrix))
    this.visible = seen.length
    const { scale, limit } = this.live.eye, ends = this.levels.map((_, k) => {
      const next = this.levels[k + 1]
      if (!next) return seen.length
      const far = (next.error * scale / limit) ** 2, at = seen.findIndex(s => s.d > far)
      return at < 0 ? seen.length : at
    })
    for (const { mesh, level, skip } of this.meshes) {
      const from = level ? ends[level - 1]! : 0, many = Math.max(0, ends[level]! - from)
      skip.value = from
      ;(mesh.geometry as T.InstancedBufferGeometry).instanceCount = many
      mesh.visible = many > 0
    }
    for (const a of [this.now, this.old, this.beat]) a.needsUpdate = true
    if (this.meshes.some(m => m.mesh.castShadow)) this.live.shade()
  }

  dispose() {
    this.stop()
    this.root.removeFromParent()
    for (const m of this.meshes) (m.mesh.material as T.Material).dispose()
    for (const s of this.skins) s.texture.dispose()
  }
}
