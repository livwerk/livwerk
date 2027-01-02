<!-- asset; environment map; hdri; import a model; scanned model -->
# Assets: photo textures, environment maps, scanned models

Folder assets/<name>/ beside the script (or under --assets, LIVWERK_ASSETS) with an asset.json:

  {"id": "planks", "kind": "texture", "size": [2, 2], "files": ["color.jpg", "normal.jpg", "arm.jpg"]}
  {"id": "dusk", "kind": "hdri", "main": "sky.hdr", "files": ["sky.hdr"]}
  {"id": "chair", "kind": "model", "main": "chair.glb", "files": ["chair.glb"]}

size: meters per repeat. arm.jpg: occlusion, roughness, metal in red, green, blue; it and normal.jpg are optional.

  import planks from "asset:planks"
  import chair from "asset:chair"
  box("floor", { size: [4, 0.05, 4] }).look(planks({ tile: 1.5 }))
  chair().at([0, 0, 0])

Texture options: { tile, color, bump, rough, on }. Environment map: render("studio", { sky: () => dusk({ turn: 90 }) }).
Check the license of every file you add. Generated wood, stone and cloth need no files: help materials wood.

## photo: a seamless material from one picture
<!-- texture; photo of a surface; image on a surface -->

```
livwerk.tex.from_image({ id: "gravel", path: "gravel.jpg", tile: 0.6, grow: 4 })
box("path", { size: [4, 0.05, 1.5], mat: "gravel" })
```

tile is how many meters the picture shows. Height, roughness and hollows are guessed from light and dark; take the picture straight on in even light.
grow 4 pieces small patches of the picture together into a sheet four times as wide, seamless on all sides and without visible repeats. Bricks and grids keep their rhythm; give them patch: 0.5, larger than one brick.

## convert: whole scenes from other programs
<!-- convert; open a blender file; fbx; obj; gltf -->

livwerk.file.load({ id, path, split: true }) reads GLB, FBX, OBJ, PMX, USDA and .blend; split keeps one object per node, scene: true reads all of a .blend. Then livwerk export <file> --target blender | unity | web | mobile | print writes it out again.
