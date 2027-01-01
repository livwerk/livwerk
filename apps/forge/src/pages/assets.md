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
