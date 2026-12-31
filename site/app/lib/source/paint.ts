import { parser as base } from '@lezer/javascript'
import { highlightTree, tagHighlighter, tags } from '@lezer/highlight'
import { type Knob, scan } from './scan'

export interface Bit {
  text: string
  look?: string
  knob?: Knob
}

const looks = tagHighlighter([
  { tag: [tags.number, tags.bool], class: 'constant' },
  { tag: tags.string, class: 'string' },
  { tag: tags.comment, class: 'comment' },
  { tag: [tags.keyword, tags.modifier], class: 'keyword' },
  { tag: [tags.function(tags.variableName), tags.function(tags.propertyName)], class: 'function' },
  { tag: tags.punctuation, class: 'punctuation' },
])

export function paintLines(src: string): Bit[][] {
  const cuts: { from: number; to: number; look?: string; knob?: Knob }[] = []
  const knobs = scan(src).sort((a, b) => a.from - b.from)
  highlightTree(base.parse(src), looks, (from, to, look) => {
    if (!knobs.some((k) => from < k.to && to > k.from)) cuts.push({ from, to, look })
  })
  for (const knob of knobs) cuts.push({ from: knob.from, to: knob.to, knob })
  cuts.sort((a, b) => a.from - b.from)
  const lines: Bit[][] = [[]]
  const put = (text: string, bit: Omit<Bit, 'text'> = {}) => {
    text.split('\n').forEach((t, i) => {
      if (i) lines.push([])
      if (t) lines.at(-1)!.push({ text: t, ...bit })
    })
  }
  let at = 0
  for (const c of cuts) {
    put(src.slice(at, c.from))
    put(src.slice(c.from, c.to), { look: c.look, knob: c.knob })
    at = c.to
  }
  put(src.slice(at))
  while (lines.length && !lines.at(-1)!.length) lines.pop()
  return lines
}
