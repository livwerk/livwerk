import * as T from 'three/webgpu'
import { float, rtt, screenCoordinate, texture, uniform, vec3, vec4, wgslFn } from 'three/tsl'
import kit from '../../../../../apps/forge/src/style/kit.wgsl?raw'
import type { Color, Step } from '../live/steps'
import type { Extra } from './flat'
import { type ShaderSpec, type StyleSpec, type Values, tint } from './pack'
import { marks } from './tones.wgsl'

const BANNED = /@(group|binding|compute|vertex|fragment|workgroup_size)\b|\bvar\s*<\s*(storage|uniform|workgroup)|\benable\b|\brequires\b|\boverride\b/
const PATIENCE = 4000
const COMPUTE = 4, READ = 1, USE = { MAP_READ: 1, COPY_SRC: 4, COPY_DST: 8, UNIFORM: 64, STORAGE: 128 }

export interface Ready {
  surface?: Extra
  posts: Map<string, (params: Values, order: number) => Step>
  failed: Map<string, string>
  dispose(): void
}

const wait = <X>(work: Promise<X>, ms: number, why: string) => new Promise<X>((done, fail) => {
  const clock = setTimeout(() => fail(new Error(why)), ms)
  work.then(x => { clearTimeout(clock); done(x) }, e => { clearTimeout(clock); fail(e) })
})

const values = (s: ShaderSpec, more: Values = {}) => Object.entries(s.params ?? {}).map(([k, d]) => [k, more[k] ?? s.set?.[k] ?? d.value] as const)
const four = (v: unknown) => typeof v === 'number' ? [v, 0, 0, 0] : [...tint(v, '#808080'), 0]
const kinds = (s: ShaderSpec) => Object.entries(s.params ?? {}).map(([k, d]) => `${k}: ${typeof d.value === 'number' ? 'f32' : 'vec3f'}`).join(', ') || 'none: f32'
const fields = (s: ShaderSpec) => Object.entries(s.params ?? {}).map(([k, d], i) => `params.${k} = livwerk_params[${i}].${typeof d.value === 'number' ? 'x' : 'xyz'};`).join(' ')

class Sandbox {
  private constructor(private device: GPUDevice) {}

  static async open() {
    const adapter = await navigator.gpu?.requestAdapter()
    if (!adapter) throw new Error('needs a graphics card')
    return new Sandbox(await adapter.requestDevice())
  }

  async run(code: string, size: [number, number], steps: number, params: number[][], again: boolean) {
    const { device } = this, [w, h] = size
    const lost = device.lost.then(() => { throw new Error('stopped the graphics card') })
    lost.catch(() => {})
    device.pushErrorScope('validation')
    const module = device.createShaderModule({ code })
    const told = (await module.getCompilationInfo()).messages.find(m => m.type === 'error')
    if (told) { await device.popErrorScope(); throw new Error(`does not compile: ${told.message.split('\n')[0]} (line ${told.lineNum}, column ${told.linePos})`) }
    const visibility = COMPUTE, slot = (binding: number, type: GPUBufferBindingType) => ({ binding, visibility, buffer: { type } })
    const layout = device.createBindGroupLayout({ entries: [slot(0, 'uniform'), slot(1, 'read-only-storage'), slot(2, 'storage'), ...(again ? [slot(3, 'read-only-storage' as const)] : [])] })
    const pipe = await device.createComputePipelineAsync({ layout: device.createPipelineLayout({ bindGroupLayouts: [layout] }), compute: { module, entryPoint: 'livwerk_main' } })
    const bytes = w * h * 16, { STORAGE, COPY_SRC, COPY_DST, MAP_READ, UNIFORM } = USE
    const turns = [0, 1].map(() => device.createBuffer({ size: bytes, usage: STORAGE | COPY_SRC }))
    const held = device.createBuffer({ size: Math.max(16, params.length * 16), usage: STORAGE | COPY_DST })
    device.queue.writeBuffer(held, 0, new Float32Array(params.length ? params.flat() : [0, 0, 0, 0]))
    const t0 = performance.now()
    for (let step = 0; step < steps; step++) {
      const frame = device.createBuffer({ size: 64, usage: UNIFORM | COPY_DST })
      device.queue.writeBuffer(frame, 0, new Float32Array([w, h, 0, 1, 0, 1, 0, 0, 0, 0, 0, 0, step, 0, 0, 0]))
      const list = [frame, held, turns[1 - step % 2]!, ...(again ? [turns[step % 2]!] : [])]
      const bind = device.createBindGroup({ layout, entries: list.map((buffer, binding) => ({ binding, resource: { buffer } })) })
      const enc = device.createCommandEncoder(), pass = enc.beginComputePass()
      pass.setPipeline(pipe)
      pass.setBindGroup(0, bind)
      pass.dispatchWorkgroups(Math.ceil(w / 8), Math.ceil(h / 8))
      pass.end()
      device.queue.submit([enc.finish()])
      if (step % 50 === 49 || step === 0) {
        await wait(Promise.race([device.queue.onSubmittedWorkDone(), lost]), PATIENCE, 'takes too long')
        if (performance.now() - t0 > PATIENCE * 2) throw new Error('takes too long')
      }
    }
    const back = device.createBuffer({ size: bytes, usage: COPY_DST | MAP_READ }), enc = device.createCommandEncoder()
    enc.copyBufferToBuffer(turns[steps % 2]!, 0, back, 0, bytes)
    device.queue.submit([enc.finish()])
    await wait(Promise.race([back.mapAsync(READ), lost]), PATIENCE, 'takes too long')
    const bad = await device.popErrorScope()
    if (bad) throw new Error('cannot run: ' + bad.message.split('\n')[0])
    return new Float32Array(back.getMappedRange().slice(0)).map(x => Number.isFinite(x) ? x : 0)
  }

