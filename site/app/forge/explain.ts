import { locateExport, locateSyntax } from './locate'
import type { Ask, Failure } from './protocol'
import type { Key, Voice } from './say'
import type { ForgeError } from './types'

export async function explain(failure: Failure, ask: Ask, voice: Voice): Promise<ForgeError> {
  const at = failure.at ?? {}
  if (failure.key === 'syntax') {
    if (failure.at?.line) return { message: voice.say('syntax', { text: failure.vars.text ?? voice.say('syntaxPlain') }), ...at }
    const missing = /(?:module|import) ['"]?(.+?)['"]? does not provide an export named:? ['"]?([\w$]+)|import not found: ([\w$]+)/.exec(failure.vars.text ?? '')
    if (missing) {
      const name = (missing[2] ?? missing[3]) as string
      const from = (missing[1] ?? '').replace(/^\/model\//, '')
      const found = await locateExport(ask.files, failure.modules, name, from)
      return { message: voice.say('noExport', { from, name }), ...(found && { file: found.file, line: found.line, column: found.column }) }
    }
    const found = await locateSyntax(ask.files, [...(failure.at ? [failure.at.file] : []), ...failure.modules])
    const text = failure.vars.text || found?.text || voice.say('syntaxPlain')
    return { message: voice.say('syntax', { text }), ...at, ...(found && { file: found.file, line: found.line, column: found.column }) }
  }
  if (failure.crash) {
    const text = failure.vars.text ?? ''
    const key: Key = /call stack|recursion/i.test(text) ? 'tooDeep' : /memory|allocation|unreachable executed: oom/i.test(text) ? 'noMemory' : 'crash'
    return { message: voice.say(key, { text }), hint: voice.say('crashHint'), ...at }
  }
  const { translate } = voice
  const vars = failure.key === 'raw' ? { text: translate(failure.vars.text ?? '') } : failure.vars
  return { message: voice.say(failure.key as Key, vars), ...(failure.hint && { hint: translate(failure.hint) }), ...at }
}
