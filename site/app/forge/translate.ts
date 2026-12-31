import english from './engine/en.json'

const templates = Object.entries(english).map(([key, value]) => ({ key, parts: key.split(/\{\d+\}/), value }))
  .sort((a, b) => Number(!a.parts[0]) - Number(!b.parts[0]) || b.key.length - a.key.length)

export function translator(book: Record<string, string> = {}) {
  const render = (text: string, depth: number): string => {
    if (depth > 5 || !/[\u4e00-\u9fff]/.test(text)) return text
    const prefix = /^(?:[\w.$/@-]+:[ \t]*)+/.exec(text)?.[0]
    if (prefix) {
      const rest = text.slice(prefix.length)
      const result = render(rest, depth + 1)
      if (result !== rest) return prefix + result
    }
    for (const { key, parts, value } of templates) {
      if (key === '缺{1}' && !/^缺(?:零件|素材) /.test(text)) continue
      const head = parts[0] as string
      if (!text.startsWith(head)) continue
      const args = ['']
      let pos = head.length
      for (let i = 1; i < parts.length; i++) {
        const part = parts[i] as string
        const end = i === parts.length - 1 ? text.length - part.length : text.indexOf(part, pos)
        if (end < pos || !text.startsWith(part, end)) break
        args.push(text.slice(pos, end))
        pos = end + part.length
      }
      if (args.length !== parts.length || pos !== text.length) continue
      const target = book[key] || value
      return target.replace(/\{(\d+)\}/g, (_, i: string) => {
        const arg = args[Number(i)] ?? ''
        if (key === '缺{1}') return arg.replace(/零件 /g, 'part:').replace(/素材 /g, 'asset:')
        if (parts[Number(i) - 1]?.endsWith(':') || (key.startsWith('库 ') && i === '3')) return render(arg, depth + 1)
        return arg.replace(/^零件 /, 'part:').replace(/^素材 /, 'asset:').replace(/^入口$/, '.')
      }).replace(/(\d) 毫米/g, '$1 mm').replace(/(\d) 厘米/g, '$1 cm').replace(/(\d) 米/g, '$1 m').replaceAll('、', ', ')
    }
    return text
  }
  return (text: string): string => text.split('\n').map((line) => render(line, 0)).join('\n')
}
