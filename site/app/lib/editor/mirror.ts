import { type CompletionContext, autocompletion, closeBrackets, closeBracketsKeymap, completeFromList, completionKeymap } from '@codemirror/autocomplete'
import { defaultKeymap, history, historyKeymap, indentWithTab } from '@codemirror/commands'
import { javascript, javascriptLanguage, localCompletionSource } from '@codemirror/lang-javascript'
import { HighlightStyle, bracketMatching, indentOnInput, indentUnit, syntaxHighlighting } from '@codemirror/language'
import { lintGutter, setDiagnostics } from '@codemirror/lint'
import { Compartment, EditorState, StateEffect, StateField } from '@codemirror/state'
import { Decoration, type DecorationSet, EditorView, drawSelection, highlightActiveLine, keymap, lineNumbers } from '@codemirror/view'
import { tags } from '@lezer/highlight'
import { scan } from '../source/scan'
import type { KitWord } from '../source/kit'
import type { Mark } from '~/composables/useMarks'

const colors = HighlightStyle.define([
  { tag: [tags.number, tags.bool, tags.null], color: 'var(--code-token-constant)' },
  { tag: [tags.string, tags.regexp], color: 'var(--code-token-string)' },
  { tag: tags.comment, color: 'var(--code-token-comment)' },
  { tag: [tags.keyword, tags.operatorKeyword, tags.modifier], color: 'var(--code-token-keyword)' },
  { tag: tags.function(tags.variableName), color: 'var(--code-token-function)' },
  { tag: tags.punctuation, color: 'var(--code-token-punctuation)' },
])

const look = EditorView.theme({
  '&': { height: '100%', backgroundColor: 'var(--sheet)', color: 'var(--ui-text)' },
  '.cm-scroller': { fontFamily: 'var(--font-mono)', lineHeight: '1.6' },
  '.cm-gutters': { backgroundColor: 'var(--sheet)', color: 'var(--ui-text-dimmed)', border: '0' },
  '.cm-activeLine, .cm-activeLineGutter': { backgroundColor: 'color-mix(in srgb, var(--ui-bg-muted) 60%, transparent)' },
  '&.cm-focused': { outline: 'none' },
  '.cm-cursor': { borderLeftColor: 'var(--ui-text-highlighted)', borderLeftWidth: '2px' },
  '.cm-selectionBackground, &.cm-focused .cm-selectionBackground': { backgroundColor: 'color-mix(in srgb, var(--mark) 55%, transparent) !important' },
  '.cm-tooltip': { backgroundColor: 'var(--ui-bg)', border: '1px solid var(--ui-border-accented)', color: 'var(--ui-text)' },
  '.cm-tooltip-autocomplete ul li[aria-selected]': { backgroundColor: 'var(--ui-bg-accented)', color: 'var(--ui-text-highlighted)' },
})

const setHit = StateEffect.define<number | null>()

function build(state: EditorState, hit: number | null) {
  const list = scan(state.doc.toString()).map((k) => Decoration.mark({ class: 'knob' }).range(k.from, k.to))
  if (hit && hit <= state.doc.lines) list.push(Decoration.line({ class: 'line-hit' }).range(state.doc.line(hit).from))
  return Decoration.set(list, true)
}

const paint = StateField.define<{ hit: number | null; set: DecorationSet }>({
  create: (s) => ({ hit: null, set: build(s, null) }),
  update(v, tr) {
    let hit = v.hit
    for (const e of tr.effects) if (e.is(setHit)) hit = e.value
    if (tr.docChanged) hit = null
    return tr.docChanged || hit !== v.hit ? { hit, set: build(tr.state, hit) } : v
  },
  provide: (f) => EditorView.decorations.from(f, (v) => v.set),
})

export interface Mirror {
  view: EditorView
  open(text: string, script: boolean): void
  sync(text: string): void
  words(list: KitWord[]): void
  marks(list: Mark[]): void
  jump(line: number, focus: boolean): void
}

export function makeMirror(parent: HTMLElement, label: string, onEdit: (text: string) => void, onRun: () => void): Mirror {
  const kit = new Compartment()
  let words: KitWord[] = []
  const kitSource = () => {
    if (!words.length) return []
    const suggest = completeFromList(words)
    return javascriptLanguage.data.of({ autocomplete(context: CompletionContext) {
      const { doc } = context.state
      const before = doc.sliceString(Math.max(0, context.pos - 2048), context.pos)
      if (!/\bimport\s*\{[^}]*$/.test(before)) return null
      const after = doc.sliceString(context.pos, context.pos + 2048)
      if (/^[^}]*\}\s*from\s*['"](?!livwerk['"])/.test(after)) return null
      return suggest(context)
    } })
  }
  const make = (text: string, script: boolean) => EditorState.create({
    doc: text,
    extensions: [
      lineNumbers(),
      lintGutter(),
      history(),
      drawSelection(),
      indentOnInput(),
      indentUnit.of('  '),
      bracketMatching(),
      closeBrackets(),
      highlightActiveLine(),
      autocompletion(),
      keymap.of([{ key: 'Mod-Enter', run: () => (onRun(), true) }, ...closeBracketsKeymap, ...completionKeymap, ...defaultKeymap, ...historyKeymap, indentWithTab]),
      syntaxHighlighting(colors),
      look,
      EditorView.contentAttributes.of({ 'aria-label': label, autocapitalize: 'off', autocorrect: 'off', spellcheck: 'false' }),
      EditorView.updateListener.of((u) => u.docChanged && onEdit(u.state.doc.toString())),
      ...(script ? [javascript(), javascriptLanguage.data.of({ autocomplete: localCompletionSource }), kit.of(kitSource()), paint] : []),
    ],
  })
  const view = new EditorView({ parent, state: make('', false) })
  return {
    view,
    open: (text, script) => view.setState(make(text, script)),
    sync(text) {
      const old = view.state.doc.toString()
      if (old !== text) view.dispatch({ changes: { from: 0, to: old.length, insert: text } })
    },
    words(list) {
      words = list
      view.dispatch({ effects: kit.reconfigure(kitSource()) })
    },
    marks(list) {
      const doc = view.state.doc
      view.dispatch(setDiagnostics(view.state, list.filter((m) => m.line <= doc.lines).map((m) => {
        const line = doc.line(m.line)
        return { from: line.from, to: line.to, severity: m.level === 'error' ? 'error' : 'warning', message: m.hint ? `${m.text}\n${m.hint}` : m.text }
      })))
    },
    jump(n, focus) {
      const line = view.state.doc.line(Math.min(Math.max(n, 1), view.state.doc.lines))
      view.dispatch({ selection: { anchor: line.from }, effects: [EditorView.scrollIntoView(line.from, { y: 'center' }), setHit.of(line.number)] })
      if (focus) view.focus()
    },
  }
}
