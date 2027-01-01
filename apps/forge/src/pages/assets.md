# Photo textures, environment maps, scanned models

An asset is a folder assets/<name>/ beside the script, or in a folder given by --assets or LIVWERK_ASSETS, with an asset.json that lists its files:

  {"id": "planks", "kind": "texture", "size": [2, 2], "files": ["color.jpg", "normal.jpg", "arm.jpg"]}
  {"id": "dusk", "kind": "hdri", "main": "sky.hdr", "files": ["sky.hdr"]}
  {"id": "chair", "kind": "model", "main": "chair.glb", "files": ["chair.glb"]}

size is meters per repeat. arm.jpg holds occlusion, roughness and metal in red, green and blue; it and normal.jpg are optional. Import by name:

  import planks from "asset:planks"
  import chair from "asset:chair"
  box("floor", { size: [4, 0.05, 4] }).look(planks({ tile: 1.5 }))
  chair().at([0, 0, 0])

A texture takes { tile, color, bump, rough, on }. An environment map goes into a picture: render("studio", { sky: () => dusk({ turn: 90 }) }).
Check the license of every file you add. Generated wood, stone and cloth need no files: help materials.