  close() { this.device.destroy() }
}

const ENTRY = (set: string, call: string) => `
@compute @workgroup_size(8, 8)
fn livwerk_main(@builtin(global_invocation_id) g: vec3u) {
  let at = g.xy; let s = vec2u(livwerk_frame.size.xy);
  if (at.x >= s.x || at.y >= s.y) { return; }
  ${set}
  livwerk_out[at.y * s.x + at.x] = ${call};
}`
const STEP = `
@group(0) @binding(3) var<storage, read> livwerk_before: array<vec4f>;
fn before(at: vec2i) -> vec4f { let s = vec2i(livwerk_frame.size.xy); let q = ((at % s) + s) % s; return livwerk_before[q.y * s.x + q.x]; }
fn step() -> f32 { return livwerk_frame.turn.x; }`

function trial(s: ShaderSpec, grids: string[]) {
  const params = `struct Params { ${kinds(s)} }\n@group(0) @binding(1) var<storage, read> livwerk_params: array<vec4f>;\nvar<private> params: Params;\n`
  const fake = ['color', 'albedo', 'normal', 'position', 'light'].map(n => `fn ${n}(at: vec2f) -> vec3f { return fract(vec3f(at, at.x) / 32.0); }`).join('\n') + ['depth', 'shade', 'id'].map(n => `\nfn ${n}(at: vec2f) -> f32 { return fract(at.x / 32.0); }`).join('')
  const grid = grids.map(n => `fn ${n}(uv: vec2f) -> vec4f { return fract(vec4f(uv, uv)); }`).join('\n')
  const call = s.stage === 'compute' ? 'compute(at)' : s.stage === 'post' ? 'vec4f(post(vec2f(at) + 0.5), 1.0)' : 'vec4f(surface(Surface(vec2f(at), vec3f(0.5), vec3f(0.0, 0.0, 1.0), vec3f(0.0), vec3f(0.0, 0.0, 1.0), vec3f(0.6, 0.6, 0.5), 1.0, 0.5, 0.0, 0.5, 0.0, vec3f(0.5))), 1.0)'
  const wanted = s.stage === 'compute' ? '' : fake.split('\n').filter(l => !new RegExp(`\\bfn\\s+${/fn (\w+)/.exec(l)![1]}\\s*\\(`).test(s.code)).join('\n')
  return `${s.code}\n${kit}\n${params}${wanted}\n${grid}\n${s.stage === 'compute' ? STEP : ''}${ENTRY(fields(s), call)}`
}

const helpers = kit.split('\n').filter(l => !l.startsWith('@group') && !l.startsWith('struct Frame')).join('\n')

