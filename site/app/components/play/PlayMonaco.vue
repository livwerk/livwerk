<script setup lang="ts">
import { effectScope } from 'vue'
import { useDebounceFn } from '@vueuse/core'
import type * as Api from '~/lib/editor/monaco'
import { packagePaths } from '~/lib/source/packages'
import { scan } from '~/lib/source/scan'
import { useProject } from '~/stores/project'
import { usePrefs } from '~/stores/prefs'
import { useRun } from '~/stores/run'

const files = useProject()
const run = useRun()
const prefs = usePrefs()
const { t } = useI18n()
const mode = useColorMode()
const { marks } = useMarks()
const host = ref<HTMLElement>()
const ready = ref(false)

let api: typeof Api
let editor: Api.monaco.editor.IStandaloneCodeEditor
let knobs: Api.monaco.editor.IEditorDecorationsCollection
let flash: Api.monaco.editor.IEditorDecorationsCollection
const views = new Map<string, Api.monaco.editor.ICodeEditorViewState | null>()
const drops: { dispose(): void }[] = []
let shown = ''

function show(path: string) {
  if (shown === path && editor.getModel() && !editor.getModel()!.isDisposed()) return
  if (shown) views.set(shown, editor.saveViewState())
  const model = api.monaco.editor.getModel(api.toUri(path))
  editor.setModel(model)
  shown = path
  const view = views.get(path)
  if (view) editor.restoreViewState(view)
  tint()
}

function tint() {
  const model = editor.getModel()
  if (!model || !/\.m?js$/.test(shown)) return knobs.clear()
  knobs.set(scan(model.getValue()).map((k) => {
    const [a, b] = [model.getPositionAt(k.from), model.getPositionAt(k.to)]
    return { range: new api.monaco.Range(a.lineNumber, a.column, b.lineNumber, b.column), options: { inlineClassName: 'knob', stickiness: 1 } }
  }))
}
const tintSoon = useDebounceFn(tint, 150)

function pin() {
  for (const m of api.monaco.editor.getModels()) {
    const path = api.toPath(m.uri)
    const mine = marks.value.filter((k) => k.file === path && k.line <= m.getLineCount())
    api.monaco.editor.setModelMarkers(m, 'run', mine.map((k) => ({
      severity: k.level === 'error' ? api.monaco.MarkerSeverity.Error : api.monaco.MarkerSeverity.Warning,
      message: k.hint ? `${k.text}\n${k.hint}` : k.text,
      startLineNumber: k.line,
      endLineNumber: k.line,
      startColumn: k.column ?? (m.getLineFirstNonWhitespaceColumn(k.line) || 1),
      endColumn: m.getLineMaxColumn(k.line),
    })))
  }
}

function jump() {
  const s = run.spot
  if (!s || s.file !== shown) return
  const line = Math.min(s.line, editor.getModel()?.getLineCount() ?? 1)
  editor.revealLineInCenterIfOutsideViewport(line)
  if (s.focus) {
    editor.setPosition({ lineNumber: line, column: s.column ?? 1 })
    editor.focus()
  }
  flash.set([{ range: new api.monaco.Range(line, 1, line, 1), options: { isWholeLine: true, className: 'line-hit', marginClassName: 'line-hit' } }])
}

const bindings = effectScope()

onMounted(async () => {
  await document.fonts.load('13px "Commit Mono"').catch(() => null)
  api = await import('~/lib/editor/monaco')
  if (!host.value) return
  api.paint(mode.value === 'dark')
  api.syncModels(files.project.files)
  api.setPackages(packagePaths(files.project.files))
  editor = api.monaco.editor.create(host.value, {
    model: null,
    theme: 'site',
    automaticLayout: true,
    fontFamily: '"Commit Mono", ui-monospace, Consolas, monospace',
    fontSize: prefs.saved.fontSize,
    lineHeight: 1.65,
    minimap: { enabled: false },
    scrollBeyondLastLine: false,
    wordWrap: prefs.saved.wrap ? 'on' : 'off',
    padding: { top: 10, bottom: 10 },
    lineNumbersMinChars: 3,
    lineDecorationsWidth: 6,
    glyphMargin: false,
    folding: true,
    renderLineHighlight: 'line',
    overviewRulerBorder: false,
    fixedOverflowWidgets: true,
    'semanticHighlighting.enabled': false,
    unicodeHighlight: { ambiguousCharacters: false },
    stickyScroll: { enabled: false },
    bracketPairColorization: { enabled: false },
    suggest: { showWords: false },
    ariaLabel: t('editor.label'),
    scrollbar: { verticalScrollbarSize: 10, horizontalScrollbarSize: 10 },
  })
  knobs = editor.createDecorationsCollection()
  flash = editor.createDecorationsCollection()
  editor.addAction({ id: 'run-now', label: t('play.run'), keybindings: [api.monaco.KeyMod.CtrlCmd | api.monaco.KeyCode.Enter], run: () => void run.start() })
  drops.push(
    editor.onDidChangeModelContent((e) => {
      const model = editor.getModel()
      if (!model) return
      const text = model.getValue()
      tintSoon()
      if (files.project.files[shown] === text) return
      files.write(shown, text)
      if (prefs.saved.auto) run.soon()
      else run.stale = true
    }),
    editor.onDidChangeCursorSelection((e) => e.source === 'keyboard' || e.source === 'mouse' ? flash.clear() : undefined),
    api.monaco.editor.registerEditorOpener({
      openCodeEditor(_, uri, at) {
        const path = api.toPath(uri)
        if (!files.show(path)) return false
        nextTick(() => {
          const pos = at && ('startLineNumber' in at ? { lineNumber: at.startLineNumber, column: at.startColumn } : at)
          if (pos) {
            editor.setPosition(pos)
            editor.revealPositionInCenter(pos)
          }
          editor.focus()
        })
        return true
      },
    }),
  )
  show(files.active)
  pin()
  jump()
  ready.value = true

  bindings.run(() => {
    watch(() => run.types, (l) => api.setLibs(l), { immediate: true })
    watch(() => files.project.files, (f) => {
      api.syncModels(f)
      api.setPackages(packagePaths(f))
      show(files.active)
      pin()
    }, { deep: true, flush: 'post' })
    watch(() => files.epoch, () => views.clear())
    watch(() => files.active, show, { flush: 'post' })
    watch(marks, pin)
    watch(() => run.spot, () => nextTick(jump))
    watch(() => mode.value, (m) => nextTick(() => api.paint(m === 'dark')))
    watch(() => [prefs.saved.wrap, prefs.saved.fontSize] as const, ([wrap, fontSize]) => editor.updateOptions({ wordWrap: wrap ? 'on' : 'off', fontSize }))
  })
})

onBeforeUnmount(() => {
  drops.forEach((d) => d.dispose())
  editor?.dispose()
  api?.monaco.editor.getModels().forEach((m) => m.dispose())
})
</script>

<template>
  <div class="relative h-full min-h-0 bg-(--sheet)">
    <div ref="host" class="absolute inset-0" />
    <p v-if="!ready" class="p-4 text-sm text-muted">{{ t('editor.loading') }}</p>
  </div>
</template>
