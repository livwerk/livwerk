interface Edit {
  i: number
  end: number
  value: string[]
  incoming: boolean
}

export interface Piece {
  before: string
  mine: string
  theirs: string
  offset: number
  line: number
  column?: number
  context?: string
}

function split(s: string) {
  const lines = s.split('\n')
  if (!lines[lines.length - 1]) lines.pop()
  return lines.map((line, i) => i === lines.length - 1 && !s.endsWith('\n') ? line : line + '\n')
}

function changes(a: string[], b: string[], incoming: boolean) {
  let first = 0
  let h = a.length
  let w = b.length
  while (first < Math.min(h, w) && a[first] === b[first]) first++
  while (Math.min(h, w) > first && a[h - 1] === b[w - 1]) h--, w--
  const out: Edit[] = []
  const add = (i: number, end: number, j: number, stop: number) => {
    if (end - i === stop - j) {
      for (; i < end; i++, j++) {
        if (a[i] !== b[j]) out.push({ i, end: i + 1, value: [b[j]!], incoming })
      }
    } else out.push({ i, end, value: b.slice(j, stop), incoming })
  }
  if (first === h || first === w || (h - first + 1) * (w - first + 1) > 1500000) {
    add(first, h, first, w)
    return out
  }
  const width = w - first + 1
  const dp = new Uint32Array(width * (h - first + 1))
  const at = (i: number, j: number) => (i - first) * width + j - first
  for (let i = h - 1; i >= first; i--) {
    for (let j = w - 1; j >= first; j--) {
      const k = at(i, j)
      dp[k] = a[i] === b[j] ? 1 + dp[k + width + 1]! : Math.max(dp[k + width]!, dp[k + 1]!)
    }
  }
  let i = first
  let j = first
  while (i < h || j < w) {
    const x = i
    const y = j
    while (i < h || j < w) {
      if (i < h && j < w && a[i] === b[j]) break
      if (j === w || (i < h && dp[at(i + 1, j)]! >= dp[at(i, j + 1)]!)) i++
      else j++
    }
    add(x, i, y, j)
    i++
    j++
  }
  return out
}

function literals(line: string) {
  return [...line.matchAll(/"(?:[^"\\\n]|\\.)*"|'(?:[^'\\\n]|\\.)*'|\b(?:true|false|null|(?:\d+\.?\d*|\.\d+)(?:e[+-]?\d+)?)\b/gi)]
}

function detail(p: Piece): Piece[] {
  const parts = [p.before, p.mine, p.theirs]
  if (parts.some(s => s.length > 4096 || s.slice(0, -1).includes('\n'))) return [p]
  const [old, mine, theirs] = parts.map(literals)
  if (!old?.length || !mine || !theirs || mine.length !== old.length || theirs.length !== old.length) return [p]
  const gaps = (s: string, list: RegExpMatchArray[]) => {
    let from = 0
    const text = list.map(m => {
      const val = s.slice(from, m.index)
      from = m.index! + m[0].length
      return val
    })
    return JSON.stringify([...text, s.slice(from)])
  }
  const mask = gaps(p.before, old)
  if (mask !== gaps(p.mine, mine) || mask !== gaps(p.theirs, theirs)) return [p]
  return old.flatMap((m, i) => {
    const before = m[0]
    const left = mine[i]!
    const right = theirs[i]![0]
    if (right === before || left[0] === right) return []
    return [{ line: p.line, before, mine: left[0], theirs: right, context: p.mine,
      column: left.index! + 1, offset: p.offset + left.index! }]
  })
}

export function pieces(base: string, ours: string, incoming: string) {
  const src = split(base)
  const list = [...changes(src, split(ours), false), ...changes(src, split(incoming), true)]
    .sort((a, b) => a.i - b.i || a.end - b.end)
  const out: Piece[] = []
  let cursor = 0
  let line = 1
  let offset = 0
  let k = 0
  while (k < list.length) {
    const start = list[k]!.i
    let end = list[k]!.end
    const group = [list[k++]!]
    while (k < list.length) {
      const next = list[k]!
      if (next.i > end || (next.i === end && !(next.i === start && next.end === end))) break
      end = Math.max(end, next.end)
      group.push(next)
      k++
    }
    const replace = (incoming: boolean) => {
      let idx = start
      const value: string[] = []
      for (const item of group) {
        if (item.incoming !== incoming) continue
        value.push(src.slice(idx, item.i).join(''), item.value.join(''))
        idx = item.end
      }
      return value.join('') + src.slice(idx, end).join('')
    }
    line += start - cursor
    offset += src.slice(cursor, start).join('').length
    const mine = replace(false)
    const theirs = replace(true)
    const before = src.slice(start, end).join('')
    if (before !== theirs && mine !== theirs) out.push(...detail({ mine, theirs, before, offset, line }))
    offset += mine.length
    line += split(mine).length
    cursor = end
  }
  return out
}
