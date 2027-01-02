<!-- fit; match a photo; rebuild from a picture; reference image -->
# Photos: fit a model to a photo, match a camera

Fit parameters to an outline (standalone CLI only):
1. Model the object; mark uncertain numbers with tune("name", { value, min, max }). About ten that change the silhouette work best.
2. livwerk fit chair.livwerk.js --ref chair.jpg --view az30el10 --out fit
   az: degrees the camera moved toward the left of the picture. el: how far it looks down. Front is az0el0. More photos: repeat --ref and --view.
3. Busy background: --outline "x,y x,y …" in pixels, or a cut-out PNG.
Values are written back into the script; --keep leaves it alone. Match below 93%: change the structure, not the numbers.

Match a camera by hand: ref.grid reads pixel positions, ref.solve takes six or more matching points, ref.compare overlays the model. bake.project turns the photo into a texture.
