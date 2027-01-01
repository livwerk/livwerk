import { home, load, type PartCard } from './directory'

export interface Offer {
  name: string
  version: string
  parts: number
  file: string
  text: string
  url: string
}

export async function inspect(input: string, listed: Set<string>) {
  const repo = /^(?:https:\/\/github\.com\/)?([\w-]+\/[\w.-]+?)(?:\.git)?\/?$/.exec(input.trim())?.[1]
  if (!repo) throw new Error('Enter a GitHub repository such as ada/my-parts.')
  const reply = await fetch('https://api.github.com/repos/' + repo + '/commits/HEAD', { headers: { accept: 'application/vnd.github.sha' } })
  if (!reply.ok) throw new Error(reply.status === 403 || reply.status === 429 ? 'GitHub limits anonymous requests. Try again in an hour.' : 'No public repository at github.com/' + repo + '.')
  const commit = (await reply.text()).trim()
  let data: { format?: string; packages?: { cards: PartCard[] }[] }
  try {
    data = await load(repo, commit, 'registry.json') as typeof data
  } catch { throw new Error('No registry.json at the root of ' + repo + '. Run livwerk registry, commit the file and push it.') }
  if (data.format !== 'livwerk.source/1' || !data.packages?.length) throw new Error('registry.json is not a Livwerk registry.')
  const owner = repo.split('/')[0]!.toLowerCase()
  return data.packages.map((pkg): Offer => {
    const { name, version } = pkg.cards[0]!.package
    if (!name.startsWith('@' + owner + '/')) throw new Error(name + ' must be named @' + owner + '/… to match its GitHub owner.')
    const file = 'community/' + name.slice(1) + '.json'
    const text = JSON.stringify({ repository: repo, commit }, null, 2) + '\n'
    const url = listed.has(name)
      ? `https://github.com/${home}/edit/main/${file}`
      : `https://github.com/${home}/new/main?${new URLSearchParams({ filename: file, value: text })}`
    return { name, version, parts: pkg.cards.length, file, text, url }
  })
}
