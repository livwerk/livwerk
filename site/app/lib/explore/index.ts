import { queryPart, type ExploreInput } from './query'
import { variants, variantProject, type Strength } from './variants'

export { queryPart, variants, variantProject }
export type { ExploreInput, Details } from './query'
export type { Variant, Strength } from './variants'

export function topic(question: string): 'Variants' | 'Impact' | 'Resize' | 'Links' | 'Controls' | 'Why' | undefined {
  if (/variant|design|alternative|option|style|变体|方案|设计/i.test(question)) return 'Variants'
  if (/impact|affect|remov|break|delet|if I|what changes|影响|删|后果/i.test(question)) return 'Impact'
  if (/size|dimension|grow|wid|height|depth|tall|larg|scale|radius|thick|diameter|尺寸|大小|高|宽|长|厚|半径/i.test(question)) return 'Resize'
  if (/depend|link|attach|connect|parent|child|uses|support|依赖|关联|连接/i.test(question)) return 'Links'
  if (/control|param|value|driv|knob|变量|控制|参数/i.test(question)) return 'Controls'
  if (/why|where|source|made|generat|origin|怎么来|为什么|原因|来源|生成/i.test(question)) return 'Why'
}

export function explore(input: ExploreInput & { strength?: Strength; variant?: string; question?: string }) {
  try {
    const answer = queryPart(input)
    const focus = topic(input.question ?? '')
    try {
      const choices = variants(input,input.strength)
      const draft = input.variant ? variantProject(input,input.variant,input.strength) : undefined
      return { ok:true, focus, answer, choices, draft, requiresSceneCheck:true } as const
    } catch (e) {
      return { ok:true, focus, answer, choices:[], blocked:String(e), requiresSceneCheck:true } as const
    }
  } catch (e) {
    return { ok:false, error:String(e) } as const
  }
}
