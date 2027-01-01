import { parse, type Pattern, type Statement, type ModuleDeclaration } from 'acorn'

const builtins = ['Math', 'Date', 'console', 'performance', 'queueMicrotask']

export const scopeModule = `export let bindings, meta, begin, ${builtins.join(', ')};
export function connect(api, standard, hook, start) {
  if (bindings) throw Error('Module scope already initialized');
  bindings = api;
  meta = hook;
  begin = start;
  ({ ${builtins.join(', ')} } = standard);
}`

export function broken(code: string): { text?: string; line?: number; column?: number } {
  try {
    parse(code, { ecmaVersion: 'latest', sourceType: 'module' })
    return {}
  } catch (e) {
    const { message, loc } = e as SyntaxError & { loc?: { line: number; column: number } }
    return { text: message.replace(/ \(\d+:\d+\)$/, ''), ...(loc && { line: loc.line, column: loc.column + 1 }) }
  }
}

export function standardImports(code: string, url: string): string {
  const needed = new Set(builtins.filter(name => code.includes(name)))
  if (!needed.size) return ''
  const bind = (pattern: Pattern) => {
    switch (pattern.type) {
      case 'Identifier': needed.delete(pattern.name); break
      case 'RestElement': bind(pattern.argument); break
      case 'AssignmentPattern': bind(pattern.left); break
      case 'ArrayPattern': for (const item of pattern.elements) if (item) bind(item); break
      case 'ObjectPattern': for (const item of pattern.properties) bind(item.type === 'RestElement' ? item : item.value as Pattern); break
    }
  }
  const declared = (node: Statement | ModuleDeclaration) => {
    switch (node.type) {
      case 'ImportDeclaration': for (const spec of node.specifiers) bind(spec.local); break
      case 'VariableDeclaration': for (const decl of node.declarations) bind(decl.id); break
      case 'ClassDeclaration': case 'FunctionDeclaration': if (node.id) bind(node.id); break
      case 'ExportNamedDeclaration': if (node.declaration) declared(node.declaration); break
      case 'ExportDefaultDeclaration': if ((node.declaration.type === 'FunctionDeclaration' || node.declaration.type === 'ClassDeclaration') && node.declaration.id) bind(node.declaration.id); break
    }
  }
  for (const item of parse(code, { ecmaVersion: 'latest', sourceType: 'module' }).body) declared(item)
  return needed.size ? '\nimport { ' + [...needed].join(', ') + ' } from ' + JSON.stringify(url) + ';' : ''
}
