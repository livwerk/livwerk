import * as T from 'three/webgpu'
import type { KTX2Loader } from 'three/examples/jsm/loaders/KTX2Loader.js'
import type { WorldIndex } from './format'
import { type Bytes, type Doc, type MaterialDef, type Primitive, type TextureRef, imageOf, numbers } from './glb'
import { PlacedCoat, PlacedStandard, copyMask, position, tileMask } from './placed'
import { soil } from './soil'
import type { Source } from './source'

export interface Piece { geometry: T.BufferGeometry; material: T.MeshStandardNodeMaterial }
export type Fading = 'tile' | 'copy' | 'ground'


interface Held<X> { use: number; item: Promise<X>; done?: X; bytes: number; free(x: X): void }

export class Library {
  private raw = new Map<string, Held<Uint8Array>>()
  private textures = new Map<string, Held<T.Texture>>()
  private materials = new Map<string, Held<T.MeshStandardNodeMaterial>>()
  private sharp = new Map<string, Promise<void>>()
  private solid = Object.assign(new PlacedStandard(), { positionNode: position })
  private sheet = Object.assign(new PlacedStandard(), { side: T.DoubleSide, positionNode: position })
  gpu = 0
  lean = false

  constructor(readonly index: WorldIndex, private source: Source, private ktx: KTX2Loader, private anisotropy: () => number, private upload: (t: T.Texture) => Promise<void>, private touch: () => void) {}

  private take<X>(map: Map<string, Held<X>>, key: string, bytes: number, make: () => Promise<X>, free: (x: X) => void) {
    let held = map.get(key)
    if (!held) {
      const next: Held<X> = held = { use: 0, item: make(), bytes, free }
      this.gpu += bytes
      map.set(key, next)
      next.item.then(x => {
        next.done = x
        if (!next.use && map.get(key) !== next) free(x)
      }, () => { if (map.get(key) === next) this.forget(map, key, next) })
    }
    held.use++
    return held.item
  }

  private forget<X>(map: Map<string, Held<X>>, key: string, held: Held<X>) {
    map.delete(key)
    this.gpu -= held.bytes
  }

  private give<X>(map: Map<string, Held<X>>, key: string) {
    const held = map.get(key)
    if (!held || --held.use > 0) return
    this.forget(map, key, held)
    if (held.done !== undefined) held.free(held.done)
  }

  bytes(file: string) {
    return this.take(this.raw, file, 0, async () => new Uint8Array(await this.source.read(file)), () => {})
  }

  drop(file: string) {
    this.give(this.raw, file)
  }

  private async picture(file: string, color: boolean) {
    const data = await this.source.read(file)
    let t: T.Texture
    if (file.endsWith('.ktx2')) t = await new Promise<T.Texture>((done, fail) => this.ktx.parse(data, done, fail))
    else {
      t = new T.Texture(await createImageBitmap(new Blob([data]), { colorSpaceConversion: 'none' }))
      t.generateMipmaps = true
      t.minFilter = T.LinearMipmapLinearFilter
    }
    Object.assign(t, { wrapS: T.RepeatWrapping, wrapT: T.RepeatWrapping, flipY: false, colorSpace: color ? T.SRGBColorSpace : T.NoColorSpace, anisotropy: this.anisotropy(), needsUpdate: true })
    await this.upload(t)
    return t
  }

  private texture(file: string, color: boolean) {
    const bytes = this.index.files.get(file)?.gpu ?? 0
    return this.take(this.textures, file + (color ? '+' : ''), bytes, () => this.picture(file, color), t => t.dispose())
  }

  private slots(def: MaterialDef): [slot: 'map' | 'normalMap' | 'roughnessMap' | 'aoMap' | 'emissiveMap', ref: TextureRef | undefined, color: boolean][] {
    const pbr = def.pbrMetallicRoughness ?? {}
    return [['map', pbr.baseColorTexture, true], ['normalMap', def.normalTexture, false], ['roughnessMap', pbr.metallicRoughnessTexture, false], ['emissiveMap', def.emissiveTexture, true]]
  }

  private key(doc: Doc, id: number, fading: Fading) {
    const def = doc.materials[id]!
    return fading + JSON.stringify(def, (k, v) => (k.endsWith('Texture') && v ? { ...v, index: imageOf(doc, v) } : k === 'extras' ? undefined : v))
  }

