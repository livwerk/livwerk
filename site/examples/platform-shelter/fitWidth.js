import { scene } from "livwerk"

export function fitWidth(room, Factory, param) {
  if (typeof param !== 'string' || !param) throw new Error('Specify the width parameter')
  const info = scene.describe(Factory, { param })
  const spec = info.params?.[param]
  if (spec?.type !== 'number' || spec.unit !== 'm') {
    throw new Error(info.name + '.' + param + ' must be measured in meters')
  }
  return room.fit(({ width }) => {
    const { min = 0, max = Infinity } = spec
    if (width < min || width > max) {
      throw new Error(info.name + '.' + param + ' opening ' + width + ' m outside ' + min + '–' + max + ' m')
    }
    return Factory.derive({ [param]: width })()
  })
}
