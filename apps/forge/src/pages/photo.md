# Work from a photo

Fit parameters to an outline (standalone CLI only):
1. Model the object and mark uncertain numbers with tune("name", { value, min, max }). Ten or so that change the silhouette work best.
2. livwerk fit chair.livwerk.js --ref chair.jpg --view az30el10 --out fit
   az is how many degrees the camera moved toward the left of the picture, el how far it looks down. Front is az0el0. Repeat --ref and --view for more photos.
3. Busy background: --outline "x,y x,y …" in pixels, or a cut-out PNG.
It writes the values back into the script; --keep leaves the script alone. If the match stays below 93%, change the structure, not the numbers.

Match a camera by hand: ref.grid to read pixel positions, ref.solve with six or more matching points, ref.compare to overlay the model. bake.project turns the photo into a texture.
