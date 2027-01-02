import * as T from 'three/webgpu'
import { Fn, If, float, int, interleavedGradientNoise, ivec2, max, min, normalWorld, positionWorld, property, screenCoordinate, shadow as shadowOf, step, texture, textureLoad, uniform, vec2, vec4, vogelDiskSample } from 'three/tsl'

type Num = T.Node<'float'>
interface Sample { depthTexture: T.DepthTexture; shadowCoord: T.Node<'vec3'> }

export const jig = uniform(0)
export const sunlit = property('float', 'sunlit')
export const grain = () => interleavedGradientNoise(screenCoordinate.xy.add(jig.mul(5.588238))) as unknown as Num

class Caster extends T.Object3D {
  target = new T.Object3D()
  override castShadow = true
  shadow!: T.DirectionalLightShadow
}

class Level {
  readonly caster = new Caster()
  readonly at = uniform(new T.Vector3())
  readonly reach = uniform(1)
  readonly range = uniform(1)
  readonly side = uniform(2048)
  readonly node: T.Node
  placed = false
  want = false
  drawn = false

  constructor(source: T.DirectionalLightShadow, readonly index: number) {
    const shadow = this.caster.shadow = source.clone() as T.DirectionalLightShadow
    shadow.autoUpdate = false
    shadow.camera.layers.enable(2)
    shadow.filterNode = this.filter as unknown as typeof shadow.filterNode
    this.node = shadowOf(this.caster as unknown as T.Light, shadow)
  }

  private filter = Fn((given: unknown) => {
    const { depthTexture, shadowCoord } = given as Sample
    const size = this.side, texel = size.reciprocal()
    const phi = grain().mul(6.2831853).toVar()
    const spot = (i: number, n: number, r: Num) => shadowCoord.xy.add(vogelDiskSample(int(i), int(n), phi).mul(r)) as unknown as T.Node<'vec2'>
    const wide = max(texel.mul(3), float(0.06).div(this.reach).min(texel.mul(22))).toVar()
    const sum = float(0).toVar(), count = float(0).toVar()
    for (let i = 0; i < 6; i++) {
      const d = textureLoad(depthTexture, ivec2(spot(i, 6, wide as unknown as Num).mul(size).clamp(0, size.sub(1)))).r
      const hit = step(shadowCoord.z.add(0.00002), d)
      sum.addAssign(d.mul(hit))
      count.addAssign(hit)
    }
    const lit = float(1).toVar()
    If(count.greaterThan(0), () => {
      const gap = sum.div(count).sub(shadowCoord.z).mul(this.range)
      const soft = min(max(gap.mul(0.0075).div(this.reach), texel.mul(1.1)), wide).toVar()
      lit.assign(0)
      for (let i = 0; i < 8; i++) lit.addAssign(texture(depthTexture, spot(i, 8, soft as unknown as Num)).compare(shadowCoord.z))
      lit.divAssign(8)
    })
    return lit
  })

  place(center: T.Vector3, toward: T.Vector3, basis: T.Matrix4, reach: number, depth: number, size: number, o: { bias: number; normalBias: number }) {
    const { caster } = this, { shadow } = caster, texel = reach * 2 / size
    const local = center.clone().applyMatrix4(basis.clone().invert())
    local.x = Math.round(local.x / texel / 8) * texel * 8
    local.y = Math.round(local.y / texel / 8) * texel * 8
    const at = local.applyMatrix4(basis)
    this.at.value.copy(at)
    this.reach.value = reach
    this.range.value = depth
    this.side.value = size
    caster.position.copy(at).addScaledVector(toward, depth / 2)
    caster.target.position.copy(at)
    caster.updateMatrixWorld()
    caster.target.updateMatrixWorld()
    Object.assign(shadow.camera, { left: -reach, right: reach, top: reach, bottom: -reach, near: 0, far: depth })
    shadow.camera.updateProjectionMatrix()
    shadow.normalBias = o.normalBias * texel
    shadow.bias = o.bias / depth
    if (shadow.mapSize.x !== size) shadow.mapSize.set(size, size)
    this.placed = this.drawn = true
    this.want = false
    shadow.needsUpdate = true
  }
}

export interface ShadowPlan {
  follow: boolean
  reach: number
  target: [number, number, number]
  depth: number
  levels: number
  bias: number
  normalBias: number
}

