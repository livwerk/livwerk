import * as T from 'three'
import { type Action, controlFrame, control, frame, origin, xyz, visual } from './change'
import { moving, type View } from './preview'
import type { Trace, Triple, Point } from './trace'

export type Mode = 'Move' | 'Rotate' | 'Scale' | 'Points'
interface Events {
  preview: (a: Action) => void
  live: (a?: Action) => void
  point: (index: number) => void
}
interface Handle { axis?: number; point?: Point }
const colors = ['#e74f50', '#179b65', '#377df1']
const axes = [new T.Vector3(1,0,0), new T.Vector3(0,1,0), new T.Vector3(0,0,1)]
const svg = 'http://www.w3.org/2000/svg'
const V = T.Vector3

export function handles(view: View, p: Trace, mode: Mode, index: number, events: Events) {
  const { canvas, camera, controls, model } = view
  const layer = document.createElementNS(svg, 'svg')
  layer.style.cssText = 'position:absolute;inset:0;width:100%;height:100%;overflow:hidden;pointer-events:none;touch-action:none;user-select:none;filter:drop-shadow(0 1px 2px #0006)'
  canvas.parentElement!.appendChild(layer)
  const mid = origin(p)
  const ray = new T.Raycaster()
  ray.layers.enable(1)
  const abort = new AbortController()
  const { signal } = abort
  const part = model.parts.get(p.id)![0]!
  const local = frame(p.world)
  const planar = mode === 'Points' && p.curve !== 'path'
  const dirs = mode === 'Scale' || planar ? axes.slice(0, planar ? 2 : 3).map(d => d.clone().transformDirection(local)) : axes
  const active = p.points.find(q => q.index === index) ?? p.points[0]
  let dragging: { id: number; move: (e: PointerEvent) => void; end: (ok: boolean) => void } | undefined
  let suppress = false
  const px = (at: T.Vector3) => {
    const v = at.clone().applyMatrix4(camera.matrixWorldInverse)
    return Math.max(camera.near, -v.z) * 2 * Math.tan(camera.fov * Math.PI / 360) / Math.max(1, canvas.clientHeight)
  }
  const project = (at: T.Vector3) => {
    const v = at.clone().project(camera)
    return new T.Vector2((v.x+1)*canvas.clientWidth/2, (1-v.y)*canvas.clientHeight/2)
  }
  const pointer = (e: PointerEvent) => {
    const r = canvas.getBoundingClientRect()
    ray.setFromCamera(new T.Vector2((e.clientX-r.left)*2/r.width-1, 1-(e.clientY-r.top)*2/r.height), camera)
    return ray.ray
  }
  function path(pts: T.Vector3[], color: string, width = 2, handle?: Handle) {
    const line = document.createElementNS(svg, 'polyline')
    line.setAttribute('points', pts.map(v => { const q = project(v); return q.x + ',' + q.y }).join(' '))
    line.setAttribute('stroke', color)
    line.setAttribute('stroke-width', String(width))
    line.setAttribute('fill', 'none')
    if (handle) {
      line.style.cssText = 'pointer-events:stroke;cursor:grab'
      line.addEventListener('pointerdown', e => begin(e, handle))
    }
    layer.appendChild(line)
  }
  function dot(at: T.Vector3, label: string, color: string, handle: Handle) {
    const q = project(at)
    const group = document.createElementNS(svg, 'g')
    group.setAttribute('transform', 'translate(' + q.x + ' ' + q.y + ')')
    group.style.cssText = 'pointer-events:all;cursor:grab'
    group.setAttribute('aria-label', mode + ' ' + label)
    const circle = document.createElementNS(svg, 'circle')
    circle.setAttribute('r', label.length > 2 ? '12' : '10')
    circle.setAttribute('stroke', 'white')
    circle.setAttribute('stroke-width', '1.5')
    circle.setAttribute('fill', color)
    const text = document.createElementNS(svg, 'text')
    text.style.cssText = 'fill:white;text-anchor:middle;font:bold 10px sans-serif;pointer-events:none'
    text.setAttribute('y', '3.4')
    text.textContent = label
    group.append(circle, text)
    group.addEventListener('pointerdown', e => begin(e, handle))
    layer.appendChild(group)
  }
  function paint(action?: Action) {
    layer.replaceChildren()
    const point = action?.kind === 'point' ? action.point : active
    let center = mid.clone()
    if (mode === 'Points') {
      if (!point) return
      center = control(p, point)
      const pts = p.points.map(q => q.index === point.index ? point : q)
      if (pts.length === p.count) path(pts.map(q => control(p,q)), '#f8b135')
      for (const q of pts) if (q.index !== point.index) dot(control(p,q), String(q.index+1), '#4b5563', {point:q})
    }
    if (action?.kind === 'move') center.applyMatrix4(visual(p, action))
    if (center.clone().project(camera).z > 1) return
    const size = px(center) * 68
    dirs.forEach((d,i) => {
      const h = {axis:i, point:mode === 'Points' ? point : undefined}
      const color = colors[i]!
      let end = center.clone().addScaledVector(d,size)
      if (mode === 'Rotate') {
        const start = axes[(i+1)%3]!.clone().multiplyScalar(size)
        const pts = Array.from({length:65}, (_,j) => start.clone().applyAxisAngle(d, j*Math.PI/32).add(center))
        path(pts, color, 3, h)
        end = pts[9]!
      } else {
        if (project(end).distanceTo(project(center)) < 21) return
        path([center,end],color,3,h)
      }
      dot(end,'XYZ'[i]!,color,h)
    })
    dot(center, mode === 'Points' && point ? String(point.index+1) : mode === 'Scale' ? '×' : mode === 'Rotate' ? '↻' : '+', '#202428', mode === 'Points' ? {point} : {})
  }
  const repaint = () => { if (!dragging) paint() }
  function begin(e: PointerEvent, h: Handle) {
    if (dragging || e.button !== 0 || !e.isPrimary) return
    e.preventDefault()
    e.stopImmediatePropagation()
    const {point, axis} = h
    const center = point ? control(p,point) : mid
    const d = axis === undefined ? null : dirs[axis]!
    const n = camera.getWorldDirection(new V())
    const planeN = planar ? axes[2]!.clone().transformDirection(local) : n
    const plane = new T.Plane().setFromNormalAndCoplanarPoint(planeN, center)
    const start = pointer(e).intersectPlane(plane,new V())
    const direction = d && project(center.clone().addScaledVector(d,px(center)*10)).sub(project(center)).multiplyScalar(.1)
    const anchor = project(center)
    const rect = canvas.getBoundingClientRect()
    const v0 = new T.Vector2(e.clientX-rect.left, e.clientY-rect.top).sub(anchor)
    const enabled = controls.enabled, spinning = controls.autoRotate
    const owner = e.target instanceof SVGElement ? layer : canvas
    if (!owner.isConnected) return
    owner.setPointerCapture(e.pointerId)
    controls.enabled = controls.autoRotate = false
    let action: Action | undefined
    let ghost: ReturnType<typeof moving> | undefined
    dragging = {
      id: e.pointerId,
      move(event) {
        const delta = new T.Vector2(event.clientX-e.clientX, event.clientY-e.clientY)
        if (!action && delta.length() < 3) return
        const k = event.shiftKey ? .1 : 1
        const dist = direction && direction.lengthSq() > .04 ? delta.dot(direction)/direction.lengthSq() : delta.x-delta.y
        if (mode === 'Rotate') {
          const a: Triple = [0,0,0]
          const end = v0.clone().add(delta)
          const side = (d ?? axes[1]!).dot(n)
          const angle = axis === undefined || v0.length() < 14 || Math.abs(side) < .15 ? delta.x-delta.y : Math.atan2(v0.cross(end),v0.dot(end)) * 180/Math.PI * Math.sign(side)
          a[axis ?? 1] = angle*k
          action = {kind:'rotate',value:a}
        } else if (mode === 'Scale') {
          const a: Triple = [1,1,1]
          const f = Math.min(20, Math.max(.02, Math.exp(k*dist/100)))
          if (axis === undefined) a.fill(f)
          else a[axis] = f
          action = {kind:'scale',value:a}
        } else {
          const now = pointer(event).intersectPlane(plane,new V())
          if (!d && (!start || !now || Math.abs(planeN.dot(ray.ray.direction)) < .05)) return
          const v = d ? d.clone().multiplyScalar(px(center)*dist*k) : now!.sub(start!).multiplyScalar(k)
          if (point) {
            const xy = xyz(center.clone().add(v).applyMatrix4(controlFrame(p).invert())).slice(0,point.xy.length)
            if (p.curve === 'profile') xy[0] = Math.max(0, xy[0]!)
            action = {kind:'point',point:{index:point.index,xy}}
          } else action = {kind:'move',value:xyz(v)}
        }
        if (!point) {
          ghost ??= moving(view,p)
          ghost.update(visual(p,action))
        }
        paint(action)
        events.live(action)
      },
      end(ok) {
        dragging = undefined
        controls.enabled = enabled
        controls.autoRotate = spinning
        if (owner.hasPointerCapture(e.pointerId)) owner.releasePointerCapture(e.pointerId)
        ghost?.dispose()
        events.live()
        repaint()
        if (point && ok) events.point(point.index)
        if (ok && action) {
          if (owner === canvas) {
            const prevent = (click: MouseEvent) => click.stopImmediatePropagation()
            canvas.addEventListener('click', prevent, { capture:true, once:true })
            setTimeout(() => canvas.removeEventListener('click', prevent, true), 150)
          }
          events.preview(action)
        }
      },
    }
  }
  canvas.addEventListener('pointerdown', e => {
    suppress = false
    if (mode === 'Points' || e.button !== 0 || e.altKey || !e.isPrimary) return
    pointer(e)
    const hit = ray.intersectObject(model.root,true).find(x => x.object.visible && x.object.layers.mask)
    for (let o: T.Object3D | null | undefined = hit?.object; o; o = o.parent) if (o === part) {
      suppress = true
      return begin(e,{})
    }
  },{capture:true,signal})
  canvas.addEventListener('click', e => { if (suppress) e.stopImmediatePropagation() },{capture:true,signal})
  const opts = {capture:true,signal}
  window.addEventListener('pointermove', e => { if (e.pointerId === dragging?.id) dragging.move(e) }, opts)
  for (const name of ['pointerup','pointercancel','lostpointercapture'] as const) window.addEventListener(name,e => {
    if (e.pointerId === dragging?.id) dragging.end(name === 'pointerup')
  },opts)
  window.addEventListener('blur', () => dragging?.end(false),opts)
  window.addEventListener('keydown', e => { if (e.key === 'Escape') dragging?.end(false) },opts)
  controls.addEventListener('change',repaint)
  const observer = new ResizeObserver(repaint)
  observer.observe(canvas)
  paint()
  return () => {
    abort.abort()
    dragging?.end(false)
    controls.removeEventListener('change',repaint)
    observer.disconnect()
    layer.remove()
  }
}
