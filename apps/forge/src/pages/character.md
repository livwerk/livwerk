<!-- characters; person; animal; bones; skeleton; rig; puppet -->
# Characters: bones, clips, poses, faces


```js
import { ball, film, group, limb, livwerk, play, pose, rig, shot } from "livwerk"

const body = limb("body", { path: [[0, 0.05, 0], [0, 0.25, 0], [0, 0.45, 0]], radius: [0.07, 0.06, 0.05], mat: { color: "#5b8c5a", rough: 0.7 } })
const head = ball("head", { radius: 0.09, mat: { color: "#e8c39e", rough: 0.7 } }).center([0, 0.53, 0])
const worm = group("worm", [body, head])
rig(worm, { low: [0, 0.05, 0], mid: { on: "low", at: [0, 0.25, 0] }, top: { on: "mid", at: [0, 0.45, 0], to: [0, 0.6, 0], hold: head } })
livwerk.clip.wave({ id: "sway", rig: "rig.worm", bones: { mid: { axis: [0, 0, 1], deg: 20 } } })
play(worm, "sway", { loop: true })
pose(worm, { top: { front: 25, spin: 30 } }, { at: 1, for: 0.3, hold: 0.5 })
film({ size: [640, 360] })
shot(2, { look: worm, frame: "full" })
```

## play: clips, layers, poses, faces
<!-- walk; run; dance; expression; the cat walks; an animal walks -->

```
play(hero, "walk", { at, for, loop: true | 3, speed, fade: 0.25, hold })     the next play fades over this one
play(hero, "wave", { at: 1, for: 2, loop: true, layer: "arms" })             on top of it; bones: "armR" limits it, add: true adds
play(hero, { 0: "idle", 1: "walk", 3: "run" }, { by: [[0, 0], [2, 3]] })     blend by a value over time
pose(hero, { armR: { up: 70 } }, { at, for, hold })    degrees the bone's tip swings toward; spin about itself
face(hero, { smile: 1 }, { at, for })                  shapes from livwerk.shapekey.make
```

- hold: how long the end stays, true or seconds. Bones in hold: ride without bending.
- Clips: livwerk.clip.gait (walk), clip.wave, clip.make, or those of an imported model. A clip made for another skeleton is refitted by bone names.
- Clothes: rig(hero, bones, { wear: [shirt] }) makes them bend exactly like the body below. Buttons, badges and flowers: attach(badge, body) keeps them on the moving skin.
- Walking in place: move the piece with go at the speed clip.gait returns.

## act: look, reach, grab, wave, blink, jump, sway
<!-- look at; reach for; wave; smile; blink; tilt the head; nod; eyelids; close the eyes; turn the head -->

```
hero.lookAt(cup, { at: 0.5, hold: 2 })         head and neck turn, bones called eye… first; most: 70 degrees
hero.reach(cup, { at, for, hand: "L", hold })  hand finds the target even when both move; pull: 1 leans the body in
hero.reach("here", { hand: ["footL", "footR"] })   feet stay put while the body moves
hero.grab(cup, { at: 1 })  hero.release(cup, { at: 3 })   held before the chest (carry: false leaves the arm free), then falls
hero.wave({ at, hand: "L", times: 3 })   hero.smile({ at })   hero.blink({ at, every: 3 })
hero.jump({ at, height: 0.3, to: { front: 0.4 } })   crouches first, squashes on landing; squash: 0 to 0.4
hero.tilt({ at, to: "left" })  hero.shake({ at })  hero.peck(seed, { at })   head to one side; shake off water; pick at it
hero.grab(twig, { at, hand: "mouth" })   bows down, carries it in the beak; needs a bone called beak or mouth, from head to tip
hero.sway(["earL", "tail1"], { beat: 2.8, damp: 0.35 })   those bones trail behind every movement and swing back
```

- Bones are found by name: hips, chest, neck, head, upperArmL, handL, footL, eyeL; L and R are the character's own sides when placed that way.
- keys(hero, { stretch: [[0, 1], [0.2, 0.8]] }) squashes without losing volume.
- Out of reach: the film's issues say by how much and when.
