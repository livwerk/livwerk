import { kernelOf, make } from './samples'

const cli = process.env.LIVWERK_CLI || 'livwerk'
console.log(make('villa', cli, process.argv[2] ? '' : kernelOf(cli), process.argv[2]))