export class SunShadow extends T.ShadowBaseNode {
  private levels: Level[] = []
  private right = uniform(new T.Vector3())
  private up = uniform(new T.Vector3())
  private toward = new T.Vector3(0, 1, 0)
  private basis = new T.Matrix4()
  private plan: ShadowPlan
  private size = 2048
  veil?: (builder: T.NodeBuilder) => T.Node<'float'> | undefined

  constructor(private sun: T.DirectionalLight, plan: ShadowPlan, size: number) {
    super(sun)
    this.plan = plan
    this.size = size
    for (let i = 0; i < plan.levels; i++) this.levels.push(new Level(sun.shadow, i))
  }

  set(plan: ShadowPlan, size: number) {
    this.plan = plan
    this.size = size
    this.dirty()
  }

  dirty() {
    for (const l of this.levels) l.placed = false
  }

  renew(box?: T.Box3) {
    if (!box) for (const l of this.levels) l.want = true
    else {
      const ball = box.getBoundingSphere(new T.Sphere())
      for (const l of this.levels) {
        const v = ball.center.clone().sub(l.at.value), far = l.reach.value + ball.radius
        if (Math.abs(v.dot(this.right.value)) < far && Math.abs(v.dot(this.up.value)) < far) l.want = true
      }
    }
  }

  get busy() {
    return this.levels.some(l => l.want)
  }

  get drawing() {
    return this.levels.some(l => l.caster.shadow.needsUpdate)
  }

  get maps() {
    return this.levels.map(l => ({ map: l.caster.shadow.map?.depthTexture ?? null, at: l.at, reach: l.reach, range: l.range }))
  }

  get axes() {
    return { right: this.right, up: this.up }
  }

  override setup(builder: T.NodeBuilder) {
    const scope = this as unknown as { setupShadowPosition(b: T.NodeBuilder): void }
    return Fn(() => {
      scope.setupShadowPosition(builder)
      const lit = float(1).toVar(), found = float(0).toVar()
      const edge = this.plan.levels > 1 ? grain().mul(0.1).add(0.86).toVar() : float(0.995)
      const p = positionWorld.add(normalWorld.mul(0))
      for (const l of this.levels) {
        If(found.equal(0), () => {
          const v = p.sub(l.at)
          const q = vec2(v.dot(this.right), v.dot(this.up)).abs().div(l.reach)
          If(q.x.max(q.y).lessThan(edge), () => {
            found.assign(1)
            lit.assign(l.node as unknown as Num)
          })
        })
      }
      const veil = this.veil?.(builder)
      sunlit.assign(veil ? lit.mul(veil) : lit)
      return vec4(sunlit)
    })()
  }

  place(camera: T.Camera) {
    const { sun, plan } = this
    const toward = sun.position.clone().sub(sun.target.position).normalize()
    if (toward.distanceToSquared(this.toward) > 1e-9) {
      this.toward.copy(toward)
      this.dirty()
    }
    this.basis.lookAt(toward, new T.Vector3(), new T.Vector3(0, 1, 0))
    this.right.value.setFromMatrixColumn(this.basis, 0)
    this.up.value.setFromMatrixColumn(this.basis, 1)
    const eye = new T.Vector3().setFromMatrixPosition(camera.matrixWorld), ahead = new T.Vector3()
    camera.getWorldDirection(ahead)
    let budget = this.levels.length > 1 ? 1 : 2
    for (const l of this.levels) {
      if (!l.caster.parent && sun.parent) sun.parent.add(l.caster, l.caster.target)
      const reach = plan.follow ? plan.reach * 4 ** l.index : plan.reach
      const center = plan.follow ? eye.clone().addScaledVector(ahead, reach * 0.55) : new T.Vector3(...plan.target)
      let move = !l.placed
      if (!move && plan.follow) {
        const v = center.clone().sub(l.at.value)
        move = Math.max(Math.abs(v.dot(this.right.value)), Math.abs(v.dot(this.up.value))) > reach * 0.3
      }
      if (!move && !l.want) continue
      if (l.drawn && l.placed && budget-- <= 0) { l.want = true; continue }
      if (move) l.place(center, toward, this.basis, reach, plan.follow ? Math.max(plan.depth, reach * 4) : plan.depth, this.size, plan)
      l.want = false
      l.caster.shadow.needsUpdate = true
    }
  }

  override dispose() {
    for (const l of this.levels) {
      l.caster.removeFromParent()
      l.caster.target.removeFromParent()
      l.node.dispose()
      l.caster.shadow.dispose()
    }
    super.dispose()
  }
}
