import { copyFile, mkdir, readFile } from 'node:fs/promises'
import { join, resolve } from 'node:path'
import pkg from './package.json'

const root = resolve(import.meta.dir, '..')
const platform = process.platform + '-' + process.arch
if (!Object.hasOwn(pkg.optionalDependencies, '@livwerk/' + platform)) throw Error('No release configuration for ' + platform)
const toml = await readFile(join(root, 'apps/forge/Cargo.toml'), 'utf8')
if (toml.match(/^version = "([^"]+)"/m)?.[1] !== pkg.version) throw Error('Engine and npm versions do not match')
const tree = await Bun.$`cargo tree --locked -p livwerk-node --prefix none`.cwd(root).text()
if (/^(v8|engine-jshost) /m.test(tree)) throw Error('Native addon must not embed V8')
const metadata = await Bun.$`cargo metadata --locked --format-version 1 --no-deps`.cwd(root).json()
const folder = join(import.meta.dir, 'native', platform)
const artifact = process.platform === 'win32' ? 'livwerk_node.dll' : process.platform === 'linux' ? 'liblivwerk_node.so' : 'liblivwerk_node.dylib'
await Bun.$`cargo build --locked --release -p livwerk-node`.cwd(root)
await mkdir(folder, { recursive: true })
await copyFile(join(metadata.target_directory, 'release', artifact), join(folder, 'livwerk.node'))
