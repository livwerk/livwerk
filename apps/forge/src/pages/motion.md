<!-- animation; animate; move; moving -->
# Motion: animate anything on one timeline

```js
import { ball, box, film, go, keys, shot } from "livwerk"

const floor = box("floor", { size: [2, 0.02, 1], mat: { color: "#b98a5a", rough: 0.6 } })
const hop = ball("hop", { radius: 0.1, mat: { color: "#c8553d", rough: 0.4 } }).on(floor)
go(hop, { at: 0.3, for: 0.8, to: { right: 0.5 }, hop: 0.3 })
keys(hop, { grow: [[1.05, 1], [1.12, [1.2, 0.75, 1.2]], [1.35, 1]] })
film({ size: [640, 360], fps: 24 })
shot(2, { look: floor, from: { left: 20, up: 15 }, frame: "full" })
```

Times are seconds from the start of the film. Without a shot the GLB still carries the animation.
Order at every moment: joint, keys, go, animate; then whatever carries the piece (attach, follow); physics takes over from its start.

## go: move, follow a path, circle, take turns
<!-- jump; hop; turn around; orbit; follow a path; drive a car -->

```
go(piece, { at, for, ease, to: { up: 0.3 } | a spot, spin: 90, lean: { left: 10 }, hop: 0.2, grow: 1.2, pop: true, hide: true })
go(car, { path: road | [[0, 0, 0], [1, 0, 1]], for: 4 })    its front leads; face: false keeps it turned as it was
go(moon, { orbit: 360, about: planet, every: 8 })           one circle every 8 s
go(boat, { to: { up: 0.02 }, every: 3 })                    back and forth forever
go(tiles, { pop: true, stagger: 0.05 })                     one after another
go(chest, { open: { drawer: 1 }, for: 0.5 })                0 closed, 1 fully open; joint: { elbow: 80 } in degrees or meters
```

## turn: which point a piece turns about; nod and blink without bones
<!-- which point does a piece turn about; tilt a piece around a hinge point over time; nod the head and blink; nod; blink; hinge point; eyelids -->

`lean`, `spin` and `grow` use the middle of the bottom; `spin` alone the center, a hung piece its top. Another point: `about: "center"`, `"top"`, `[x, y, z]` or `neck.top`; in `keys` it is the third argument.

```js
import { ball, film, go, group, keys, lathe, shot } from "livwerk"

const green = { color: "#5fa33a", rough: 0.5 }, through = true, eye = [0, 0.14, 0.085]
const skull = ball("skull", { radius: 0.1, mat: green, through }).center([0, 0.1, 0])
const white = ball("eye", { radius: 0.02, mat: { color: "#f4efe0", rough: 0.1 }, through }).center(eye)
const lid = lathe("lid", { profile: [[0, 0], [0.022, 0], [0.016, 0.016], [0, 0.022]], curve: true, mat: green, through }).at(eye, { lean: { back: 50 } })
const head = group("head", [skull, white, lid])
keys(head, { lean: [[0, { front: 0 }], [0.3, { front: 20 }], [0.6, { front: 0 }]] }, { about: [0, 0.02, 0] })
go(lid, { at: 1, for: 0.1, lean: { front: 100 }, about: eye })
go(lid, { at: 1.2, for: 0.1, lean: { back: 100 }, about: eye })
film()
shot(1.6, { look: head })
```

## keys: values at moments, for one property each
<!-- blink a light; change color over time; melt into something else; grow along -->

```
keys(piece, { to, spin, lean, grow: [[0, 1], [0.2, [1.2, 0.8, 1.2]]], hide, color, rough, metal, glow: [[0, 0], [1, { color: "#ffc27a", power: 4 }]] })
keys(lamp, { joint: { elbow: [[0, 90], [1, 30]] } })   keys(hero, { face: { blink: [[2, 0], [2.08, 1], [2.16, 0]] } })
keys("sun", { power: [[0, 1], [3, 0.2]], color, yaw, pitch })   also "sky" and named lights; power 1 = as set
animate(piece, (t) => ({ to: { up: 0.1 * Math.sin(t) }, spin: 40 * t }))   the same properties from a function of time
draw(line, { at: 0, for: 2 })      a tube or limb grows along itself; other pieces rise from: "bottom"
become(pot, tree, { at: 1, for: 0.8 })   pot melts like clay into tree, shape and colors; tree stays hidden until then
```

Passes smoothly through the values; ease: "linear" or "step" changes that.

## carry: pick up, let go, trail behind, react
<!-- hold in a hand; fly after; when two things touch -->

```
attach(cup, hand.front, { at: 1, snap: 0.2 })    from then on it moves with the hand; attach(cup.back, …) grips by a spot; also hero.bone("handR"), its tip
                                                 on skin, cloth or jelly it rides the surface as it bends
release(cup, { at: 3 })                          falls with the speed it had; fall: false glides to a stop
follow(bee, flower, { lag: 0.3, face: true })    keeps its distance, late by lag
event(2, () => { go(a, { at: 0 }); … })          at inside counts from 2 s
event({ hit: [ball, floor], nth: 1 }, ({ time, point }) => go(dust, { at: 0, pop: true }))
```

Characters with bones and faces: help character.

## check: numbers, strips, first failure
<!-- timeline; nothing moves; when does it happen; why did it fall apart -->

```sh
livwerk ask film.livwerk.js timeline                       # what happens when
livwerk ask film.livwerk.js timeline cup '{from:1,to:2}'   # position, turn, size, speed over time; show: ["joint", "bone:handR", "gap:table"]
livwerk ask film.livwerk.js clashes                        # pieces that cut into each other, first and deepest moment
livwerk ask film.livwerk.js faults                         # physics that blew up: when and who
livwerk ask film.livwerk.js strip strip.png '{from:1,to:2,n:8}'
livwerk ask film.livwerk.js 'scene.when((now) => now.at("ball")[1] < 0.1)'   # first moment, to the millisecond
```
