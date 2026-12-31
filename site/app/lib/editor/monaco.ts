import * as monaco from 'monaco-editor/editor'
import 'monaco-editor/features/register.all'
import 'monaco-editor/languages/definitions/javascript/register'
import 'monaco-editor/languages/definitions/typescript/register'
import 'monaco-editor/languages/definitions/markdown/register'
import 'monaco-editor/languages/features/json/register'
import * as ts from 'monaco-editor/languages/features/typescript/register'
import EditorWorker from 'monaco-editor/editor/editor.worker?worker'
import JsonWorker from 'monaco-editor/language/json/json.worker?worker'
import TsWorker from 'monaco-editor/language/typescript/ts.worker?worker'

export { monaco }

const ROOT = 'file:///'

self.MonacoEnvironment = {
  getWorker(_: string, label: string) {
    if (label === 'typescript' || label === 'javascript') return new TsWorker()
    return label === 'json' ? new JsonWorker() : new EditorWorker()
  },
}

const options: ts.CompilerOptions = {
  target: ts.ScriptTarget.ESNext,
  module: ts.ModuleKind.ESNext,
  moduleResolution: ts.ModuleResolutionKind.NodeJs,
  moduleDetection: 3,
  allowJs: true,
  checkJs: false,
  allowNonTsExtensions: true,
  allowImportingTsExtensions: true,
  noEmit: true,
  lib: ['esnext'],
  baseUrl: ROOT,
}

for (const side of [ts.javascriptDefaults, ts.typescriptDefaults]) {
  side.setCompilerOptions(options)
  side.setEagerModelSync(true)
  side.setDiagnosticsOptions({ noSemanticValidation: true, noSuggestionDiagnostics: true, noSyntaxValidation: false })
}

export function setPackages(paths: Record<string, string[]>) {
  ts.javascriptDefaults.setCompilerOptions({ ...options, paths })
}

export function setLibs(libs: { path: string; text: string }[]) {
  const types = libs.map((l, i) => ({ filePath: `${ROOT}.kit/${i}.d.ts`, content: l.text }))
  ts.javascriptDefaults.setExtraLibs(types)
  ts.typescriptDefaults.setExtraLibs(types)
}

function css(name: string) {
  const v = getComputedStyle(document.documentElement).getPropertyValue(name).trim()
  return /^#[\da-f]{3}$/i.test(v) ? '#' + [...v.slice(1)].map((c) => c + c).join('') : v
}

export function paint(dark: boolean) {
  const hex = (name: string) => css(name).replace('#', '')
  const rule = (token: string, name: string) => ({ token, foreground: hex(name) })
  monaco.editor.defineTheme('site', {
    base: dark ? 'vs-dark' : 'vs',
    inherit: true,
    rules: [
      rule('', '--ui-text'),
      rule('number', '--code-token-constant'),
      rule('string', '--code-token-string'),
      rule('comment', '--code-token-comment'),
      rule('keyword', '--code-token-keyword'),
      rule('delimiter', '--code-token-punctuation'),
      rule('type.identifier', '--ui-text'),
      rule('regexp', '--code-token-string'),
    ],
    colors: {
      'editor.background': css('--sheet'),
      'editor.foreground': css('--ui-text'),
      'editorLineNumber.foreground': css('--ui-text-dimmed'),
      'editorLineNumber.activeForeground': css('--ui-text-highlighted'),
      'editor.lineHighlightBackground': css('--ui-bg-muted') + '80',
      'editor.lineHighlightBorder': '#00000000',
      'editor.selectionBackground': css('--mark') + (dark ? '40' : '8c'),
      'editor.inactiveSelectionBackground': css('--mark') + (dark ? '26' : '55'),
      'editorCursor.foreground': css('--ui-text-highlighted'),
      'editorIndentGuide.background1': css('--ui-border-muted'),
      'editorIndentGuide.activeBackground1': css('--ui-border-accented'),
      'editorWidget.background': css('--ui-bg'),
      'editorWidget.border': css('--ui-border-accented'),
      'editorHoverWidget.background': css('--ui-bg'),
      'editorHoverWidget.border': css('--ui-border-accented'),
      'editorSuggestWidget.background': css('--ui-bg'),
      'editorSuggestWidget.border': css('--ui-border-accented'),
      'editorSuggestWidget.selectedBackground': css('--ui-bg-accented'),
      'editorSuggestWidget.selectedForeground': css('--ui-text-highlighted'),
      'editorSuggestWidget.highlightForeground': css('--ui-text-highlighted'),
      'focusBorder': css('--ui-border-accented'),
      'widget.shadow': '#00000026',
      'scrollbarSlider.background': css('--ui-border-accented') + '66',
    },
  })
  monaco.editor.setTheme('site')
}

export const toUri = (path: string) => monaco.Uri.file('/' + path)
export const toPath = (uri: monaco.Uri) => uri.path.replace(/^\//, '')

const kinds: Record<string, string> = { js: 'javascript', mjs: 'javascript', ts: 'typescript', json: 'json', lock: 'json', md: 'markdown' }

export const langOf = (path: string) => kinds[path.split('.').pop() ?? ''] ?? 'plaintext'

export function syncModels(files: Record<string, string>) {
  const want = new Set(Object.keys(files).map((p) => toUri(p).toString()))
  for (const m of monaco.editor.getModels()) if (m.uri.scheme === 'file' && !m.uri.path.startsWith('/.kit/') && !want.has(m.uri.toString())) m.dispose()
  for (const [path, text] of Object.entries(files)) {
    const uri = toUri(path)
    const model = monaco.editor.getModel(uri)
    if (!model) monaco.editor.createModel(text, langOf(path), uri).updateOptions({ tabSize: 2, insertSpaces: true, bracketColorizationOptions: { enabled: false, independentColorPoolPerBracketType: false } })
    else if (model.getValue() !== text) {
      model.pushStackElement()
      model.pushEditOperations([], [{ range: model.getFullModelRange(), text }], () => null)
      model.pushStackElement()
    }
  }
}