function forward(s: ShaderSpec, grids: string[], main: string, screen: boolean) {
  const own = [...s.code.matchAll(/\bfn\s+([A-Za-z_]\w*)\s*\(/g)].map(m => m[1]!)
  const held = [...(screen ? ['livwerk_t'] : []), ...grids.map(g => 'livwerk_g_' + g)]
  const more = held.map(h => h + ', ').join(''), typed = held.map(h => h + ': texture_2d<f32>, ').join('')
  const calls = [...own, ...grids, ...(screen ? ['color', 'normal', 'id'] : [])]
  let code = s.code
  for (const f of calls) code = code.replace(new RegExp(`(\\bfn\\s+)?\\b${f}\\s*\\(`, 'g'), (_, decl) => decl ? `fn ${f}(${typed}` : `${f}(${more}`)
  const grid = grids.map(n => `fn ${n}(${typed}uv: vec2f) -> vec4f { let z = vec2f(textureDimensions(livwerk_g_${n})); return textureLoad(livwerk_g_${n}, vec2i(fract(uv) * z), 0); }`).join('\n')
  const reads = screen ? `fn color(${typed}at: vec2f) -> vec3f { return lvk_px(livwerk_t, at).rgb; }\n${marks('lvk')}` : ''
  return `${main.replace('MORE', typed).replace('CALL', (f: string) => f)}\n${code}\nvar<private> livwerk_frame: Frame;\nstruct Frame { size: vec4f, key: vec4f, eye: vec4f, turn: vec4f }\nstruct Params { ${kinds(s)} }\nvar<private> params: Params;\n${helpers}\n${grid}\n${reads}`
    .replace(/HELD/g, more)
}

export async function prepare(spec: StyleSpec): Promise<Ready> {
  const shaders = Object.entries(spec.shaders ?? {}), posts: Ready['posts'] = new Map(), failed: Ready['failed'] = new Map()
  const grids = new Map<string, T.DataTexture>()
  const ready: Ready = { posts, failed, dispose: () => grids.forEach(g => g.dispose()) }
  if (!shaders.length) return ready
  const used = new Set((spec.post ?? []).map(p => String(p.shader ?? '')))
  const rank = { compute: 0, surface: 1, post: 2 }
  for (const [name, s] of shaders.sort((a, b) => rank[a[1].stage] - rank[b[1].stage])) {
    let box: Sandbox | undefined
    try {
      const inputs = s.inputs ?? [], own = inputs.filter(i => spec.shaders?.[i]?.stage === 'compute')
      if (typeof s.code !== 'string' || s.code.length > 60000 || BANNED.test(s.code)) throw new Error('uses something a shared style may not use')
      const lacking = own.find(g => !grids.has(g))
      if (lacking) throw new Error(`needs ${lacking}, which did not run`)
      const missing = s.stage === 'post' && inputs.find(i => ['albedo', 'position', 'depth', 'light', 'shade'].includes(i))
      if (missing) throw new Error(`reads ${missing}, which the realtime view does not provide`)
      box = await Sandbox.open()
      const params = values(s).map(p => four(p[1]))
      if (s.stage === 'compute') {
        const size = s.size ?? [64, 64]
        if (size.some(x => !(x >= 1 && x <= 1024)) || (s.steps ?? 1) > 2000) throw new Error('asks for too large a grid')
        const data = await box.run(trial(s, own), size, s.steps ?? 1, params, true)
        const map = new T.DataTexture(data, size[0], size[1], T.RGBAFormat, T.FloatType)
        map.minFilter = map.magFilter = T.NearestFilter
        map.needsUpdate = true
        grids.set(name, map)
        continue
      }
      if (!used.has(name)) continue
      await box.run(trial(s, own), [32, 32], 1, params, false)
      const maps = own.map(g => texture(grids.get(g)!))
      const set = Object.keys(s.params ?? {}), wide = (i: number) => typeof s.params![set[i]!]!.value === 'number'
      const args = set.map((_, i) => `, p${i}: ${wide(i) ? 'f32' : 'vec3f'}`).join(''), fill = set.map((k, i) => `params.${k} = p${i};`).join(' ')
      const nodes = (more: Values) => values(s, more).map(([, v]) => typeof v === 'number' ? float(v) : vec3(...tint(v, '#808080')))
      if (s.stage === 'surface') {
        if (ready.surface) throw new Error('is a second surface shader; the realtime view runs one')
        const call = wgslFn(forward(s, own, `fn livwerk_call(MORE at: vec2f, albedo: vec3f, normal: vec3f, view: vec3f, key: vec3f, lit: f32, rough: f32, metal: f32, color: vec3f${args}) -> vec3f { ${fill} return surface(HELD Surface(at, albedo, normal, vec3f(0.0), view, key, lit, dot(normal, key), 0.0, rough, metal, color)); }`, false))
        const more = spec.post!.find(p => p.shader === name)!
        ready.surface = p => (call as unknown as (...a: unknown[]) => T.Node<'vec3'>)(...maps, screenCoordinate.xy, p.albedo, p.normal, p.view, p.key, p.lit, p.rough, p.metal, p.color, ...nodes(more))
      } else {
        const call = wgslFn(forward(s, own, `fn livwerk_call(MORE at: vec2f, size: vec2f, time: f32${args}) -> vec3f { livwerk_frame.size = vec4f(size, time, 1.0); ${fill} return post(HELD at); }`, true))
        posts.set(name, (more, order) => ({
          order,
          make(input, frame) {
            const size = uniform(new T.Vector2(1, 1))
            frame.sync(() => { size.value.set(frame.live.canvas.width, frame.live.canvas.height) })
            const from = rtt(input)
            frame.keep({ dispose: () => from.renderTarget?.dispose() })
            return vec4((call as unknown as (...a: unknown[]) => T.Node<'vec3'>)(from, ...maps, screenCoordinate.xy, size, frame.live.clock, ...nodes(more)), 1) as Color
          },
        }))
      }
    } catch (e) {
      failed.set(name, e instanceof Error ? e.message : String(e))
    } finally { box?.close() }
  }
  return ready
}
