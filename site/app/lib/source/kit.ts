export interface KitWord {
  label: string
  type: 'function' | 'variable'
  detail: string
}

export function kitWords(libs: { text: string }[]): KitWord[] {
  const out = new Map<string, KitWord>()
  for (const { text } of libs) {
    const module = text.split('declare module "livwerk" {')[1]?.split('declare module "forge"')[0]
    if (!module) continue
    for (const m of module.matchAll(/^(function|var|const|let) ([A-Za-z_$][\w$]*)(.*)$/gm)) {
      const rest = m[3]!.replace(/;?\s*$/, '')
      if (!out.has(m[2]!)) out.set(m[2]!, { label: m[2]!, type: m[1] === 'function' ? 'function' : 'variable', detail: rest.length > 90 ? rest.slice(0, 88) + '…' : rest })
    }
  }
  return [...out.values()]
}
