<!-- world; open world; big landscape; fly over -->
# Large worlds: terrain, tiles, streaming

A world is a recipe. Every tile follows from the seed and its position, so one tile can be built alone and still match its neighbors. Origin in the middle, meters.

world(name, { size, cell, step, seed, sea, ground, ways, kinds, cover, sites, fill, start })
size is cell times a power of two: 1024, 2048, 4096 with cell 128. step: vertex spacing nearby.

livwerk run file --out out             picture or film of the part the camera needs
livwerk world file --out isle          all tiles and isle/world.json; later runs rebuild changed tiles

## recipe: a small island
<!-- small island with roads -->

```js
import { box, cyl, world } from "livwerk"

const size = 1024
world("isle", {
  size, seed: 7, sea: 0,
  ground: {
    height: (x, z) => 60 - Math.hypot(x, z) * 0.16 + 25 * world.ridge(x, z, { size: 300 }),
    color: (p) => (p.y < 2 ? "#c9b78d" : p.slope > 32 ? "#77736b" : "#5f7139"),
  },
  ways: { road: { path: [[-200, 60], [0, 120], [190, 20]], width: 5, look: { color: "#6f675a" } } },
  kinds: {
    post: () => cyl("post", { radius: 0.3, height: 3 }),
    hut: () => box("hut", { size: [5, 3, 4] }),
  },
  cover: { posts: { kinds: "post", gap: [12, 20], height: [3, 50], slope: [0, 25], where: (p) => 0.6 } },
  sites: [{ kind: "hut", at: [0, 140], spin: 30, pad: 6 }],
  start: { eye: [-300, 120, 420], look: [0, 30, 0] },
})
```

## options: ground, ways, kinds, cover, sites
<!-- roads; rivers in a world; houses on land -->

- ground.height(x, z); color(p) with p.y, p.slope in degrees, p.near("road") meters to the edge; look adds fine texture.
- ways: type "road" levels the ground, "river" digs a bed and only runs downhill, "line" leaves it. kind + every sets posts or wall pieces along it, side offsets them. rough 0 to 0.4 frays the edges of a track.
- kinds: models used many times, each built once. Origin on the ground. { make, inside }: inside is loaded only for a camera near the model. hinge and rail doors can be opened in the web viewer. Trees made with wind: true sway there.
- cover: gap between neighbors, where(p) share 0 to 1, slope, height, clear of ways, avoid earlier covers, scale, lean, sink, follow.
- sites: kind or make: () => parts, at [x, z]; pad flattens a circle, rim blends it.
- fill(cell): parts for every cell, around the cell center at height 0; cell.rand(n), cell.height(x, z).
- world.noise, world.fbm, world.ridge(x, z, { size, seed, octaves }): about -1 to 1, ridge 0 to 1.

Use only position, cell.seed and world.noise. Counters or other outside state make a tile depend on build order; --check finds that.

## tiles: export, files, partial updates
<!-- tiles; streaming; export a world -->

livwerk world file --out isle
  --near x,z,radius    only this area        --tile 0/3/4    one tile: level/column/row
  --check 8            build 8 tiles alone and compare        --fresh    rebuild everything

world.json lists tiles with level, box, error in meters, sizes and the shared files each needs. Tiles are GLB files in t, shared meshes and textures in s; names are content hashes, so unchanged files keep their name. x in world.json is mirrored from the script, as in every GLB.

Level 0 is full detail. Each level above covers four tiles below it; from level 3 objects melt into one mesh. Skirts hide the seams between levels.

In the Playground a script with world() opens in a streaming view: tiles are built around the camera while you fly, F walks, a click opens doors. Exported tiles open the same way at /world?src=<address of world.json>; &budget=600 sets graphics memory in MB. Streaming report shows tiles, memory, waits and slow frames.

## camera: pictures and films of a world
<!-- fly through a world -->

render and shot load only the tiles their camera path needs, with detail chosen for the closest moment of the shot, so nothing pops. Give positions with eye and look, or fly along a path at a height above the ground:

shot(8, isle.tour([[-300, 80], [0, 160], [260, 40]], { above: 15, lens: 24 }))

Long flights: several shots use less memory.
