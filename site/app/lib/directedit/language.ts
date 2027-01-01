import type { Study, Trace, Triple } from './trace'
import { clean, type Action } from './change'

const colors: Record<string, string> = {
  'red|红': 'e33a32', 'orange|橙|橘': 'ed782d', 'yellow|黄': 'ffd338', 'green|绿': '25965e',
  'blue|蓝': '2374ed', 'purple|紫': '9253c8', 'pink|粉|粉红': 'f188b4', 'black|黑': '151515',
  'white|白': 'ffffff', 'grey|gray|灰': '8e9399', 'brown|棕|褐': '885537', 'gold|金': 'd6a33b',
  'silver|银': 'c4ccd7', 'navy|深蓝': '14275d', 'cyan|青': '16bcd6', 'teal|蓝绿': '138681',
}
const directions: Record<string, [number, number]> = {
  'left|左|x|\\+x': [0, 1], 'right|右|-x': [0, -1], 'up|上|y|\\+y': [1, 1], 'down|下|-y': [1, -1],
  'front|forwards?|前|z|\\+z': [2, 1], 'back(?:wards?)?|后|-z': [2, -1],
}
const fields: Record<string, string> = {
  'height|高(?:度)?': 'height', 'width|宽(?:度)?': 'width', 'depth|深(?:度)?': 'depth',
  'thickness|厚(?:度)?': 'thick', 'radius|半径': 'radius', 'diameter|直径': 'diameter',
  'top radius|顶半径': 'top', 'tube radius|管半径': 'tube', 'round(?:ing)?|fillet|corner radius|圆角(?:半径)?': 'round',
}
const num = '([+-]?(?:\\d+(?:\\.\\d+)?|\\.\\d+))'
const dist = num + '\\s*(mm|cm|m|毫米|厘米|米)?'
const angle = num + '\\s*(?:°|deg(?:rees?)?|度)?'
const unit: Record<string, number> = { mm: .001, cm: .01, m: 1, 毫米: .001, 厘米: .01, 米: 1 }
const measure = (x: string, u = 'm') => clean(Number(x) * unit[u]!)
const match = (s: string, pattern: string) => s.match(new RegExp('^' + pattern + '$', 'iu'))
const fail = (message: string): never => { throw new Error(message) }