  private async make(doc: Doc, id: number, fading: Fading) {
    const def = doc.materials[id]!, pbr = def.pbrMetallicRoughness ?? {}, base = pbr.baseColorFactor ?? [1, 1, 1, 1], ext = def.extensions ?? {}
    const coat = ext.KHR_materials_clearcoat, clear = ext.KHR_materials_transmission
    const copy = fading === 'copy', m = coat ? copy ? new PlacedCoat() : new T.MeshPhysicalNodeMaterial() : copy ? new PlacedStandard() : new T.MeshStandardNodeMaterial()
    m.name = def.name ?? ''
    m.color.setRGB(base[0]!, base[1]!, base[2]!)
    m.metalness = pbr.metallicFactor ?? 1
    m.roughness = pbr.roughnessFactor ?? 1
    m.vertexColors = true
    m.side = def.doubleSided ? T.DoubleSide : T.FrontSide
    if (def.alphaMode === 'MASK') m.alphaTest = def.alphaCutoff ?? 0.5
    if (def.alphaMode === 'BLEND' || clear) Object.assign(m, { transparent: true, opacity: clear ? 0.35 : base[3], depthWrite: false })
    const glow = def.emissiveFactor, power = (ext.KHR_materials_emissive_strength?.emissiveStrength as number | undefined) ?? 1
    if (glow) m.emissive.setRGB(glow[0]!, glow[1]!, glow[2]!), m.emissiveIntensity = power
    if (coat && m instanceof T.MeshPhysicalNodeMaterial) Object.assign(m, { clearcoat: coat.clearcoatFactor ?? 0, clearcoatRoughness: coat.clearcoatRoughnessFactor ?? 0 })
    m.maskNode = copy ? copyMask : tileMask
    if (copy) m.positionNode = position
    const used: [string, boolean][] = []
    await Promise.all(this.slots(def).map(async ([slot, ref, color]) => {
      if (!ref) return
      const file = imageOf(doc, ref), small = this.index.files.get(file)?.small, first = fading === 'copy' && small ? small : file
      used.push([first, color])
      const t = await this.texture(first, color)
      m[slot] = t
      if (slot === 'roughnessMap' && m.metalness) m.metalnessMap = t
      if (slot === 'normalMap') m.normalScale.setScalar(ref.scale ?? 1)
      if (first === small) (m.userData.sharp ??= []).push({ slot, file, small, color })
    }))
    m.userData.files = used
    m.userData.gltfExtensions = ext
    if (fading === 'ground') soil(m as T.MeshStandardNodeMaterial)
    return m
  }

  material(doc: Doc, id: number, fading: Fading) {
    const key = this.key(doc, id, fading)
    return this.take(this.materials, key, 0, async () => {
      const m = await this.make(doc, id, fading)
      m.userData.key = key
      return m
    }, m => {
      for (const [file, color] of m.userData.files) this.give(this.textures, file + (color ? '+' : ''))
      m.dispose()
    })
  }

  async cast(doc: Doc, id: number) {
    if (doc.materials[id]!.alphaMode === 'MASK') return this.material(doc, id, 'copy')
    return doc.materials[id]!.doubleSided ? this.sheet : this.solid
  }

  leave(m: T.Material) {
    if (m === this.solid || m === this.sheet) return
    this.give(this.materials, m.userData.key)
  }

  sharpen(m: T.MeshStandardNodeMaterial) {
    const list = m.userData.sharp as { slot: 'map' | 'normalMap' | 'roughnessMap' | 'emissiveMap'; file: string; small: string; color: boolean }[] | undefined
    if (this.lean || !list?.length || this.sharp.has(m.userData.key)) return
    const key = m.userData.key as string
    this.sharp.set(key, Promise.all(list.map(async ({ slot, file, small, color }) => {
      const t = await this.texture(file, color)
      if (!this.materials.has(key)) return this.give(this.textures, file + (color ? '+' : ''))
      m[slot] = t
      if (slot === 'roughnessMap' && m.metalness) m.metalnessMap = t
      const files = m.userData.files as [string, boolean][], at = files.findIndex(f => f[0] === small && f[1] === color)
      if (at >= 0) files[at] = [file, color]
      this.give(this.textures, small + (color ? '+' : ''))
      this.touch()
    })).then(() => { m.userData.sharp = undefined }, () => {}).finally(() => this.sharp.delete(key)))
  }

  async geometry(doc: Doc, p: Primitive, bytes: Bytes) {
    const g = new T.BufferGeometry(), a = p.attributes
    const put = async (name: string, id: number | undefined) => {
      if (id === undefined) return
      const n = await numbers(doc, id, bytes)
      g.setAttribute(name, new T.BufferAttribute(n.array, n.size, n.normalized))
    }
    const index = numbers(doc, p.indices, bytes)
    await Promise.all([put('position', a.POSITION), put('normal', a.NORMAL), put('uv', a.TEXCOORD_0), put('color', a.COLOR_0)])
    g.setIndex(new T.BufferAttribute((await index).array as Uint16Array, 1))
    const many = g.getAttribute('position').count
    if (!g.hasAttribute('color')) g.setAttribute('color', new T.BufferAttribute(new Uint8Array(many * 4).fill(255), 4, true))
    if (!g.hasAttribute('uv')) g.setAttribute('uv', new T.BufferAttribute(new Uint8Array(many * 4), 2, true))
    g.boundingSphere = new T.Sphere(new T.Vector3(), Math.sqrt(3))
    g.boundingBox = new T.Box3(new T.Vector3(-1, -1, -1), new T.Vector3(1, 1, 1))
    return g
  }

  dispose() {
    for (const map of [this.raw, this.textures, this.materials] as Map<string, Held<unknown>>[]) {
      for (const h of map.values()) if (h.done !== undefined) h.free(h.done)
      map.clear()
    }
    this.gpu = 0
  }
}