export function check(action: Action): Action {
  if (action.kind === 'shape') return action
  const values = action.kind === 'point' ? action.point.xy : action.value
  if (typeof values === 'string') {
    if (!/^#[0-9a-f]{6}$/i.test(values)) fail('Use a six-digit hex color.')
  } else {
    const a = Array.isArray(values) ? values : [values]
    if (!a.length || a.some(x => !Number.isFinite(x) || Math.abs(x) > 10000)) fail('Use finite numbers within ±10,000.')
    if (action.kind === 'scale' && a.some(x => x < 0.001 || x > 100)) fail('Scale factors: 0.001–100.')
    if (action.kind === 'field' && a.some(x => x < 0 || (!x && action.key !== 'top'))) fail('Use a positive size.')
    if (action.kind === 'round' && a[0]! < 0) fail('Use a non-negative radius.')
    if (action.kind === 'taper' && (a[0]! <= 0 || a[0]! > 10)) fail('Use a taper factor above 0, up to 10.')
  }
  return action
}

export function dimension(p: Trace, key: string, n: number): Action {
  if (key === 'round') return { kind: 'round', value: n }
  if (key === 'diameter') return dimension(p, 'radius', n / 2)
  if (key === 'thick' && p.shape !== 'ribbon') key = p.shape === 'plate' ? 'depth' : 'height'
  if (key === 'top' && ['cyl','cone','rod'].includes(p.shape) || key === 'radius' && ['tube','limb'].includes(p.shape) || typeof p.fields[key] === 'number') {
    return { kind: 'field', key, value: n }
  }
  if (key === 'radius' && Array.isArray(p.fields.radius)) return { kind: 'field', key, value: p.fields.radius.map(() => n) }
  const index = ['width', 'height', 'depth'].indexOf(key)
  if (index < 0) return fail('This shape has no editable ' + key + '.')
  if (p.shape === 'box' && p.fields.size) {
    const v = p.fields.size
    const value = typeof v === 'number' ? [v, v, v] : [...v]
    value[index] = n
    return { kind: 'field', key: 'size', value }
  }
  const a: Triple = [1,1,1]
  a[index] = n / (p.extent[index]! * p.world.s)
  return { kind: 'scale', value: a }
}

type Request = (p: Trace) => Action
function parse(text: string): Request | undefined {
  const s = text.toLowerCase().replace(/^(?:please\s+|请)/, '').replace(/^(?:把|将|给)\s*/, '').replace(/^(?:the\s+)?(?:selected(?: part)?|it|选中(?:的)?(?:部件|零件|对象)?|它)\s*/, '')
    .replace(/\b(?:it|the|selected part)\b|选中(?:的)?(?:部件|零件|对象)?|它/g, ' ').replace(/\s+/g, ' ').trim()
  const primitive = s.match(/^(?:make|change|turn|convert|replace|reshape|改成|换成|变成|改为|换为|变为|变|改)\s*(?:(?:to|into|as|with)\s+)?(?:a\s+)?(box|cube|ball|sphere|cylinder|cone|盒子|长方体|方块|球体?|圆柱体?|圆锥体?)$/)
  if (primitive) {
    const name = primitive[1]!
    const shape = /ball|sphere|球/.test(name) ? 'ball' : /cylinder|柱/.test(name) ? 'cyl' : /cone|锥/.test(name) ? 'cone' : 'box'
    return () => ({kind:'shape',shape})
  }
  const color = s.replace(/^(?:(?:paint|make|set|change|recolou?r|turn|colou?r|to|into|finish)\s+|(?:改为|改成|变成|设为|换成|颜色|涂成|染成|设置为|改|变|涂|为|的)\s*)+/, '').replace(/色$/, '')
  if (/^#[a-f0-9]{6}$/.test(color)) return () => ({ kind: 'color', value: color })
  for (const [names, hex] of Object.entries(colors)) if (names.split('|').includes(color)) return () => ({ kind: 'color', value: '#' + hex })
  for (const [names, [axis, sign]] of Object.entries(directions)) {
    const d = '(?:' + names + ')'
    const prefix = '(?:move|shift|translate|沿着?|向|往|移动|平移)?\\s*(?:along|by|向|往|沿)?\\s*'
    const m = match(s, prefix + d + '(?:轴)?\\s*(?:by|move|移动|平移|移|挪|升|降)?\\s*' + dist)
      ?? match(s, prefix + dist + '\\s*(?:to the )?' + d)
    if (m) return () => {
      const a: Triple = [0, 0, 0]
      a[axis] = measure(m[1]!, m[2]) * sign
      return { kind: 'move', value: a }
    }
  }
  for (const [names, field] of Object.entries(fields)) {
    const m = match(s, '(?:set|change|make|adjust|调整|设置|的)?\\s*(?:' + names + ')\\s*(?:to|=|:|为|设置为|改为|改成|设为|调到)?\\s*' + dist)
    if (m) return p => dimension(p, field, measure(m[1]!, m[2]))
  }
  const rot = match(s, '(?:(?:rotate|spin|turn|旋转|转动|转)\\s*)?(?:around|about|on|绕)?\\s*([xyz])(?:\\s*(?:axis|轴))?\\s*(?:旋转|转动|转|by)?\\s*' + angle)
    ?? match(s, '(?:rotate|spin|turn|旋转|转动|转)\\s*(?:by\\s*)?()' + angle)
  const reversed = match(s, '(?:rotate|spin|turn|旋转|转动|转)\\s*(?:by\\s*)?' + angle + '\\s*(?:around|about|on|绕)\\s*([xyz])(?:\\s*(?:axis|轴))?')
  if (rot || reversed) return () => {
    const a: Triple = [0, 0, 0]
    a['xyz'.indexOf(rot?.[1] || reversed?.[2] || 'y')] = Number(rot?.[2] || reversed?.[1])
    return { kind: 'rotate', value: a }
  }
  const scale = match(s, '(scale|grow|enlarge|shrink|increase|decrease|放大|缩小|缩放)\\s*(by|to|到|为|至)?\\s*' + num + '\\s*(x|倍|%)?')
  const more = match(s, '(?:make\\s+)?' + num + '\\s*%\\s*(bigger|larger|smaller|taller|wider|deeper)')
  if (scale || more) return () => {
    const k = scale?.[1] || more![2]!, n = Number(scale?.[3] || more?.[1])
    if (/shrink|decrease/.test(k) && n >= 1 && !scale?.[4]) fail('Specify a decrease in percent.')
    const by = more || (scale?.[4] === '%' && !/^(to|至|到|为)$/.test(scale[2] ?? '') && (scale[2] === 'by' || k !== 'scale' && k !== '缩放'))
    const f = by ? 1 + (/shrink|decrease|缩小|smaller/.test(k) ? -1 : 1) * n / 100 : scale?.[4] === '%' ? n / 100 : k === '缩小' && n > 1 ? 1 / n : n
    const axis = ['wider','taller','deeper'].indexOf(k)
    const value: Triple = axis < 0 ? [f,f,f] : [1,1,1]
    if (axis >= 0) value[axis] = f
    return { kind: 'scale', value }
  }
  const bend = match(s, '(twist|bend|扭转|弯曲)\\s*(?:by)?\\s*' + angle)
  if (bend) return () => ({ kind: /bend|弯曲/.test(bend[1]!) ? 'bend' : 'twist', value: Number(bend[2]) })
  const taper = match(s, '(?:taper|收尖|收窄)\\s*(?:to|至|到)?\\s*' + num + '\\s*(%)?')
  if (taper) return () => ({ kind: 'taper', value: Number(taper[1]) / (taper[2] ? 100 : 1) })
}

const aliases: Record<string, string[]> = {
  seat:['座面','坐面','座板','椅面','凳面'], leg:['腿','椅腿','凳腿','桌腿'], foot:['底座'],
  handle:['把手','手柄','提手'], lid:['盖子','壶盖'], spout:['壶嘴'], body:['主体','壶身'],
  base:['底座'], top:['顶板'], knob:['旋钮'], door:['门'], window:['窗','窗户'], shade:['灯罩'],
}

export function instruction(input: string, study: Study, selected: string) {
  const text = input.trim().replace(/[。.!！]$/, '').replace(/\s+/g,' ')
  const hits: { id: string; request: Request }[] = []
  const quoted = text.match(/["“]([^"”]+)["”]/)
  const request = !quoted && parse(text)
  if (request) {
    if (!selected) fail('Select one part or include its name in quotes.')
    return { id: selected, request }
  }
  for (const p of study.parts) {
    const translations = aliases[p.name.toLowerCase()]
    const names = new Set([p.path, p.id, p.name, ...(Array.isArray(translations) ? translations : [])])
    for (const name of names) {
      if (!name || (quoted && name !== quoted[1])) continue
      const key = quoted?.[0] ?? name
      const i = text.toLowerCase().indexOf(key.toLowerCase())
      if (i < 0) continue
      const before = text.slice(0,i), after = text.slice(i + key.length)
      if (!quoted && (/[a-z0-9_.#]$/i.test(before) || /^[a-z0-9_.#]/i.test(after))) continue
      const asked = parse((before + ' ' + after.replace(/^['’]s\b/, '').trim().replace(/^的/,'')).trim())
      if (asked) { hits.push({ id: p.id, request: asked }); break }
    }
  }
  if (hits.length > 1) return fail('Ambiguous target. Select one instance and omit the name, or quote its full path.')
  return hits[0] ?? fail('No exact target or unsupported command. Try one example below.')
}
