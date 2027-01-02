declare module "livwerk" {
interface LivwerkCommands {
  "bake.ao": {
    args: {
      id: string;
      uv?: string;
      size?: number;
      into?: string;
      pad?: number;
      samples?: number;
      reach?: number;
      with?: string[];
      scale?: number;
      smooth?: number;
      attach?: boolean;
    };
    ret: {id: string, tex: string, size: [number, number], uv: string, mean: number, reach: number, attached: string[]};
  };
  "bake.card": {
    args: {
      into: string;
      cells: {ids: string | string[], from?: string}[];
      size?: number | [number, number];
      cols?: number;
      margin?: number;
      cut?: number;
      maps?: number;
      shade?: number;
      fine?: number;
    };
    ret: {mat: string, size: [number, number], covered: number, cells: {uv: [number, number, number, number], size: [number, number], at: [number, number, number], right: [number, number, number], up: [number, number, number]}[]};
  };
  "bake.curvature": {
    args: {
      id: string;
      uv?: string;
      size?: number;
      into?: string;
      pad?: number;
      samples?: number;
      reach?: number;
      with?: string[];
      scale?: number;
      smooth?: number;
      attach?: boolean;
    };
    ret: {id: string, tex: string, size: [number, number], uv: string, mean: number, reach: number, attached: string[]};
  };
  "bake.grime": {
    args: {
      id: string;
      color?: [number, number, number] | string;
      ao?: number;
      cavity?: number;
      shelter?: number;
      streaks?: number;
      dust?: number;
      reach?: number;
      scale?: number;
      curve?: number;
      samples?: number;
      with?: string | string[];
      seed?: number;
    };
    ret: {id: string, verts: number, mean: number, reach: number};
  };
  "bake.layers": {
    args: {
      id: string;
      layers: {mat?: string, color?: string | [number, number, number], tile?: number, rot?: number, mix?: number, rough?: number, metal?: number, tint?: boolean, uv?: boolean, vary?: number, mask?: object | object[]}[];
      size?: number;
      into?: string;
      keep_uv?: boolean;
      ao?: boolean;
      reach?: number;
      samples?: number;
      curve?: number;
      curve_smooth?: number;
      sharp?: number;
      cone?: number;
    };
    ret: {id: string, mat: string, size: [number, number], charts: number, covered: number, texels_per_m: number};
  };
  "bake.pattern": {
    args: {
      id: string;
      size?: number;
      pad?: number;
    };
    ret: {id: string, mats: string[], size: [number, number]};
  };
  "bake.project": {
    args: {
      id: string;
      views: {ref?: string, image?: string, eye?: [number, number, number], target?: [number, number, number], up?: [number, number, number], fov_y?: number, name?: string, depth?: string, depth_range?: [number, number], edge?: number}[];
      size?: number;
      power?: number;
      cover?: number;
      tol?: number;
      harmonize?: boolean;
      pad?: number;
      with?: string[];
      into?: string;
      attach?: boolean;
    };
    ret: any;
  };
  "bake.relief": {
    args: {
      id: string;
      tex?: string;
      radius?: number;
      strength?: number;
      invert?: boolean;
      pad?: number;
      into?: string;
      attach?: boolean;
    };
    ret: {id: string, tex: string, height_tex: string, size: [number, number], texels: number, mean_tilt: number, attached: string[]};
  };
  "bake.textures": {
    args: {
      from: string;
      to: string;
      size?: number;
      pad?: number;
      reach?: number;
    };
    ret: {to: string, size: number, covered: number, fallback: number, missed: number, reach_mm: number};
  };
  "bake.thickness": {
    args: {
      id: string;
      uv?: string;
      size?: number;
      into?: string;
      pad?: number;
      samples?: number;
      reach?: number;
      with?: string[];
      scale?: number;
      smooth?: number;
      attach?: boolean;
    };
    ret: {id: string, tex: string, size: [number, number], uv: string, mean: number, reach: number, attached: string[]};
  };
  "clean.auto": {
    args: {
      from: string;
      id: string;
      tris?: number;
      size?: number;
      mode?: string;
      wrap?: boolean;
      grid?: number;
      offset?: number;
      inner?: string;
      skin?: number;
      outer?: boolean;
      parts?: number;
      max_error?: number;
      cone?: number;
      min_tris?: number;
      pad?: number;
      relax?: number;
      bleed?: number;
      reach?: number;
      crease?: number;
    };
    ret: {id: string, tris: [number, number], verts: [number, number], uv_islands: [number, number], closed: boolean, steps: object, ms: number};
  };
  "clean.compare": {
    args: {
      a: string;
      b: string;
      path?: string;
      views?: string[];
      cell?: number;
      samples?: number;
      bump?: boolean;
    };
    ret: any;
  };
  "clean.outer": {
    args: {
      id: string;
      res?: number;
      ring?: number;
    };
    ret: {id: string, verts: number, tris: number, removed: number, hidden_share: number};
  };
  "clean.simplify": {
    args: {
      id: string;
      tris?: number;
      ratio?: number;
      max_error?: number;
      crease?: number;
      keep_uv?: boolean;
      sel?: object;
      uv_weight?: number;
      seam_weight?: number;
    };
    ret: {id: string, verts: number, tris: number, before: number, error_mm: number, stopped_early: boolean, keep_uv?: {collapses: number, seam_edges: number, corners: [number, number]}};
  };
  "clip.check": {
    args: {
      id: string;
    };
    ret: {id: string, duration: number, tracks: number, loop_gap_deg: number, loop_gap_m: number, loops: boolean, fastest_deg_per_s: number, fastest_bone: string};
  };
  "clip.gait": {
    args: {
      id: string;
      rig: string;
      root: string;
      legs: {end: string, bones?: number, phase?: number, pole?: [number, number, number]}[];
      cycle?: number;
      stride?: number;
      lift?: number;
      duty?: number;
      bob?: number;
      bob_freq?: number;
      dir?: [number, number, number];
      root_motion?: boolean;
      fps?: number;
    };
    ret: {id: string, rig: string, frames: number, speed_m_s: number, worst_miss_mm: number};
  };
  "clip.ik": {
    args: {
      id: string;
      goals: {end: string, bones?: number, target?: [number, [number, number, number]][], pin?: number, pole?: [number, number, number], keep_rot?: boolean}[];
      from?: string;
      rig?: string;
      fps?: number;
      duration?: number;
    };
    ret: {id: string, rig: string, frames: number, duration: number, worst_miss_mm: number};
  };
  "clip.lipsync": {
    args: {
      id: string;
      obj: string;
      text?: string;
      timeline?: [number, string][];
      map?: {a?: string, i?: string, u?: string, e?: string, o?: string};
      rate?: number;
      start?: number;
      attack?: number;
      strength?: number;
      rig?: string;
      add?: boolean;
      fps?: number;
    };
    ret: {id: string, obj: string, keys: string[], segments: number, duration: number};
  };
  "clip.make": {
    args: {
      id: string;
      rig: string;
      keys: Record<string, {rot?: [number, [number, number, number]][], pos?: [number, [number, number, number]][], scale?: [number, [number, number, number]][]}>;
      ease?: string;
      fps?: number;
      duration?: number;
    };
    ret: {id: string, rig: string, duration: number, tracks: number, keys: number};
  };
  "clip.morph": {
    args: {
      id: string;
      obj: string;
      keys: {[name: string]: [number, number][]};
      rig?: string;
      add?: boolean;
    };
    ret: {id: string, obj: string, names: string[], duration: number};
  };
  "clip.plant": {
    args: {
      id: string;
      feet: {end: string, bones?: number, pole?: [number, number, number]}[];
      into?: string;
      height?: number;
      speed?: number;
      blend?: number;
      floor?: number;
      fps?: number;
    };
    ret: {id: string, contacts: number, floor: number, slide_before_mm: number, slide_after_mm: number};
  };
  "clip.pose": {
    args: {
      ids?: string[];
      clip?: string;
      time?: number;
      suffix?: string;
    };
    ret: {objects: object[]};
  };
  "clip.retarget": {
    args: {
      id: string;
      from: string;
      to: string;
      map?: {[src: string]: string};
      root?: [string, string];
      scale?: number;
      fps?: number;
    };
    ret: {id: string, rig: string, pairs: [string, string][], unpaired: string[], root_scale: number, frames: number};
  };
  "clip.sheet": {
    args: {
      id: string;
      path: string;
      ids?: string | string[];
      frames?: number;
      view?: string;
      cell?: number;
      aa?: number;
      mode?: string;
    };
    ret: {path: string, size: [number, number], times: number[], objects: string[]};
  };
  "clip.wave": {
    args: {
      id: string;
      rig: string;
      bones: Record<string, {axis?: [number, number, number], deg?: number, cycles?: number, phase?: number, offset?: number}>;
      duration?: number;
      fps?: number;
      add?: boolean;
    };
    ret: {id: string, rig: string, duration: number, tracks: number};
  };
  "file.blend_assets": {
    args: {
      path: string;
    };
    ret: any;
  };
  "file.blend_curves": {
    args: {
      path: string;
      action: string;
      frames: number[];
    };
    ret: {action: string, layered: boolean, curves: {path: string, index: number, slot: number, keys: number, samples: number, extend: number, modifiers: number, values: number[]}[]};
  };
  "file.blend_export": {
    args: {
      path: string;
      out: string;
      only?: string[];
    };
    ret: {objects: number, out: string, verts: number, faces: number};
  };
  "file.blend_info": {
    args: {
      path: string;
      structs?: string[];
    };
    ret: any;
  };
  "file.blend_poses": {
    args: {
      path: string;
      armature: string;
      action?: string;
      frames: number[];
    };
    ret: {armature: string, action: string | null, bones: string[], frames: {frame: number, pose: number[][]}[]};
  };
  "file.blend_rigs": {
    args: {
      path: string;
    };
    ret: any;
  };
  "file.blend_solve": {
    args: {
      path: string;
      armature: string;
      frames: number[];
      action?: string;
      truth?: string;
      truth_frames?: number[];
      poses?: boolean;
      objects?: string[];
      trace?: string[];
      free?: boolean;
      pin_others?: boolean;
    };
    ret: {armature: string, bones: string[], frames: number, compared_frames: number, deform_bones: number, off_1e3: number, off_1e4: number, off_1e3_deform: number, err: number[], tainted: number, groups: object[], worst: object[], unsupported: object, missing_targets: number, cycles: number, ik_unsolved: number, ik_trees: object[], odd_objects: string[], out: object[]};
  };
  "file.blend_texts": {
    args: {
      path: string;
      out: string;
    };
    ret: {texts: number, out: string};
  };
  "file.load": {
    args: {
      path: string;
      id: string;
      split?: boolean;
      lights?: boolean;
      rig?: string;
      objects?: string[];
      spec?: string;
      normal?: string;
      tex_max?: number;
      scene?: boolean;
      hidden?: boolean;
      sides?: boolean;
      bones?: boolean;
      constraints?: boolean;
      baked?: string;
      weld?: boolean;
    };
    ret: {format: string, objects: {id: string, verts: number, tris: number, size: [number, number, number]}[], materials: number, textures: number, rigs: object[], clips: object[], splats: number, bodies: number, lights: number, notes: string[], bytes: number};
  };
  "file.save": {
    args: {
      path: string;
      units?: "mm" | "cm" | "m" | "inch";
      fit?: number;
      check?: boolean;
      ids?: string | string[];
      bake?: boolean;
      bake_size?: number;
      instancing?: boolean;
      compact?: boolean;
      budget?: string | {target?: string, tris?: number, draws?: number, tex?: number | string, file?: number | string} | false;
      compare?: string;
      verify?: boolean;
      pack?: boolean;
      lights?: boolean;
      textures?: "png" | "jpg" | "ktx2";
      cover?: boolean;
    };
    ret: {path: string, bytes: number, objects: number, tris: number, hash: string, budget?: {target: string, ok: boolean, want: object, was: object, now: object, did: string[], most: object, stuck?: string[], cut?: string[]}, fmesh?: {mesh_bytes: number, picture_bytes: number, pictures: number, protos: number, placed: number, error_mm: number}, warnings?: string[], engine_notes?: string[], units?: string, size?: [number, number, number]};
  };
  "film.frames": {
    args: {
      dir: string;
      clip: string;
      fps?: number;
      from?: number;
      to?: number;
    };
    ret: {dir: string, frames: number, fps: number, ms: number};
  };
  "film.render": {
    args: {
      path: string;
      ids?: string | string[];
      size?: [number, number];
      spp?: number;
      bounces?: number;
      thin?: number;
      view?: string;
      ref?: string;
      clip?: string;
      time?: number;
      transparent?: boolean;
      catcher?: boolean | number;
      plate?: string;
      passes?: string[];
      seed?: number;
      direct?: string;
      sampler?: string;
      device?: "auto" | "cpu" | "gpu";
      denoise?: boolean | number;
      adaptive?: boolean | {min?: number, tol?: number};
      shutter?: number;
      blur_steps?: number;
      style?: string;
      bands?: number;
      outline?: number;
      line?: [number, number, number] | string;
      rim?: number;
      ambient?: number;
      aa?: number;
    };
    ret: {path: string, device: string, fallback?: string, size: [number, number], spp: number, rays_per_px: number, tris: number, ms: number, covered: number, exposure: number, objects: [number, string][], passes: string[], hash: string};
  };
  "film.sky": {
    args: {
      yaw?: number;
      pitch?: number;
      color?: [number, number, number] | string;
      intensity?: number;
      size?: number;
      sky?: [number, number, number] | string;
      horizon?: [number, number, number] | string;
      ground?: [number, number, number] | string;
      ambient?: number;
      back?: [[number, number, number] | string, [number, number, number] | string];
    };
    ret: {sun: object};
  };
  "film.video": {
    args: {
      dir: string;
      path: string;
      fps?: number;
    };
    ret: {path: string, bytes: number};
  };
  "garment.drape": {
    args: {
      id: string;
      colliders?: string[];
      ground?: number;
      pin_above?: number;
      pin?: number[];
      steps?: number;
      dt?: number;
      iters?: number;
      gravity?: number;
      stretch?: number;
      bend?: number;
      thickness?: number;
      friction?: number;
      damping?: number;
      as?: string;
    };
    ret: {id: string, verts: number, tris: number, speed_m_s: number, inside: number, max_stretch: number, pinned: number};
  };
  "garment.settle": {
    args: {
      id: string;
      sheets: {name?: string, size?: [number, number], line?: [number, number, number][], down?: [number, number, number], outline?: [number, number][], cuts?: number[], at?: [number, number, number], rot?: [number, number, number], wrap?: number | [number, number], grade?: number | [number, number], cell?: number, cloth?: {weight?: number, bend?: number | [number, number], shear?: number, pull?: number | [number, number], thick?: number, grip?: number}, bands?: {side: "top" | "right" | "bottom" | "left" | number, width: number, weight?: number, bend?: number, roll?: number, stitch?: number}[], beads?: {at: [number, number], weight: number, width?: number}[], full?: number | [number, number], mess?: {loose?: number, loose_size?: [number, number], crease?: number, crease_size?: number, seed?: number}, mat?: string, tris?: number, turn?: boolean, shirr?: {side: number, to: number, each?: number, fade?: number, depth?: number, seed?: number}}[];
      holds?: {sheet: string | number, side: "top" | "right" | "bottom" | "left" | number, depth?: number, keys?: {t: number, line: [number, number, number][]}[], hops?: {t: number, by: [number, number, number]}[], part?: [number, number], until?: number}[];
      seams?: {from: string | number, side: string | number, to: string | number, on: string | number, turn?: boolean}[];
      fills?: {between: [string | number, string | number], loft: number, firm?: number, lump?: number, lump_size?: number, edge?: number, flange?: number, shear?: number, seed?: number}[];
      stops?: (string | {id: string, grip?: number, cell?: number, soft?: number, brush?: number, path?: {t: number, at: [number, number, number]}[]})[];
      ground?: number;
      seconds?: number;
      step?: number;
      damping?: number;
      calm?: number;
      gravity?: number;
      gust?: number;
      gust_end?: number;
      keep?: {t: number, as?: string}[];
    };
    ret: {id: string, object: {id: string, verts: number, tris: number, size: [number, number, number]}, points: number, steps: number, speed_m_s: number, strain_p99: number, inside: number, keys: string[]};
  };
  "garment.sew": {
    args: {
      id: string;
      panels: any;
      seams?: any;
      body?: string[];
      edge?: number;
      sew_steps?: number;
      drape_steps?: number;
      dt?: number;
      iters?: number;
      gravity?: number;
      thickness?: number;
      friction?: number;
      damping?: number;
      bend?: number;
      passes?: number;
      mat?: string;
      uv_scale?: number;
    };
    ret: any;
  };
  "img.compare": {
    args: {
      a: string;
      b: string;
      ref?: string;
    };
    ret: {size: [number, number], same_bytes: boolean, a_b: {rmse: number, mean_abs: number, max: number, differ_share: number, psnr: number}, a_ref?: object, b_ref?: object};
  };
  "lod.make": {
    args: {
      id: string;
      method?: string;
    };
    ret: {id: string, method: string, parts: {mat: string, tris: number, levels: {tris: number, error_mm: number}[]}[]};
  };
  "mat.assign": {
    args: {
      id: string;
      sel: object;
      mat: string;
    };
    ret: {id: string, changed: number, selected: number, mats: string[]};
  };
  "mat.set": {
    args: {
      name: string;
      kind?: string;
      color?: [number, number, number] | string;
      tex?: string;
      normal?: string;
      data?: string;
      mr?: string;
      emit_tex?: string;
      ao?: string;
      alpha?: string;
      tile?: number;
      cutoff?: number;
      two_sided?: boolean;
      set?: Record<string, number | number[] | string | null>;
      game?: Record<string, number | number[]>;
      mul?: Record<string, number>;
      layers?: {kind?: string, scale?: number, seed?: number, color?: [number, number, number] | string, mix?: number, emit?: number, lo?: number, hi?: number, rough?: number, metal?: number}[];
    };
    ret: {name: string};
  };
  "mesh.array": {
    args: {
      from: string;
      id: string;
      count: number;
      at?: [number, number, number];
      rot?: [number, number, number];
      scale?: number | [number, number, number];
      instance?: boolean;
    };
    ret: {id: string, verts: number, tris: number, size: [number, number, number], selected?: number};
  };
  "mesh.bend": {
    args: {
      id: string;
      sel?: object;
      axis?: string;
      toward?: string;
      deg?: number;
    };
    ret: {id: string, verts: number, tris: number, size: [number, number, number], selected?: number};
  };
  "mesh.bevel": {
    args: {
      id: string;
      width?: number;
      segments?: number;
      angle?: number;
      crease?: number;
      sel?: object;
      face?: [number, number, number][];
      along?: [number, number, number][];
      skip?: number[][];
    };
    ret: {id: string, verts: number, tris: number, size: [number, number, number], edges: number};
  };
  "mesh.boolean": {
    args: {
      id: string;
      with: string | string[];
      op?: string;
      round?: number;
      chamfer?: number;
      segs?: number;
      mat?: string;
      crease?: number;
    };
    ret: {id: string, verts: number, tris: number, size: [number, number, number], cut_tris: number, touch: number, rims: number, missed?: string[], open?: {id: string, at: [number, number, number]}, solid: {closed: boolean, open_edges: number, nonmanifold_edges: number, degenerate: number, volume: number | null}};
  };
  "mesh.box": {
    args: {
      id: string;
      size?: number | [number, number, number];
      bevel?: number;
      segs?: number;
      mat?: string;
      at?: [number, number, number];
      rot?: [number, number, number];
      scale?: number | [number, number, number];
    };
    ret: {id: string, added: {verts: number, tris: number}, verts: number, tris: number, size: [number, number, number]};
  };
  "mesh.capsule": {
    args: {
      id: string;
      r?: number;
      h?: number;
      segs?: number;
      rings?: number;
      mat?: string;
      at?: [number, number, number];
      rot?: [number, number, number];
      scale?: number | [number, number, number];
    };
    ret: {id: string, added: {verts: number, tris: number}, verts: number, tris: number, size: [number, number, number]};
  };
  "mesh.check": {
    args: {
      ids?: string | string[];
      tol?: number;
      strict?: boolean;
      solid?: boolean;
      selfhit?: boolean;
      limit?: number;
    };
    ret: {ok: boolean, objects: {id: string, verts: number, tris: number, closed: boolean, volume: number | null, self_intersections?: number | null, problems: string[]}[]};
  };
  "mesh.colors": {
    args: {
      id: string;
      sel?: object;
      top?: number;
    };
    ret: {id: string, area: number, colors: {share: number, tris: number, h: number, s: number, v: number, color: {h?: [number, number], s: [number, number], v: [number, number]}}[]};
  };
  "mesh.copy": {
    args: {
      from: string;
      id: string;
      at?: [number, number, number];
      rot?: [number, number, number];
      scale?: number | [number, number, number];
      instance?: boolean;
    };
    ret: {id: string, verts: number, tris: number, size: [number, number, number], selected?: number};
  };
  "mesh.cylinder": {
    args: {
      id: string;
      r?: number;
      r_top?: number;
      h?: number;
      segs?: number;
      caps?: boolean;
      mat?: string;
      at?: [number, number, number];
      rot?: [number, number, number];
      scale?: number | [number, number, number];
    };
    ret: {id: string, added: {verts: number, tris: number}, verts: number, tris: number, size: [number, number, number]};
  };
  "mesh.delete": {
    args: {
      ids: string | string[];
      sel?: object;
    };
    ret: any;
  };
  "mesh.displace": {
    args: {
      id: string;
      sel?: object;
      amount?: number;
      freq?: number;
      kind?: string;
      octaves?: number;
      seed?: number;
      crease?: number;
    };
    ret: {id: string, verts: number, tris: number, size: [number, number, number], selected?: number};
  };
  "mesh.extrude": {
    args: {
      id: string;
      outline: [number, number][];
      holes?: [number, number][][];
      depth?: number;
      bevel?: number;
      segs?: number;
      crease?: number;
      mat?: string;
      at?: [number, number, number];
      rot?: [number, number, number];
      scale?: number | [number, number, number];
    };
    ret: {id: string, added: {verts: number, tris: number}, verts: number, tris: number, size: [number, number, number]};
  };
  "mesh.fill": {
    args: {
      id: string;
      max_edges?: number;
      sel?: object;
      loops?: number[];
      dry?: boolean;
      rings?: number;
      flat?: boolean;
      mat?: string;
      name?: string;
    };
    ret: {id: string, verts: number, tris: number, size: [number, number, number], filled: number, skipped: number, added: {verts: number, tris: number}, solver: string, loops: {edges: number, length: number, center: [number, number, number], filled: boolean, verts: number, tris: number}[]};
  };
  "mesh.flip": {
    args: {
      id: string;
    };
    ret: {id: string, verts: number, tris: number, size: [number, number, number], selected?: number};
  };
  "mesh.fuse": {
    args: {
      ids?: string | string[];
      id: string;
      res?: number;
      size?: number;
      floor?: number;
      fill?: boolean;
      thin?: number;
      thicken?: number;
      drop?: number;
      error?: number;
      tris?: number;
      mat?: string;
      crease?: number;
      keep?: boolean;
    };
    ret: {id: string, verts: number, tris: number, size: [number, number, number], cell: number, raw_tris: number, parts: number, dropped: number, cavity_cells: number, sheets: number, self_intersections: number | null, solid: {closed: boolean, volume: number | null}, warnings?: string[]};
  };
  "mesh.hair": {
    args: {
      id: string;
      on: string;
      count?: number;
      length?: number;
      segs?: number;
      width?: number;
      curl?: number;
      gravity?: number;
      jitter?: number;
      mat?: string;
      seed?: number;
    };
    ret: {id: string, verts: number, tris: number};
  };
  "mesh.heightfield": {
    args: {
      id: string;
      path: string;
      width: number;
      skip?: number;
      step?: number;
      cols?: number[];
      rows?: number[];
      inset?: number;
      mat?: string;
      at?: [number, number, number];
      rot?: [number, number, number];
      scale?: number | [number, number, number];
    };
    ret: {id: string, added: {verts: number, tris: number}, verts: number, tris: number, size: [number, number, number]};
  };
  "mesh.join": {
    args: {
      ids: string[];
      id: string;
    };
    ret: {id: string, verts: number, tris: number, size: [number, number, number], selected?: number};
  };
  "mesh.lathe": {
    args: {
      id: string;
      profile: [number, number][];
      segs?: number;
      caps?: boolean;
      crease?: number;
      mat?: string;
      at?: [number, number, number];
      rot?: [number, number, number];
      scale?: number | [number, number, number];
    };
    ret: {id: string, added: {verts: number, tris: number}, verts: number, tris: number, size: [number, number, number]};
  };
  "mesh.lattice": {
    args: {
      id: string;
      res?: [number, number, number];
      move?: any;
      lo?: [number, number, number];
      hi?: [number, number, number];
      crease?: number;
    };
    ret: {id: string, verts: number, tris: number, size: [number, number, number]};
  };
  "mesh.mirror": {
    args: {
      id: string;
      axis?: string;
    };
    ret: {id: string, verts: number, tris: number, size: [number, number, number], selected?: number};
  };
  "mesh.move": {
    args: {
      id: string;
      sel?: object;
      at?: [number, number, number];
      rot?: [number, number, number];
      scale?: number | [number, number, number];
    };
    ret: {id: string, verts: number, tris: number, size: [number, number, number], selected?: number};
  };
  "mesh.normals": {
    args: {
      id: string;
      crease?: number;
      ball?: boolean | {at?: [number, number, number], drop?: number, fit?: number, mix?: number};
      sel?: object;
    };
    ret: {id: string, verts: number, tris: number, size: [number, number, number], selected?: number};
  };
  "mesh.pivot": {
    args: {
      id: string;
      at?: [number, number, number];
    };
    ret: {id: string, verts: number, tris: number, size: [number, number, number], pivot: [number, number, number]};
  };
  "mesh.place": {
    args: {
      from: string;
      id: string;
      list: ([number, number, number] | [number, number, number, number] | [number, number, number, number, number] | {at?: [number, number, number], rot?: [number, number, number], scale?: number | [number, number, number]})[];
      instance?: boolean;
    };
    ret: {id: string, verts: number, tris: number, size: [number, number, number], instances?: number};
  };
  "mesh.plane": {
    args: {
      id: string;
      w?: number;
      d?: number;
      cuts?: number | [number, number];
      mat?: string;
      at?: [number, number, number];
      rot?: [number, number, number];
      scale?: number | [number, number, number];
    };
    ret: {id: string, added: {verts: number, tris: number}, verts: number, tris: number, size: [number, number, number]};
  };
  "mesh.pull": {
    args: {
      id: string;
      sel: object;
      dist: number;
      dir?: [number, number, number];
    };
    ret: any;
  };
  "mesh.quadify": {
    args: {
      id: string;
      max_angle?: number;
      relax?: number;
    };
    ret: {id: string, verts: number, tris: number, paired_quads: number, tris_left: number, quads: number, valence4: number, angle_dev_p95: number};
  };
  "mesh.quality": {
    args: {
      id: string;
      ref?: string;
      samples?: number;
    };
    ret: {id: string, quads: number, tris: number, inner_verts: number, regular: number, valence: {"3": number, "5": number, "6+": number}, angle_dev: {mean: number, p95: number, max: number}, aspect_p95: number, edge_mean: number, edge_cv: number, open_edges: number, nonmanifold_edges: number, flipped_edges: number, folded_quads: number, where?: {nonmanifold: number[][], open: number[][]}, to_ref_mm?: {mean: number, p95: number, max: number}, from_ref_mm?: {mean: number, p95: number, max: number}};
  };
  "mesh.rails": {
    args: {
      id: string;
      rails: number[][][];
      steps?: number;
      closed?: boolean;
      flip?: boolean;
      mat?: string;
      at?: [number, number, number];
      rot?: [number, number, number];
      scale?: number | [number, number, number];
    };
    ret: {id: string, added: {verts: number, tris: number}, verts: number, tris: number, size: [number, number, number]};
  };
  "mesh.raw": {
    args: {
      id: string;
      pos: [number, number, number][];
      tris: number[];
      uv?: [number, number][];
      nrm?: [number, number, number][];
      crease?: number;
      color?: [number, number, number, number][];
      attrs?: Record<string, number[] | number[][]>;
      mat?: string;
      at?: [number, number, number];
      rot?: [number, number, number];
      scale?: number | [number, number, number];
    };
    ret: {id: string, added: {verts: number, tris: number}, verts: number, tris: number, size: [number, number, number]};
  };
  "mesh.realize": {
    args: {
      id: string;
    };
    ret: {id: string, verts: number, tris: number, size: [number, number, number]};
  };
  "mesh.recipe": {
    args: {
      id: string;
      steps: [string, object][];
      at?: [number, number, number];
      rot?: [number, number, number];
      scale?: number | [number, number, number];
    };
    ret: {id: string, verts: number, tris: number, size: [number, number, number]};
  };
  "mesh.relax": {
    args: {
      id: string;
      sel?: object;
      iters?: number;
      amount?: number;
      crease?: number;
    };
    ret: {id: string, verts: number, tris: number, size: [number, number, number], selected?: number};
  };
  "mesh.retopo": {
    args: {
      id: string;
      into?: string;
      faces?: number;
      edge?: number;
      sharp?: number;
      mats?: boolean;
      rig?: string;
      bones?: number;
      iters?: number;
      cones?: boolean;
      smooth?: number;
      consistent?: boolean;
      subdivide?: boolean;
      relax?: number;
      seed?: number;
      dump?: string;
      symmetry?: string;
    };
    ret: {id: string, verts: number, tris: number, quality: object, edge: number, samples: number, levels: number[], crease_verts: number, corners: number, corner_kinds: {junctions: number, turns: number}, crease_ends: number, pinches: number, optimized: {turned: number, collapsed: number, unstacked: number}, polys: object, ms: object};
  };
  "mesh.select": {
    args: {
      id: string;
      sel?: object;
      name?: string;
      drop?: boolean;
      empty_ok?: boolean;
      path?: string;
      views?: string[];
      cell?: number;
    };
    ret: any;
  };
  "mesh.shell": {
    args: {
      id: string;
      thickness?: number;
      sel?: object;
      crease?: number;
    };
    ret: {id: string, verts: number, tris: number, size: [number, number, number], opened_tris: number, solid: {closed: boolean, volume: number | null}};
  };
  "mesh.shrinkwrap": {
    args: {
      id: string;
      target: string;
      mode?: string;
      offset?: number;
      reach?: number;
      amount?: number;
      smooth?: number;
      crease?: number;
    };
    ret: {id: string, verts: number, tris: number, size: [number, number, number], moved: number};
  };
  "mesh.sign": {
    args: {
      id: string;
      image: string;
      w?: number;
      h?: number;
      depth?: number;
      glow?: number;
      rough?: number;
      max?: number;
      mat?: string;
      at?: [number, number, number];
      rot?: [number, number, number];
      scale?: number | [number, number, number];
    };
    ret: {id: string, verts: number, tris: number, size: [number, number, number], w: number, h: number, mat: string};
  };
  "mesh.solidify": {
    args: {
      id: string;
      sel?: object;
      thickness?: number;
      even?: boolean;
      crease?: number;
    };
    ret: {id: string, verts: number, tris: number, size: [number, number, number], selected?: number};
  };
  "mesh.sphere": {
    args: {
      id: string;
      r?: number | [number, number, number];
      segs?: number;
      rings?: number;
      mat?: string;
      at?: [number, number, number];
      rot?: [number, number, number];
      scale?: number | [number, number, number];
    };
    ret: {id: string, added: {verts: number, tris: number}, verts: number, tris: number, size: [number, number, number]};
  };
  "mesh.split": {
    args: {
      id: string;
      sel: object;
      into: string;
      keep?: boolean;
    };
    ret: any;
  };
  "mesh.subdivide": {
    args: {
      id: string;
      sel?: object;
      levels?: number;
      smooth?: boolean;
      crease?: number;
    };
    ret: {id: string, verts: number, tris: number, size: [number, number, number], selected?: number};
  };
  "mesh.sweep": {
    args: {
      id: string;
      path: [number, number, number][];
      section?: [number, number][];
      radius?: number;
      sides?: number;
      smooth?: number;
      scales?: number[];
      twist?: number;
      closed?: boolean;
      loop?: boolean;
      miter?: boolean;
      caps?: boolean;
      up?: [number, number, number];
      crease?: number;
      mat?: string;
      at?: [number, number, number];
      rot?: [number, number, number];
      scale?: number | [number, number, number];
    };
    ret: {id: string, added: {verts: number, tris: number}, verts: number, tris: number, size: [number, number, number]};
  };
  "mesh.taper": {
    args: {
      id: string;
      sel?: object;
      axis?: string;
      from?: number;
      to?: number;
      crease?: number;
    };
    ret: {id: string, verts: number, tris: number, size: [number, number, number], selected?: number};
  };
  "mesh.text": {
    args: {
      id: string;
      text: string;
      size?: number;
      depth?: number;
      font?: string;
      align?: number | "left" | "center" | "right";
      line?: number;
      spacing?: number;
      steps?: number;
      mat?: string;
      at?: [number, number, number];
      rot?: [number, number, number];
      scale?: number | [number, number, number];
    };
    ret: {id: string, added: {verts: number, tris: number}, verts: number, tris: number, size: [number, number, number], missing: string[], solid: {closed: boolean, volume: number | null}};
  };
  "mesh.thread": {
    args: {
      id: string;
      r?: number;
      pitch?: number;
      length?: number;
      depth?: number;
      segs?: number;
      res?: number;
      left?: boolean;
      mat?: string;
      at?: [number, number, number];
      rot?: [number, number, number];
      scale?: number | [number, number, number];
    };
    ret: {id: string, added: {verts: number, tris: number}, verts: number, tris: number, size: [number, number, number], solid: {closed: boolean, volume: number | null}};
  };
  "mesh.tint": {
    args: {
      id: string;
      sel?: object;
      color: [number, number, number] | string;
    };
    ret: {id: string, verts: number, tris: number, size: [number, number, number], selected?: number};
  };
  "mesh.torus": {
    args: {
      id: string;
      r?: number;
      tube?: number;
      segs?: number;
      sides?: number;
      mat?: string;
      at?: [number, number, number];
      rot?: [number, number, number];
      scale?: number | [number, number, number];
    };
    ret: {id: string, added: {verts: number, tris: number}, verts: number, tris: number, size: [number, number, number]};
  };
  "mesh.tree": {
    args: {
      id: string;
      seed?: number;
      height?: number;
      stems?: {path: [number, number, number][], smooth?: number}[];
      crown?: {at: [number, number, number], size: [number, number, number], many?: number, hollow?: number, lean?: [number, number]}[];
      points?: number;
      step?: number;
      reach?: number;
      kill?: number;
      pull?: [number, number, number];
      wander?: number;
      open?: number;
      apart?: number;
      base?: number;
      tip?: number;
      power?: number;
      taper?: number;
      full?: number;
      sag?: number;
      rough?: number;
      gaps?: {cell?: [number, number, number], keep?: number, under?: number, salt?: number, lines?: {at: [number, number, number], way: [number, number, number], wide?: number}[]};
      light?: {cell?: number, need?: number, turn?: number};
      bark?: string;
      fine?: number;
      thin?: number;
      tile?: number;
      flare?: number;
      roots?: number;
      lobes?: number;
      tint?: {base?: [number, number, number], mottle?: number, layers?: {y: [number, number], color: [number, number, number], thick?: number, wave?: [number, number]}[]};
      claws?: {many?: number, long?: number, thick?: number};
      stubs?: {high: number, dir: [number, number, number], r?: number, long?: number}[];
      leaf?: {cells?: object[], cover?: number, mat?: string, many?: number, scale?: [number, number], under?: number, spread?: number, up?: number, cross?: boolean, rows?: number, fold?: number, droop?: number, lift?: [number, number, number], dark?: [number, number], warm?: number, dim?: number, deep?: number, lump?: number, round?: number, size?: number, colors?: [number, number, number][], share?: number};
      twigs?: {mat?: string, under?: number, wide?: number, most?: number, shortest?: number, least?: number, step?: number, tint?: [number, number, number], all?: boolean};
      grow?: number;
      wind?: boolean;
      at?: [number, number, number];
      rot?: [number, number, number];
      scale?: number | [number, number, number];
    };
    ret: {id: string, verts: number, tris: number, size: [number, number, number], parts: {nodes: number, wood: number, leaf: number, twigs: number}};
  };
  "mesh.twist": {
    args: {
      id: string;
      sel?: object;
      axis?: string;
      deg_per_m?: number;
    };
    ret: {id: string, verts: number, tris: number, size: [number, number, number], selected?: number};
  };
  "mesh.weld": {
    args: {
      id: string;
      tol?: number;
      crease?: number;
    };
    ret: {id: string, verts: number, tris: number, repair: {}, solid: {closed: boolean, volume: number | null}};
  };
  "mesh.wrap": {
    args: {
      id: string;
      grid?: number;
      offset?: number;
      skin?: number;
      crease?: number;
    };
    ret: {id: string, verts: number, tris: number, size: [number, number, number], cell_mm: number};
  };
  "phys.set": {
    args: {
      id: string;
      shape?: string;
      kind?: string;
      mass?: number;
      friction?: number;
      bounce?: number;
      off?: boolean;
    };
    ret: {id: string, on: boolean};
  };
  "print.check": {
    args: {
      ids?: string | string[];
      fit?: number;
      min_wall?: number;
      samples?: number;
      strict?: boolean;
    };
    ret: {ok: boolean, objects: {id: string, closed: boolean, size_mm: [number, number, number], volume_cm3: number | null, wall_mm: {min: number, p5: number, median: number}, thin_share: number, thinnest: {at: [number, number, number], mm: number}[]}[]};
  };
  "ref.compare": {
    args: {
      path: string;
      ref?: string;
      ids?: string | string[];
      modes?: string[];
      mix?: number;
      points?: boolean;
      size?: number;
    };
    ret: {path: string, size: [number, number], panel: [number, number], modes: string[], covered: number, model_box_px: [[number, number], [number, number]] | null};
  };
  "ref.grid": {
    args: {
      image: string;
      path: string;
      crop?: [number, number, number, number];
      step?: number;
      size?: number;
    };
    ret: {path: string, image_size: [number, number], step: number};
  };
  "ref.solve": {
    args: {
      image: string;
      points?: {px: [number, number], at: [number, number, number]}[];
      id?: string;
      fov?: number;
      guess?: {position?: [number, number, number], target?: [number, number, number], up?: [number, number, number], fov?: number};
    };
    ret: {id: string, size: [number, number], camera: {position: [number, number, number], target: [number, number, number], up: [number, number, number], fov: number}, rms_px: number, rms_share: number, points: {px: [number, number], model_px: [number, number] | null, error_px: number}[], warnings?: string[]};
  };
  "rig.attach": {
    args: {
      id: string;
      rig: string;
      bone: string;
    };
    ret: {id: string, rig: string, bone: string};
  };
  "rig.check": {
    args: {
      id: string;
      angle?: number;
      max_stretch?: number;
      strict?: boolean;
    };
    ret: {id: string, ok: boolean, poses: number, worst_stretch: number, worst_pose: string, crushed_tris: number, volume_change: number, bad_weights: number, strayed_weight: number};
  };
  "rig.copy": {
    args: {
      from: string;
      id: string;
      only?: string[];
      exclude?: string[];
      max_dist?: number;
      min_dot?: number;
      from_sel?: object;
      clip?: string;
      time?: number;
    };
    ret: {id: string, rig: string, verts: number, farthest_mm: number, robust?: {points: number, trusted: number, filled: number, islands: number, bones: number, residual: number}};
  };
  "rig.fit": {
    args: {
      id: string;
      target: string;
      into?: string;
      bones?: string[];
      exclude?: string[];
      root?: string;
      root_rot?: boolean;
      scale?: boolean;
      scale_init?: number;
      apply?: boolean;
      align?: boolean;
      attract?: object;
      hinge?: object;
      init?: {[bone: string]: [number, number, number]};
      fixed?: {[bone: string]: [number, number, number]};
      samples?: number;
      iters?: number;
      warmup?: number;
      stiff?: number;
      twist?: number;
      margin?: number;
      max_dist?: number;
    };
    ret: {id: string, target: string, rig: string, clip: string, scale: number, scale_init: number, root: string, root_pos: [number, number, number], bones: string[], turned_deg: {[bone: string]: number}, samples: number, attract: {n: number, median_mm: number, p95_mm: number}, hinge: {n: number, outside_share: number}, history: [number, number, number][]};
  };
  "rig.list": {
    args: {
      id: string;
    };
    ret: {id: string, bones: {name: string, parent: string | null, head: [number, number, number], tail: [number, number, number]}[]};
  };
  "rig.make": {
    args: {
      id: string;
      bones: {name: string, parent?: string, head: [number, number, number], tail?: [number, number, number]}[];
    };
    ret: {id: string, bones: number};
  };
  "rig.skin": {
    args: {
      id: string;
      rig: string;
      grid?: number;
      falloff?: number;
      diffuse?: number;
      smooth?: number;
      only?: string[];
      exclude?: string[];
      mats?: {[mat: string]: string[]};
      max_influences?: number;
      thick?: boolean;
    };
    ret: {id: string, verts: number, inside_cells: number, unreached: number, owned: [string, number][], bones_without_verts: string[]};
  };
  "rig.unpose": {
    args: {
      id: string;
      clip: string;
      time?: number;
    };
    ret: {id: string, verts: number, tris: number, size: [number, number, number], rig: string, flat: number, farthest_move_mm: number};
  };
  "scatter.crowd": {
    args: {
      id: string;
      kinds: (string | {ids: string | string[], part?: number, name?: string})[];
      list?: {at?: [number, number, number], rot?: [number, number, number], scale?: number | [number, number, number], kind?: number}[];
      count?: number;
      on?: string | string[];
      area?: [number, number] | [number, number][];
      at?: [number, number, number];
      along?: {path: [number, number, number][], side?: number | number[]};
      grid?: {at: [number, number, number], right: [number, number, number], up: [number, number, number], normal: [number, number, number], size: [number, number], cols?: number, rows?: number, stagger?: number};
      gap?: number | [number, number];
      scale?: number | [number, number];
      turn?: "any" | number | [number, number] | false;
      lean?: number;
      sink?: number;
      follow?: number;
      slope?: [number, number];
      height?: [number, number];
      face?: [number, number, number];
      avoid?: {ids?: string[], spots?: [number, number, number][], ways?: {path: [number, number, number][], wide?: number}[]};
      clear?: number;
      map?: string | {w: number, v: number[]};
      clump?: number;
      loose?: number;
      skip?: number;
      eye?: [number, number, number];
      seed?: number;
    };
    ret: {id: string, placed: number, kinds: Record<string, number>, objects: string[], tris: number, short?: string};
  };
  "scene.pack": {
    args: {
      id: string;
      ids?: string[];
      size?: number;
      keep?: boolean;
    };
    ret: {id: string, verts: number, tris: number, draws: [number, number], atlas_fill: number[], kept_mats: string[]};
  };
  "sculpt.folds": {
    args: {
      id: string;
      guides: [number, number, number][][];
      count?: number;
      depth?: number;
      sag?: number;
      closed?: boolean;
      irregular?: number;
      skew?: number;
      branch?: number;
      sharp?: number;
      start?: number;
      end?: number;
      edge?: number;
      style?: string;
      sym?: string;
      detail?: number;
      melt?: number;
      max_tris?: number;
      crease?: number;
      seed?: number;
    };
    ret: {id: string, verts: number, tris: number, size: [number, number, number], moved_verts: number, fold_width: number, warnings?: string[]};
  };
  "sculpt.form": {
    args: {
      id: string;
      parts: {kind: "ball" | "limb" | "lock" | "box" | "cylinder" | "torus" | "lathe" | "extrude" | "half" | "mesh", op?: "add" | "cut" | "keep", blend?: number, mat?: string, at?: [number, number, number], rot?: [number, number, number], scale?: number | [number, number, number], r?: number | number[], path?: [number, number, number][], curve?: boolean, closed?: boolean, flat?: number, up?: [number, number, number], butt?: boolean, size?: number | [number, number, number], round?: number, h?: number, r_top?: number, tube?: number, profile?: [number, number][], segs?: number, outline?: [number, number][], depth?: number, id?: string, grow?: number, strands?: number, twist?: number, wave?: {n?: number, amount?: number}, seed?: number, noise?: {amount?: number, freq?: number, octaves?: number, seed?: number}, sym?: string | string[], repeat?: {n: number, axis?: string, about?: [number, number, number], deg?: number}}[];
      blend?: number;
      size?: number;
      res?: number;
      sym?: string | string[];
      relax?: number;
      crease?: number;
      mat?: string;
      at?: [number, number, number];
      rot?: [number, number, number];
      scale?: number | [number, number, number];
    };
    ret: {id: string, verts: number, tris: number, size: [number, number, number], cell: number, solid: {closed: boolean, volume: number | null}};
  };
  "sculpt.hand": {
    args: {
      id: string;
      side?: "right" | "left";
      length?: number;
      at?: [number, number, number];
      dir?: [number, number, number];
      palm?: [number, number, number];
      pose?: string;
      grip?: {at?: [number, number, number], dir?: [number, number, number], r?: number};
      touch?: string;
      curl?: number | (number | [number, number, number])[];
      thumb?: string;
      spread?: number;
      thick?: number;
      arm?: {path: [number, number, number][], r?: number | number[]};
      wrinkles?: number;
      size?: number;
      mat?: string;
      seed?: number;
    };
    ret: {id: string, verts: number, tris: number, size: [number, number, number], wrist: [number, number, number], knuckles: [number, number, number][], tips: [number, number, number][], solid: {closed: boolean, volume: number | null}};
  };
  "sculpt.mask": {
    args: {
      id: string;
      op?: string;
      sel?: object;
      value?: number;
      iters?: number;
    };
    ret: {id: string, masked: number};
  };
  "sculpt.remesh": {
    args: {
      id: string;
      size?: number;
      error?: number;
      min?: number;
      sel?: object;
      crease?: number;
      iters?: number;
      max_tris?: number;
    };
    ret: {id: string, verts: number, tris: number, size: [number, number, number], edge: [number, number], solid: {closed: boolean, volume: number | null}};
  };
  "sculpt.stroke": {
    args: {
      id: string;
      brush?: string;
      path?: [number, number, number][] | [number, number][];
      at?: [number, number, number];
      view?: string | [number, number, number];
      r?: number | number[];
      depth?: number | number[];
      strength?: number;
      profile?: string | number[];
      detail?: number;
      sym?: string | string[];
      center?: [number, number, number];
      curve?: boolean;
      closed?: boolean;
      snap?: boolean;
      through?: boolean;
      dir?: [number, number, number];
      move?: [number, number, number];
      rot?: [number, number, number];
      scale?: number;
      tex?: string;
      up?: [number, number, number];
      turn?: number;
      tile?: boolean;
      mid?: number;
      iters?: number;
      pinch?: number;
      freq?: number;
      seed?: number;
      value?: number;
      strokes?: object[];
      together?: boolean;
      melt?: number;
      max_tris?: number;
      crease?: number;
    };
    ret: {id: string, verts: number, tris: number, size: [number, number, number], touched: number, missed?: number[], warnings?: string[]};
  };
  "shapekey.bake": {
    args: {
      id: string;
      weights: {[name: string]: number};
      keep?: boolean;
    };
    ret: {id: string, verts: number, tris: number};
  };
  "shapekey.check": {
    args: {
      id: string;
      names?: string[];
      symmetric?: boolean;
      strict?: boolean;
    };
    ret: {id: string, ok: boolean, bad: number, morphs: {name: string, max_mm: number, moved: number, flipped_tris: number, nan: number, asymmetry_mm: number | null}[]};
  };
  "shapekey.copy": {
    args: {
      from: string;
      id: string;
      names?: string[];
      falloff?: number;
    };
    ret: {id: string, copied: number, farthest_mm: number, morphs: object[]};
  };
  "shapekey.edit": {
    args: {
      id: string;
      names?: string[];
      weight?: number;
      rename?: string;
      scale?: number;
      clean?: number;
      remove?: boolean;
    };
    ret: {id: string, morphs: {name: string, weight: number}[]};
  };
  "shapekey.list": {
    args: {
      id: string;
    };
    ret: {id: string, verts: number, morphs: {name: string, weight: number, moved: number, max_mm: number, normals: boolean}[]};
  };
  "shapekey.make": {
    args: {
      id: string;
      name: string;
      target?: string;
      brush?: {kind: "grab" | "inflate" | "scale", at: [number, number, number], radius: number, offset?: [number, number, number], amount?: number, by?: number | [number, number, number]}[];
      weight?: number;
      normals?: boolean;
    };
    ret: {id: string, verts: number, tris: number, morphs: {name: string, weight: number, moved: number, max_mm: number, normals: boolean}[]};
  };
  "shapekey.mirror": {
    args: {
      id: string;
      name: string;
      as?: string;
      axis?: string;
      tol?: number;
    };
    ret: {id: string, unmatched: number, morphs: object[]};
  };
  "shapekey.normals": {
    args: {
      id: string;
      names?: string[];
    };
    ret: {id: string, done: string[]};
  };
  "shapekey.split": {
    args: {
      id: string;
      name: string;
      left?: string;
      right?: string;
      axis?: string;
      blend?: number;
      remove?: boolean;
    };
    ret: {id: string, morphs: object[]};
  };
  "splat.drop": {
    args: {
      id: string;
    };
    ret: null;
  };
  "splat.load": {
    args: {
      path: string;
      id: string;
      up?: string;
      at?: [number, number, number];
      yaw?: number;
      scale?: number;
    };
    ret: {id: string, count: number, degree: number};
  };
  "stage.list": {
    args: {};
    ret: {objects: {id: string, verts: number, tris: number, size: [number, number, number], min: [number, number, number], max: [number, number, number], mats: string[], instances?: number}[], materials: string[], textures: object[], rigs: object[], clips: object[]};
  };
  "stage.shade": {
    args: {
      ids?: string | string[];
      amount?: number;
      wear?: Record<string, number>;
      samples?: number;
      sparse?: boolean;
      slack?: number;
      coarse?: number;
      among?: string[];
      skip?: string[];
    };
    ret: {objects: number, verts?: number};
  };
  "stone.break": {
    args: {
      id: string;
      at: [number, number, number];
      normal?: [number, number, number];
      rough?: number;
      course?: number;
      block?: number;
      detail?: number;
      mat?: string;
      into?: string;
      seed?: number;
      crease?: number;
    };
    ret: {id: string, verts: number, tris: number, size: [number, number, number], solid: {closed: boolean, volume: number | null}};
  };
  "stone.joints": {
    args: {
      id: string;
      course?: number;
      block?: number;
      vary?: number;
      width?: number;
      depth?: number;
      uneven?: number;
      base?: number;
      around?: [number, number];
      detail?: number;
      max_tris?: number;
      tint?: number;
      seed?: number;
      crease?: number;
    };
    ret: {id: string, verts: number, tris: number, size: [number, number, number], warnings?: string[]};
  };
  "stone.rock": {
    args: {
      id: string;
      size?: number | [number, number, number];
      facets?: number;
      rough?: number;
      freq?: number;
      detail?: number;
      crease?: number;
      seed?: number;
      mat?: string;
      at?: [number, number, number];
      rot?: [number, number, number];
      scale?: number | [number, number, number];
    };
    ret: {id: string, added: {verts: number, tris: number}, verts: number, tris: number, size: [number, number, number]};
  };
  "stone.weather": {
    args: {
      id: string;
      wear?: number;
      chips?: number;
      chip?: number;
      cracks?: number;
      crack_width?: number;
      crack_depth?: number;
      crack_size?: number;
      pits?: number;
      pit?: number;
      spall?: number;
      spall_depth?: number;
      spall_size?: number;
      rough?: number;
      rough_size?: number;
      detail?: number;
      max_tris?: number;
      tint?: number;
      angle?: number;
      seed?: number;
      crease?: number;
    };
    ret: {id: string, verts: number, tris: number, size: [number, number, number], before: number, edges: number, chips: number, detail: number, solid: {closed: boolean, volume: number | null}, warnings?: string[]};
  };
  "tex.from_image": {
    args: {
      id: string;
      path?: string;
      tex?: string;
      tile?: number;
      size?: number;
      seamless?: boolean;
      grow?: number | [number, number];
      patch?: number;
      seed?: number;
      flatten?: number;
      relief?: number;
      detail?: number;
      invert?: boolean;
      rough?: number | [number, number];
      metal?: number;
      ao?: number;
    };
    ret: {id: string, tile: number, size: [number, number], textures: string[]};
  };
  "tex.load": {
    args: {
      id: string;
      path: string;
      srgb?: boolean;
      normal?: string;
      max?: number;
    };
    ret: {id: string, size: [number, number]};
  };
  "tex.make": {
    args: {
      id: string;
      kind?: string;
      size?: number;
      a?: [number, number, number] | string;
      b?: [number, number, number] | string;
      n?: number;
      seed?: number;
      srgb?: boolean;
    };
    ret: {id: string, size: [number, number]};
  };
  "tex.save": {
    args: {
      id: string;
      path: string;
      format?: string;
      mips?: boolean;
      zlib?: boolean;
    };
    ret: {id: string, path: string, bytes: number, psnr_db: number};
  };
  "tex.surface": {
    args: {
      id: string;
      layers: {shape: string, size: number | number[], color?: string | string[], mix?: number, bump?: number, rough?: number, metal?: number, amount?: number, gap?: number, shift?: number, twill?: number, vary?: number, turn?: number, seed?: number}[];
      over?: string;
      color?: string | [number, number, number];
      plain?: boolean;
      bricks?: boolean;
      rough?: number;
      metal?: number;
      tile?: number;
      near?: number;
      reach?: number;
      size?: number;
      seed?: number;
    };
    ret: {id: string, tile: [number, number], size: [number, number], faint: {layer: number, shape: string, finest_mm: number, tile_m: number, because: number, because_shape: string}[], lift: number, rough: boolean};
  };
  "uv.box": {
    args: {
      id: string;
      into?: string;
      size?: number;
      grain?: string;
      from?: [number, number];
    };
    ret: {id: string, verts: number, tris: number, into: string, size: number, faces_by_axis: [number, number, number]};
  };
  "uv.drop": {
    args: {
      id: string;
    };
    ret: {id: string, verts: number, tris: number};
  };
  "uv.picture": {
    args: {
      id: string;
    };
    ret: {id: string, verts: number, tris: number, min: [number, number, number], max: [number, number, number]};
  };
  "uv.swap": {
    args: {
      id: string;
    };
    ret: {id: string, verts: number, tris: number};
  };
  "uv.unwrap": {
    args: {
      id: string;
      keep_mats?: boolean;
      into?: string;
      cone?: number;
      min_tris?: number;
      size?: number;
      pad?: number;
      relax?: number;
      crease?: number;
    };
    ret: {id: string, verts: number, tris: number, into: string, mats: string[], charts: number, conformal: number, fill: number, texels_per_m: number, stretch: [number, number], carried: object | null};
  };
  "view.pick": {
    args: {
      at: [number, number][];
      view?: string;
      ref?: string;
      ids?: string | string[];
    };
    ret: {hits: ({at: [number, number, number], normal: [number, number, number], id: string, mat: string, nth: number, piece?: string} | null)[]};
  };
  "view.sheet": {
    args: {
      path: string;
      ids?: string | string[];
      views?: string[];
      cell?: number;
      aa?: number;
      mode?: string;
    };
    ret: {path: string, size: [number, number], cells: {view: string, rect: [number, number, number, number]}[], tris: number};
  };
}

interface LivwerkCommands {
  "camera.look": {
    args: {
      position?: number[];
      target?: number[];
      forward?: number[];
      up?: number[];
      heading?: number;
      tilt?: number;
      distance?: number;
      fov?: number;
      shift?: number[];
    };
    ret: any;
  };
  "fog.set": {
    args: {
      density?: number;
      start?: number;
      low?: number;
      height?: number;
      falloff?: number;
      aniso?: number;
      patch?: number;
      patch_size?: number;
      color?: number[];
      sun?: number[];
    };
    ret: any;
  };
  "light.ambient": {
    args: {
      sky?: [number, number, number];
      ground?: [number, number, number];
    };
    ret: {sky: number[], ground: number[]};
  };
  "light.env": {
    args: {
      sky?: [number, number, number];
      horizon?: [number, number, number];
      ground?: [number, number, number];
      reset?: boolean;
    };
    ret: {sky: number[], horizon: number[], ground: number[]};
  };
  "light.envmap": {
    args: {
      path?: string;
      gain?: number;
      rotate?: number;
      background?: number | false;
      off?: boolean;
    };
    ret: any;
  };
  "light.list": {
    args: {};
    ret: {key: {yaw: number, pitch: number, color: number[], intensity: number} | null, more: Record<string, {yaw: number, pitch: number, color: number[], intensity: number}>, ambient: {sky: number[], ground: number[]}, env: {sky: number[], horizon: number[], ground: number[]}};
  };
  "light.rig": {
    args: {
      name: string;
      yaw?: number;
    };
    ret: {key: object | null, more: Record<string, object>, ambient: object, env: object};
  };
  "light.set": {
    args: {
      name?: string;
      yaw?: number;
      pitch?: number;
      color?: [number, number, number];
      intensity?: number;
      size?: number;
      aspect?: number;
      box?: number;
      focus?: number;
      position?: [number, number, number] | false;
      target?: [number, number, number] | false;
      range?: number;
      radius?: number;
      cone?: number;
      soft?: number;
      shadow?: boolean;
      remove?: boolean;
    };
    ret: {yaw: number, pitch: number, color: number[], intensity: number, size: number, aspect: number, box: number, focus: number, name?: string, position?: number[], target?: number[], range?: number, radius?: number, cone?: number, soft?: number, shadow?: false} | {name: string, removed: boolean};
  };
  "look.params": {
    args: {
      style?: string;
    };
    ret: any;
  };
  "render.set": {
    args: {
      background?: number[] | number[][];
      dof?: number;
      focus?: number;
      exposure?: number;
    };
    ret: any;
  };
  "style.set": {
    args: {
      name?: string;
      set?: Record<string, number>;
      reset?: boolean;
    };
    ret: any;
  };
}

type LivwerkName = keyof LivwerkCommands;
type LivwerkArgs<K extends LivwerkName> = LivwerkCommands[K]["args"];
type LivwerkRet<K extends LivwerkName> = LivwerkCommands[K]["ret"];
interface LivwerkCheckFailed { failed: true; code: string; msg: string; ctx?: Record<string, unknown>; hint?: string }
type LivwerkVars = Record<string, any>;

interface Livwerk {
  call<K extends LivwerkName>(name: K, ...args: {} extends LivwerkArgs<K> ? [args?: LivwerkArgs<K>] : [args: LivwerkArgs<K>]): LivwerkRet<K>;
  call(name: string, args?: unknown): any;
  var<T extends number | string>(name: string, dflt: T): number | string;
  var(name: string): number | string | undefined;
  echo(text: unknown): void;
  vars(o?: Record<string, number | string>, base?: Record<string, string>): LivwerkVars;
  def(vars: LivwerkVars, name: string, value: number): void;
  repeat(vars: LivwerkVars, name: string, n: number, body: () => void): void;
  bake: {
    ao(args: LivwerkArgs<"bake.ao">): LivwerkRet<"bake.ao">;
    card(args: LivwerkArgs<"bake.card">): LivwerkRet<"bake.card">;
    curvature(args: LivwerkArgs<"bake.curvature">): LivwerkRet<"bake.curvature">;
    grime(args: LivwerkArgs<"bake.grime">): LivwerkRet<"bake.grime">;
    layers(args: LivwerkArgs<"bake.layers">): LivwerkRet<"bake.layers">;
    pattern(args: LivwerkArgs<"bake.pattern">): LivwerkRet<"bake.pattern">;
    project(args: LivwerkArgs<"bake.project">): LivwerkRet<"bake.project">;
    relief(args: LivwerkArgs<"bake.relief">): LivwerkRet<"bake.relief">;
    textures(args: LivwerkArgs<"bake.textures">): LivwerkRet<"bake.textures">;
    thickness(args: LivwerkArgs<"bake.thickness">): LivwerkRet<"bake.thickness">;
  };
  clean: {
    auto(args: LivwerkArgs<"clean.auto">): LivwerkRet<"clean.auto">;
    compare(args: LivwerkArgs<"clean.compare">): LivwerkRet<"clean.compare">;
    outer(args: LivwerkArgs<"clean.outer">): LivwerkRet<"clean.outer">;
    simplify(args: LivwerkArgs<"clean.simplify">): LivwerkRet<"clean.simplify">;
  };
  clip: {
    check(args: LivwerkArgs<"clip.check">): LivwerkRet<"clip.check">;
    gait(args: LivwerkArgs<"clip.gait">): LivwerkRet<"clip.gait">;
    ik(args: LivwerkArgs<"clip.ik">): LivwerkRet<"clip.ik">;
    lipsync(args: LivwerkArgs<"clip.lipsync">): LivwerkRet<"clip.lipsync">;
    make(args: LivwerkArgs<"clip.make">): LivwerkRet<"clip.make">;
    morph(args: LivwerkArgs<"clip.morph">): LivwerkRet<"clip.morph">;
    plant(args: LivwerkArgs<"clip.plant">): LivwerkRet<"clip.plant">;
    pose(args?: LivwerkArgs<"clip.pose">): LivwerkRet<"clip.pose">;
    retarget(args: LivwerkArgs<"clip.retarget">): LivwerkRet<"clip.retarget">;
    sheet(args: LivwerkArgs<"clip.sheet">): LivwerkRet<"clip.sheet">;
    wave(args: LivwerkArgs<"clip.wave">): LivwerkRet<"clip.wave">;
  };
  file: {
    blend_assets(args: LivwerkArgs<"file.blend_assets">): LivwerkRet<"file.blend_assets">;
    blend_curves(args: LivwerkArgs<"file.blend_curves">): LivwerkRet<"file.blend_curves">;
    blend_export(args: LivwerkArgs<"file.blend_export">): LivwerkRet<"file.blend_export">;
    blend_info(args: LivwerkArgs<"file.blend_info">): LivwerkRet<"file.blend_info">;
    blend_poses(args: LivwerkArgs<"file.blend_poses">): LivwerkRet<"file.blend_poses">;
    blend_rigs(args: LivwerkArgs<"file.blend_rigs">): LivwerkRet<"file.blend_rigs">;
    blend_solve(args: LivwerkArgs<"file.blend_solve">): LivwerkRet<"file.blend_solve">;
    blend_texts(args: LivwerkArgs<"file.blend_texts">): LivwerkRet<"file.blend_texts">;
    load(args: LivwerkArgs<"file.load">): LivwerkRet<"file.load">;
    save(args: LivwerkArgs<"file.save">): LivwerkRet<"file.save">;
  };
  film: {
    frames(args: LivwerkArgs<"film.frames">): LivwerkRet<"film.frames">;
    render(args: LivwerkArgs<"film.render">): LivwerkRet<"film.render">;
    sky(args?: LivwerkArgs<"film.sky">): LivwerkRet<"film.sky">;
    video(args: LivwerkArgs<"film.video">): LivwerkRet<"film.video">;
  };
  garment: {
    drape(args: LivwerkArgs<"garment.drape">): LivwerkRet<"garment.drape">;
    settle(args: LivwerkArgs<"garment.settle">): LivwerkRet<"garment.settle">;
    sew(args: LivwerkArgs<"garment.sew">): LivwerkRet<"garment.sew">;
  };
  img: {
    compare(args: LivwerkArgs<"img.compare">): LivwerkRet<"img.compare">;
  };
  lod: {
    make(args: LivwerkArgs<"lod.make">): LivwerkRet<"lod.make">;
  };
  mat: {
    assign(args: LivwerkArgs<"mat.assign">): LivwerkRet<"mat.assign">;
    set(args: LivwerkArgs<"mat.set">): LivwerkRet<"mat.set">;
  };
  mesh: {
    array(args: LivwerkArgs<"mesh.array">): LivwerkRet<"mesh.array">;
    bend(args: LivwerkArgs<"mesh.bend">): LivwerkRet<"mesh.bend">;
    bevel(args: LivwerkArgs<"mesh.bevel">): LivwerkRet<"mesh.bevel">;
    boolean(args: LivwerkArgs<"mesh.boolean">): LivwerkRet<"mesh.boolean">;
    box(args: LivwerkArgs<"mesh.box">): LivwerkRet<"mesh.box">;
    capsule(args: LivwerkArgs<"mesh.capsule">): LivwerkRet<"mesh.capsule">;
    check(args?: LivwerkArgs<"mesh.check">): LivwerkRet<"mesh.check">;
    colors(args: LivwerkArgs<"mesh.colors">): LivwerkRet<"mesh.colors">;
    copy(args: LivwerkArgs<"mesh.copy">): LivwerkRet<"mesh.copy">;
    cylinder(args: LivwerkArgs<"mesh.cylinder">): LivwerkRet<"mesh.cylinder">;
    delete(args: LivwerkArgs<"mesh.delete">): LivwerkRet<"mesh.delete">;
    displace(args: LivwerkArgs<"mesh.displace">): LivwerkRet<"mesh.displace">;
    extrude(args: LivwerkArgs<"mesh.extrude">): LivwerkRet<"mesh.extrude">;
    fill(args: LivwerkArgs<"mesh.fill">): LivwerkRet<"mesh.fill">;
    flip(args: LivwerkArgs<"mesh.flip">): LivwerkRet<"mesh.flip">;
    fuse(args: LivwerkArgs<"mesh.fuse">): LivwerkRet<"mesh.fuse">;
    hair(args: LivwerkArgs<"mesh.hair">): LivwerkRet<"mesh.hair">;
    heightfield(args: LivwerkArgs<"mesh.heightfield">): LivwerkRet<"mesh.heightfield">;
    join(args: LivwerkArgs<"mesh.join">): LivwerkRet<"mesh.join">;
    lathe(args: LivwerkArgs<"mesh.lathe">): LivwerkRet<"mesh.lathe">;
    lattice(args: LivwerkArgs<"mesh.lattice">): LivwerkRet<"mesh.lattice">;
    mirror(args: LivwerkArgs<"mesh.mirror">): LivwerkRet<"mesh.mirror">;
    move(args: LivwerkArgs<"mesh.move">): LivwerkRet<"mesh.move">;
    normals(args: LivwerkArgs<"mesh.normals">): LivwerkRet<"mesh.normals">;
    pivot(args: LivwerkArgs<"mesh.pivot">): LivwerkRet<"mesh.pivot">;
    place(args: LivwerkArgs<"mesh.place">): LivwerkRet<"mesh.place">;
    plane(args: LivwerkArgs<"mesh.plane">): LivwerkRet<"mesh.plane">;
    pull(args: LivwerkArgs<"mesh.pull">): LivwerkRet<"mesh.pull">;
    quadify(args: LivwerkArgs<"mesh.quadify">): LivwerkRet<"mesh.quadify">;
    quality(args: LivwerkArgs<"mesh.quality">): LivwerkRet<"mesh.quality">;
    rails(args: LivwerkArgs<"mesh.rails">): LivwerkRet<"mesh.rails">;
    raw(args: LivwerkArgs<"mesh.raw">): LivwerkRet<"mesh.raw">;
    realize(args: LivwerkArgs<"mesh.realize">): LivwerkRet<"mesh.realize">;
    recipe(args: LivwerkArgs<"mesh.recipe">): LivwerkRet<"mesh.recipe">;
    relax(args: LivwerkArgs<"mesh.relax">): LivwerkRet<"mesh.relax">;
    retopo(args: LivwerkArgs<"mesh.retopo">): LivwerkRet<"mesh.retopo">;
    select(args: LivwerkArgs<"mesh.select">): LivwerkRet<"mesh.select">;
    shell(args: LivwerkArgs<"mesh.shell">): LivwerkRet<"mesh.shell">;
    shrinkwrap(args: LivwerkArgs<"mesh.shrinkwrap">): LivwerkRet<"mesh.shrinkwrap">;
    sign(args: LivwerkArgs<"mesh.sign">): LivwerkRet<"mesh.sign">;
    solidify(args: LivwerkArgs<"mesh.solidify">): LivwerkRet<"mesh.solidify">;
    sphere(args: LivwerkArgs<"mesh.sphere">): LivwerkRet<"mesh.sphere">;
    split(args: LivwerkArgs<"mesh.split">): LivwerkRet<"mesh.split">;
    subdivide(args: LivwerkArgs<"mesh.subdivide">): LivwerkRet<"mesh.subdivide">;
    sweep(args: LivwerkArgs<"mesh.sweep">): LivwerkRet<"mesh.sweep">;
    taper(args: LivwerkArgs<"mesh.taper">): LivwerkRet<"mesh.taper">;
    text(args: LivwerkArgs<"mesh.text">): LivwerkRet<"mesh.text">;
    thread(args: LivwerkArgs<"mesh.thread">): LivwerkRet<"mesh.thread">;
    tint(args: LivwerkArgs<"mesh.tint">): LivwerkRet<"mesh.tint">;
    torus(args: LivwerkArgs<"mesh.torus">): LivwerkRet<"mesh.torus">;
    tree(args: LivwerkArgs<"mesh.tree">): LivwerkRet<"mesh.tree">;
    twist(args: LivwerkArgs<"mesh.twist">): LivwerkRet<"mesh.twist">;
    weld(args: LivwerkArgs<"mesh.weld">): LivwerkRet<"mesh.weld">;
    wrap(args: LivwerkArgs<"mesh.wrap">): LivwerkRet<"mesh.wrap">;
  };
  phys: {
    set(args: LivwerkArgs<"phys.set">): LivwerkRet<"phys.set">;
  };
  print: {
    check(args?: LivwerkArgs<"print.check">): LivwerkRet<"print.check">;
  };
  ref: {
    compare(args: LivwerkArgs<"ref.compare">): LivwerkRet<"ref.compare">;
    grid(args: LivwerkArgs<"ref.grid">): LivwerkRet<"ref.grid">;
    solve(args: LivwerkArgs<"ref.solve">): LivwerkRet<"ref.solve">;
  };
  rig: {
    attach(args: LivwerkArgs<"rig.attach">): LivwerkRet<"rig.attach">;
    check(args: LivwerkArgs<"rig.check">): LivwerkRet<"rig.check">;
    copy(args: LivwerkArgs<"rig.copy">): LivwerkRet<"rig.copy">;
    fit(args: LivwerkArgs<"rig.fit">): LivwerkRet<"rig.fit">;
    list(args: LivwerkArgs<"rig.list">): LivwerkRet<"rig.list">;
    make(args: LivwerkArgs<"rig.make">): LivwerkRet<"rig.make">;
    skin(args: LivwerkArgs<"rig.skin">): LivwerkRet<"rig.skin">;
    unpose(args: LivwerkArgs<"rig.unpose">): LivwerkRet<"rig.unpose">;
  };
  scatter: {
    crowd(args: LivwerkArgs<"scatter.crowd">): LivwerkRet<"scatter.crowd">;
  };
  scene: {
    pack(args: LivwerkArgs<"scene.pack">): LivwerkRet<"scene.pack">;
  };
  sculpt: {
    folds(args: LivwerkArgs<"sculpt.folds">): LivwerkRet<"sculpt.folds">;
    form(args: LivwerkArgs<"sculpt.form">): LivwerkRet<"sculpt.form">;
    hand(args: LivwerkArgs<"sculpt.hand">): LivwerkRet<"sculpt.hand">;
    mask(args: LivwerkArgs<"sculpt.mask">): LivwerkRet<"sculpt.mask">;
    remesh(args: LivwerkArgs<"sculpt.remesh">): LivwerkRet<"sculpt.remesh">;
    stroke(args: LivwerkArgs<"sculpt.stroke">): LivwerkRet<"sculpt.stroke">;
  };
  shapekey: {
    bake(args: LivwerkArgs<"shapekey.bake">): LivwerkRet<"shapekey.bake">;
    check(args: LivwerkArgs<"shapekey.check">): LivwerkRet<"shapekey.check">;
    copy(args: LivwerkArgs<"shapekey.copy">): LivwerkRet<"shapekey.copy">;
    edit(args: LivwerkArgs<"shapekey.edit">): LivwerkRet<"shapekey.edit">;
    list(args: LivwerkArgs<"shapekey.list">): LivwerkRet<"shapekey.list">;
    make(args: LivwerkArgs<"shapekey.make">): LivwerkRet<"shapekey.make">;
    mirror(args: LivwerkArgs<"shapekey.mirror">): LivwerkRet<"shapekey.mirror">;
    normals(args: LivwerkArgs<"shapekey.normals">): LivwerkRet<"shapekey.normals">;
    split(args: LivwerkArgs<"shapekey.split">): LivwerkRet<"shapekey.split">;
  };
  splat: {
    drop(args: LivwerkArgs<"splat.drop">): LivwerkRet<"splat.drop">;
    load(args: LivwerkArgs<"splat.load">): LivwerkRet<"splat.load">;
  };
  stage: {
    list(args?: LivwerkArgs<"stage.list">): LivwerkRet<"stage.list">;
    shade(args?: LivwerkArgs<"stage.shade">): LivwerkRet<"stage.shade">;
  };
  stone: {
    break(args: LivwerkArgs<"stone.break">): LivwerkRet<"stone.break">;
    joints(args: LivwerkArgs<"stone.joints">): LivwerkRet<"stone.joints">;
    rock(args: LivwerkArgs<"stone.rock">): LivwerkRet<"stone.rock">;
    weather(args: LivwerkArgs<"stone.weather">): LivwerkRet<"stone.weather">;
  };
  tex: {
    from_image(args: LivwerkArgs<"tex.from_image">): LivwerkRet<"tex.from_image">;
    load(args: LivwerkArgs<"tex.load">): LivwerkRet<"tex.load">;
    make(args: LivwerkArgs<"tex.make">): LivwerkRet<"tex.make">;
    save(args: LivwerkArgs<"tex.save">): LivwerkRet<"tex.save">;
    surface(args: LivwerkArgs<"tex.surface">): LivwerkRet<"tex.surface">;
  };
  uv: {
    box(args: LivwerkArgs<"uv.box">): LivwerkRet<"uv.box">;
    drop(args: LivwerkArgs<"uv.drop">): LivwerkRet<"uv.drop">;
    picture(args: LivwerkArgs<"uv.picture">): LivwerkRet<"uv.picture">;
    swap(args: LivwerkArgs<"uv.swap">): LivwerkRet<"uv.swap">;
    unwrap(args: LivwerkArgs<"uv.unwrap">): LivwerkRet<"uv.unwrap">;
  };
  view: {
    pick(args: LivwerkArgs<"view.pick">): LivwerkRet<"view.pick">;
    sheet(args: LivwerkArgs<"view.sheet">): LivwerkRet<"view.sheet">;
  };
  camera: {
    look(args?: LivwerkArgs<"camera.look">): LivwerkRet<"camera.look">;
  };
  fog: {
    set(args?: LivwerkArgs<"fog.set">): LivwerkRet<"fog.set">;
  };
  light: {
    ambient(args?: LivwerkArgs<"light.ambient">): LivwerkRet<"light.ambient">;
    env(args?: LivwerkArgs<"light.env">): LivwerkRet<"light.env">;
    envmap(args?: LivwerkArgs<"light.envmap">): LivwerkRet<"light.envmap">;
    list(args?: LivwerkArgs<"light.list">): LivwerkRet<"light.list">;
    rig(args: LivwerkArgs<"light.rig">): LivwerkRet<"light.rig">;
    set(args?: LivwerkArgs<"light.set">): LivwerkRet<"light.set">;
  };
  look: {
    params(args?: LivwerkArgs<"look.params">): LivwerkRet<"look.params">;
  };
  render: {
    set(args?: LivwerkArgs<"render.set">): LivwerkRet<"render.set">;
  };
  style: {
    set(args?: LivwerkArgs<"style.set">): LivwerkRet<"style.set">;
  };
}
var livwerk: Livwerk;
var forge: Livwerk;
type Forge = Livwerk;
type ForgeCommands = LivwerkCommands;
type ForgeName = LivwerkName;
type ForgeVars = LivwerkVars;
type ForgeCheckFailed = LivwerkCheckFailed;
type ForgeArgs<K extends LivwerkName> = LivwerkArgs<K>;
type ForgeRet<K extends LivwerkName> = LivwerkRet<K>;

var fm: { [name: string]: (...a: number[]) => number; sin(x: number): number; cos(x: number): number; tan(x: number): number; asin(x: number): number; acos(x: number): number; atan(x: number): number; atan2(y: number, x: number): number; exp(x: number): number; log(x: number): number; pow(x: number, y: number): number; sqrt(x: number): number };
function sind(deg: number): number;
function cosd(deg: number): number;
function tand(deg: number): number;
function asind(x: number): number;
function acosd(x: number): number;
function atand(x: number): number;
function atan2d(y: number, x: number): number;
function rand(n: number): number;
function mod(a: number, b: number): number;
function round(x: number): number;
function clamp(x: number, lo: number, hi: number): number;
function lerp(a: number, b: number, t: number): number;
function show(x: number): string;
function num(x: number): number;
function flag(x: number): boolean;
function text(x: unknown): string;

type V3 = [number, number, number];
type Many<T> = T | T[];
type Side = "left" | "right" | "up" | "down" | "front" | "back" | "ownLeft" | "ownRight";
type Words = { [k in Side]?: number };
type Offs = { [k in Side]?: number | `${number}%` };
type Tuned = { readonly tune: unique symbol };
type Param = number | string | boolean | ({ value: unknown } & ParamMore);
interface ParamMore { role?: string; min?: number; max?: number; step?: number; unit?: string; of?: unknown[]; note?: string }
interface SlotDef { type: string; note?: string; fallback?: string; match?: Record<string, number> }
type PartOptions = Record<string, unknown> & { preset?: string; slots?: Record<string, PartFactory> };
interface PartFactory { (o?: PartOptions): Piece; derive(defaults: PartOptions, target?: { slot: string }): PartFactory; theme(roles: Record<string, Look | Hex>, target?: { slot: string }): PartFactory }
interface PartDef { provide?: string; slots?: Record<string, SlotDef>; name: string; tags?: string[]; note?: string; params: Record<string, Param>; presets?: Record<string, Record<string, unknown>>; error?: number }
type Face = "top" | "bottom" | "left" | "right" | "front" | "back" | "upright";
type Dot = [x: number, y: number] | { at: [x: number, y: number]; round?: number };
type Rim = [radius: number, height: number] | { radius: number; height: number; round?: number };
type Hex = `#${string}` | [r: number, g: number, b: number];
type MM = number | [number, number];
interface Layer { noise?: MM; grid?: MM; drip?: MM; top?: number; foot?: number; hollow?: number; edge?: number; from?: Many<string | Piece>; off?: boolean; color?: Hex | Hex[]; mix?: number; bump?: number; rough?: number; metal?: number; amount?: number; gap?: number; shift?: number; vary?: number; turn?: number; seed?: number }
interface Skin { name?: string; color?: Hex; metal?: number; rough?: number; coat?: number; coat_rough?: number; clear?: number; ior?: number; alpha?: number; sheen?: number | Hex; soft?: number; soft_color?: Hex; glow?: Hex | { color?: Hex; temperature?: number; power?: number }; strand?: boolean; two_sided?: boolean; on?: Layer | Layer[]; tile?: number; seed?: number; size?: number; each?: { color?: number; rough?: number }; game?: Record<string, number | number[]> }
interface Worn { readonly mat: string; with(o: Skin): Worn }
type Look = Skin | { mat: string } | ((o?: object) => { mat: string }) | Stock<any, any> | Hewn;
interface Hit { point: V3; normal: V3; distance: number; piece: string }
type Where = Piece | Spot | V3 | Hit | typeof ground;
interface Noise { amount: number; freq?: number; octaves?: number; seed?: number }
interface Make { mat?: Look; round?: number | false; noise?: number | Noise; segs?: number; crease?: number; grain?: Flank | V3 | "along"; key?: string | number; tags?: Many<string>; float?: boolean; through?: boolean; grow?: unknown; sym?: unknown }
interface Long extends Make { flat?: number; up?: V3; curve?: boolean; sag?: number; over?: Many<Piece>; lift?: number }
interface Ray { origin: V3 | Where; direction: V3; far?: number }
interface Around { height: number | `${number}%`; azimuth?: number; offset?: number; reach?: number; axis?: [x: number, z: number]; space?: "local" | "world"; hit?: "outermost" | "innermost" | "all"; miss?: "null" | "error" }
interface Put { sink?: number | boolean | `${number}%`; gap?: number; lean?: Words; spin?: number; follow?: boolean; float?: boolean; through?: boolean; by?: Grip | Where }
type Grip = "origin" | "center" | "bottom" | "top" | "left" | "right" | "front" | "back" | "tip" | "root" | (string & {});
type At = Put & Offs & { u?: number | `${number}%`; v?: number | `${number}%` };
interface SocketHow { at?: Where; facing?: Side | V3; size?: number | [min: number, max: number]; depth?: number; turn?: [min: number, max: number]; gap?: number; by?: string; note?: string }
interface Socket extends Spot { readonly name: string }
interface Spot { slide(o: Offs & { u?: number | `${number}%`; v?: number | `${number}%` }): Spot; turn(o: Words): Spot }
interface Line extends Spot { readonly radius: number }
interface Hole extends Line { readonly depth: number; readonly size: [number, number]; readonly through: boolean; readonly far: Hole }
type Flank = "top" | "bottom" | "left" | "right" | "front" | "back";
type End = Where | Line;
type Bond = { gap?: number; name?: string } & (
  | { mate: [End, End] } | { align: [End, End] } | { coaxial: [End, End]; spin?: number } | { distance: [End, End]; value: number } | { angle: [End, End]; value: number }
  | { tangent: [End, End]; inside?: boolean } | { on: [End, End] } | { pin: [End, End] } | { even: Many<Piece>[]; between: [End, End] } | { fix: Many<Piece>[] }
  | { hinge: [End, End]; range?: [number, number]; value?: number; seat?: [End, End] } | { rail: [End, End]; range?: [number, number]; value?: number } | { gear: [string, string]; ratio: number; base?: number }
  | { stair: [Where, Line]; width?: number; run?: number; steps?: number; side?: "left" | "right" | "front" | "back"; turn?: "none" | "L" | "U"; guard?: "left" | "right" | "both"; mat?: Look | Look[]; make?: (s: { rise: number; run: number; width: number; steps: number; riser: number; tread: number }) => Piece }
  | { roof: Many<Piece>; pitch?: number; eave?: number; verge?: number; thick?: number; shape?: "gable" | "hip" | "flat"; along?: "left" | "front"; wall?: number; gutter?: number; gable?: Look; mat?: Look; make?: (s: { span: number; long: number; pitch: number; eave: number; verge: number; thick: number }) => Piece }
  | { route: [End | string, End | string]; radius?: number; bend?: number; clear?: number; avoid?: Many<Piece>; loose?: boolean; mat?: Look; make?: (s: { points: V3[]; radius: number }) => Piece });
type Snug = { fit: [Piece | ((room: { width: number; height: number; depth: number }) => Piece), Hole]; gap?: number | Partial<Record<Flank, number>>; name?: string; range?: [number, number]; value?: number };
interface Piece {
  readonly name: string;
  readonly mid: V3;
  readonly kids: Piece[];
  readonly top: Spot; readonly bottom: Spot; readonly left: Spot; readonly right: Spot; readonly front: Spot; readonly back: Spot;
  readonly above: Spot; readonly tip: Spot; readonly root: Spot;
  along(t: number): Spot;
  side(o: Words): Spot;
  on(x: Where | ContourTarget, o?: At): this;
  under(x: Where, o?: At): this;
  hang(x: Where, o?: At): this;
  against(x: Where, o?: At): this;
  beside(x: Piece, side: "left" | "right" | "front" | "back", o?: At): this;
  inside(x: Piece, o?: At): this;
  pin(x: Where, o?: At): this;
  at(p: Where, o?: At): this;
  center(p: Where, o?: At): this;
  anchor(name: string, at: Where): this; anchor(name: string): Spot;
  socket(name: string, how: SocketHow): this; socket(name: string): Socket;
  connect(to: Socket | Spot, o?: { by?: string; spin?: number; depth?: number; gap?: number; float?: boolean; through?: boolean }): this;
  shift(o: Words): this;
  lay(to: Exclude<Side, "ownLeft" | "ownRight"> | V3, spin?: number): Piece;
  set(size: Record<string, unknown>): this;
  freeze(): this;
  look(m: Look): this;
  material: Stock<any> | Hewn | Look;
  noise(o: number | Noise): this;
  round(r: number | false, where?: Many<Face>): this;
  hinge(side: "left" | "right" | "top" | "bottom", degrees?: [number, number], opts?: { value: number }): this;
  rail(to: "left" | "right" | "up" | "down" | "front" | "back", metres?: [number, number], opts?: { value: number }): this;
  collide(how?: boolean | "box" | "sphere" | "cylinder" | "hull" | "mesh"): this;
  spot(name: string): Spot;
  grow(k: number | V3): this;
  mirror(): this;
  clone(name?: string, o?: { key?: string | number; tags?: Many<string> }): Piece;
  instance(name?: string, o?: { key?: string | number; tags?: Many<string> }): Piece;
  readonly width: number; readonly height: number; readonly depth: number; readonly key?: string;
  tag(...tags: string[]): this;
  adjust(patch: Skin): this;
  bounds(): { min: V3; max: V3; size: V3; center: V3 };
  raycast<T extends Many<Ray>>(ray: T): T extends Ray[] ? (Hit | null)[] : Hit | null;
  closestPoint<T extends Where | Where[]>(p: T): T extends V3 ? Hit : any;
  normalAt(p: Where): V3;
  contains(p: Where): boolean;
  surface<T extends Many<Around>>(o: T): T extends Around[] ? (Hit | null)[] : Hit | null;
  freeSpace(o?: FreeAsk): Free[];
  sampleSurface(o: { count?: number; spacing?: number; seed?: number }): Hit[];
  volume(): number;
  section(o: { axis?: "x" | "y" | "z"; at?: number | `${number}%` }): { loops: [number, number][][]; area: number; size: [number, number] };
  distanceTo(x: Where): { distance: number; from: V3; to: V3; pieces: string[] };
  overlaps(x: Piece): boolean;
  union(...parts: (Many<Piece | Pair<Piece>> | (Cut & Melt))[]): this;
  subtract(...cutters: (Many<Piece | Pair<Piece>> | Cut)[]): this;
  intersect(...parts: (Many<Piece | Pair<Piece>> | Cut)[]): this;
  tree(): string;
  inner(name: string): Piece;
  select(q: string | Choose): Selection;
  bevel(r: number, where?: Many<Face>): this;
  subdivide(levels?: number, o?: { smooth?: boolean }): this;
  modifier(name: string | number): Modifier;
  modifiers(): { name: string; value: unknown; on: boolean }[];
  lock(...what: ("transform" | "geometry" | "material")[]): this;
  state(name: string, how: Record<string, Pose> | Pose): this;
  toggle(...states: string[]): this;
  onClick(act: () => void): this;
  wear(o?: { amount?: number; color?: Hex; width?: number }): this;
  dust(o?: { amount?: number; color?: Hex; slope?: number }): this;
  fade(o: { direction?: "top" | "bottom"; color: Hex; reach?: number; amount?: number }): this;
  outline(side?: Flank): Contour3;
  readonly axis: Line;
  hole(name?: string): Hole;
  holes(name?: string): Hole[];
  edge(a: Flank, b: Flank): Line;
  edge(at: Flank | Where): Rim3;
  fillet(r: number | number[], at?: V3 | (V3 | Where)[], o?: { crease?: number; skin?: Look }): this;
  readonly seams?: { join: 0 | 1 | 2 | "open"; gap: number; turn: number; bend: number }[]; readonly off?: { most: number; over: number; mean: number; at: V3 };
  bend(to: number | { [k in "left" | "right" | "up" | "down" | "front" | "back"]?: number }, o?: { from?: Flank }): this;
  twist(degrees: number, o?: { from?: Flank }): this;
  taper(to: number | number[], o?: { from?: Flank }): this;
  quads(cell: number): this;
  wrap(on: Piece, o?: { at?: Where; gap?: number; spin?: number }): this;
  corner(a: Flank, b: Flank, c: Flank): Spot;
  pose(values: Record<string, number>): this;
  drag(spot: Spot | Piece, to: Where, o?: { hold?: Many<string> }): { reached: boolean; miss: number; joints: Record<string, number> };
  joints(): Record<string, number>;
  free(): { count: number; loose: number; parts: { part: string; can: string }[] };
  melt(blend: number): this;
  guide(): this;
  named(name: string): this;
  build(): string | string[];
}
type Shape<O> = { (name: string, o: O): Piece; (o: O): Piece; define(defaults: Partial<O>): Defined<O, Piece> };
interface Choose { name?: string; tag?: string; key?: string; material?: string | Look; kind?: string; part?: string; provide?: string; deep?: boolean }
interface Selection extends Omit<Piece[], "shift"> { look(m: Look): this; adjust(patch: Skin): this; grow(k: number): this; shift(o: Words): this; tag(...tags: string[]): this; guide(): this; lock(...what: string[]): this; select(q: string | Choose): Selection; each(fn: (p: Piece, i: number) => void): this; readonly names: string[]; readonly bounds: { min: V3; max: V3; size: V3; center: V3 } | null }
interface Modifier { set(...args: unknown[]): Piece; disable(): Piece; enable(): Piece; remove(): Piece; readonly on: boolean }
interface Pose { left?: number; right?: number; up?: number; down?: number; front?: number; back?: number; spin?: number; lean?: Words; grow?: number; glow?: Hex | boolean; hide?: boolean }
interface FreeAsk { size?: V3; gap?: number; count?: number; on?: Many<Piece | string> }
interface Free { point: V3; normal: V3; size: V3; on: string }
type Pair<T> = { left: T; right: T; each: true };
function kit(version: number): void;
function params<T extends Record<string, Param>>(defs: T): { [k in keyof T]: any };
function tune(name: string, o: { value: number; min: number; max: number; step?: number }): number;
function tune(now?: number): Tuned;
var ball: Shape<{ radius: number | V3 } & Make>;
var box: Shape<{ size: number | V3 } & Make> & CornerBox;
var cyl: Shape<{ radius: number; height: number; top?: number } & Make>;
var cone: Shape<{ radius: number; height: number; top?: number } & Make>;
var rod: Shape<{ radius: number; height: number; top?: number } & Make> & RodSpan;
var torus: Shape<{ radius: number; tube: number } & Make>;
var lathe: Shape<{ profile: Rim[]; curve?: boolean; smooth?: boolean; wave?: Wave } & Make>;
var sphere: typeof ball;
var cylinder: typeof cyl;
var revolve: typeof lathe;
var extrude: typeof plate;
var pipe: typeof tube;
var mesh: typeof solid;
var plate: Shape<{ outline: Dot[]; depth?: number; holes?: Dot[][] } & Make>;
var slab: Shape<{ outline: Dot[]; depth?: number; holes?: Dot[][] } & Make>;
var limb: Shape<{ path: (V3 | Where)[] | Path; radius?: number | number[] } & Long>;
var tube: Shape<{ path: (V3 | Where)[] | Path; radius?: number | number[]; loop?: boolean; section?: Ring; scale?: number | (number | [number, number])[]; twist?: number; to?: Ring } & Long>;
interface Wave { count: number; radius?: number; height?: number; phase?: number; twist?: number }
var surface: Shape<{ fn: (u: number, v: number) => V3; u?: number; v?: number; closeU?: boolean; closeV?: boolean; cap?: boolean; thick?: number } & Make>;
type ProfileName = "ogee" | "bead" | "cove" | "chamfer" | "bullnose" | "ovolo" | "astragal" | "step" | "fillet" | "scotia";
function profile(name: ProfileName, size?: number | [width: number, height: number]): Dot[];
var sweep: Shape<{ path: (V3 | Where)[] | Path | Contour3 | Rim3 | (() => Contour3); profile?: Dot[] | ProfileName; size?: number | [number, number]; loop?: boolean; up?: V3 } & Make>;
type Ring = Dot[] | number | [number, number];
interface Rim3 { readonly points: V3[]; readonly mid: V3; offset(distance: number, lift?: number): Contour3 }
interface Contour3 {
  readonly length: number;
  sample(o: { start?: number } & ({ count: number; spacing?: never } | { spacing: number; count?: never })): V3[];
  round(radius: number, o?: { segs?: number }): Contour3;
  segment(from: number, to: number): V3[];
  readonly points: V3[]; readonly normal: V3; readonly rim: V3[]; offset(distance: number, lift?: number): Contour3 }
type Slice = { at: V3 | Where; section?: Ring; turn?: number; scale?: number | [number, number]; facing?: V3; point?: boolean };
var loft: Shape<{ sections: Slice[]; curve?: boolean; loop?: boolean; caps?: boolean; up?: V3 } & Make>;
type Strand = (V3 | Where)[] | { path: (V3 | Where)[]; fit?: number; fold?: true | { from?: number; to?: number; round?: number | number[] } };
var sheet: Shape<{ lines: Strand[]; thick?: number; weights?: number[][]; through?: boolean; loop?: boolean | [boolean, boolean]; fit?: number; guides?: Strand[]; both?: boolean; face?: Flank | V3 } & Make>;
interface Trace { from: Flank; line: ([number, number] | { at: [number, number]; round?: number })[] | number | [number, number]; at?: [number, number]; curve?: boolean; both?: boolean; through?: boolean; gap?: number; hem?: number; round?: number; lip?: number; duct?: { to: V3 | V3[]; scale?: number } }
var panel: Shape<{ base: Piece; inside?: Trace | Trace[]; outside?: Trace | Trace[]; gap?: number; hem?: number; round?: number; lip?: number; thick?: number; skin?: Look; rim?: true | { hem?: number; round?: number } } & Make>;
var dent: Shape<{ base: Piece; from: Flank; edges: { line: [number, number][]; join?: 0 | 1 | 2 | "open" }[]; depth?: number | [number, number, number][]; both?: boolean } & Make>;
var fill: Shape<{ edges: (Rim3 | Contour3 | Line | (V3 | Where)[])[]; smooth?: 0 | 1 | 2; thick?: number; face?: Flank | V3 } & Make>;
var ribbon: Shape<{ path: (V3 | Where)[] | Path; width?: number | number[]; thick?: number; side?: V3 } & Long>;
interface Raw { pos: V3[]; tris: V3[] | number[]; uv?: [number, number][]; color?: (Hex | V3)[]; nrm?: V3[] }
var solid: Shape<Raw & Make>;
var words: Shape<{ text: string; size?: number; depth?: number; font?: string } & Make>;
var cloth: Shape<{ size: number | [number, number]; cell?: number } & Make>;
function group(name: string, list: Many<Piece | Pair<Piece>>[], o?: Make & { spots?: Record<string, Where>; slots?: Record<string, Piece> }): Piece;
interface Cut { round?: number; chamfer?: number; skin?: Look; keep?: boolean; spots?: Record<string, Where> }
interface Melt { blend?: number; cell?: number; relax?: number; crease?: number }
type Join<O> = { (name: string, ...parts: (Many<Piece | Pair<Piece>> | (O & { mat?: Look; float?: boolean; through?: boolean }))[]): Piece; (...parts: (Many<Piece | Pair<Piece>> | (O & { mat?: Look; float?: boolean; through?: boolean }))[]): Piece };
var union: Join<Cut & Melt>;
var subtract: Join<Cut>;
var intersect: Join<Cut>;
function assemble(name: string, parts: Many<Piece | Pair<Piece>>[], rules: Many<Bond | Snug>[], o?: Make): Piece;
function both<T>(fn: (side: "left" | "right", s: 1 | -1) => T): Pair<T>;
function corners<T>(inset: number | string | [number | string, number | string], fn: (at: At, i: number) => T): T[];
function around<T>(o: { count: number; radius?: number | string; from?: number; span?: number }, fn: (at: At, i: number, deg: number) => T): T[];
interface Likes { plant?: Piece | string; width?: number; height?: number; sun?: [number, number]; wet?: [number, number]; back?: [number, number]; salt?: number; slope?: number; herd?: number; share?: number; apart?: number }
function garden(name: string, plants: Record<string, Likes>, o: { area?: [number, number][] | [number, number][][]; on?: Many<Piece | string>; front?: [number, number][] | [number, number][][]; water?: unknown; sea?: unknown; avoid?: unknown; clear?: number; seed?: number; full?: number; north?: [number, number]; lat?: number; moist?: number; spray?: number; y?: number; cell?: number; path?: string }): { kind: string; at: V3; spin: number; scale: number }[];
type RowPath = [Where, Where] | Piece;
interface ContourTarget { slide(o: Offs): ContourTarget }
function row<T>(o: { along: Contour3; face?: "tangent" | "out" | "in"; start?: number } & ({ count: number; spacing?: never } | { spacing: number; count?: never }), fn: (at: ContourTarget, i: number) => T): T[];
function row<T>(o: { count: number; between: [Contour3, Contour3]; start?: number; ends?: false }, fn: (from: V3, i: number, to: V3) => T): T[];
function row<T>(o: { count: number; between: [RowPath, RowPath]; ends?: boolean; start?: never }, fn: (from: Where, i: number, to: Where) => T): T[];
function row<T>(o: { count: number; gap: number; along?: Side }, fn: (at: At, i: number) => T): T[];
function scatter<T>(o: { count: number; seed?: number; radius?: number | string; apart?: number; square?: boolean }, fn: (at: At, i: number) => T): T[];
interface Swept { ok: boolean; steps: number; most: number; who?: string; range?: [number, number]; stops?: number; joints?: Record<string, number>; part?: string; hits?: string; deep?: number; at?: V3; before?: [string, string, number][]; unchecked?: string[]; rough?: true; stuck?: string }
type RoomGap = number | Partial<Record<Flank, number>>;
interface RoomSize { width: number; height: number; depth: number }
type RoomTrack = number | `${number}%` | `${number}fr` | "auto";
interface Room {
  face(side: Flank, thickness: number): Room;
  inset(gap: RoomGap): Room;
  avoid(o: { along: Side; obstacles: Many<Piece>; gap?: number }): Room[];
  readonly width: number; readonly height: number; readonly depth: number;
  readonly size: V3; readonly center: V3;
  split(o: { along: Side; names?: readonly string[]; gap?: number | "auto"; divider?: PanelInput; count?: number | "auto"; item?: number; tracks?: readonly RoomTrack[] }): Cells;
  fit<P extends Piece>(target: P | ((size: RoomSize) => P), o?: { gap?: RoomGap }): P;
}
type DescribeScalar = string | number | boolean | null;
type DescribeValue = DescribeScalar | DescribeScalar[];
interface DescribeParam {
  locked?: boolean;
  type: "enum" | "int" | "number" | "bool" | "color" | "text" | "look" | "any";
  value: DescribeValue; default: DescribeValue;
  min?: number; max?: number; step?: number; unit?: string; note?: string; role?: string;
  of?: DescribeScalar[]; ofCount?: number;
}
interface PieceSource { site?: string; path?: string; owner?: { part: string; path?: string; origin?: { package: string; file: string } }; slot?: { part: string; name: string; path?: string } }
type PieceJoint = { path: string | null; range: [number, number]; space: "local" } & (
  | { kind: "hinge"; side: "left" | "right" | "top" | "bottom"; unit: "deg"; value?: number }
  | { kind: "rail"; side: "left" | "right" | "up" | "down" | "front" | "back"; unit: "m"; value?: number }
);
interface BoundSlotDescription {
  part: string; derived: boolean; paramCount: number;
  params: Record<string, DescribeParam & { locked?: true }>;
}
interface PieceDescription {
  joints?: PieceJoint[]; jointCount?: number; jointsDeferred?: boolean;
  slotCount?: number; provide?: string; slots?: Record<string, SlotDef & { inheritedFrom?: string; replacement?: string; derived?: boolean; bound?: BoundSlotDescription }>;
  name: string; kind: string; part?: string; title?: string; note?: string;
  preset?: string; presets?: string[]; presetCount?: number;
  paramCount?: number; params?: Record<string, DescribeParam>;
  spots?: string[]; spotCount?: number; childCount?: number;
  children?: { name: string; kind: string; part?: string; provide?: string }[]; deferred?: true;
  source?: PieceSource;
}
type Who = Many<Piece | string>;
interface Near { who: string; gap: number; side: Side }
interface SurfacePath { path?: "spiral" | "ring" | "edge" | V3[]; turns?: number; from?: number; to?: number; start?: number; wave?: number; waves?: number; count?: number; spacing?: number; offset?: number; avoid?: Who; clear?: number; dense?: number; edge?: Flank }
interface OnSurface { point: V3; normal: V3; tangent: V3; azimuth: number; t: number; index: number; piece: string }
function along<T>(target: Piece, o: SurfacePath, fn: (at: OnSurface, i: number) => T): T[];
type Motif = Dot[] | "star" | "dot" | "diamond" | "heart" | "leaf" | "cross" | "snow" | Piece | ((i: number) => Piece);
function pattern(target: Spot | Piece, o: { motif?: Motif; size?: number; mode?: "print" | "emboss" | "engrave" | "inlay" | "cutout" | "decal" | "stitch"; layout?: "grid" | "diamond" | "brick" | "row" | "ring" | "scatter"; spacing?: number | [number, number]; margin?: number; depth?: number; avoid?: Many<Piece>; area?: [width: number, height: number]; turn?: number; seed?: number; mat?: Look; name?: string }): Piece;
function variation(o: { seed?: number; scale?: number; rotation?: number; position?: number; color?: number; roughness?: number }): <T extends Many<Piece>>(list: T) => T;
function wear<T extends Many<Piece>>(on: T, o?: { amount?: number; color?: Hex; width?: number }): T;
function dust<T extends Many<Piece>>(on: T, o?: { amount?: number; color?: Hex; slope?: number }): T;
function fade<T extends Many<Piece>>(on: T, o?: { direction?: "top" | "bottom"; color?: Hex; reach?: number; amount?: number }): T;
function theme<T extends Record<string, unknown>>(themes: Record<string, T>, pick?: string): T & { name: string };
function proportional(base: number, ratio: number, o?: { min?: number; max?: number; step?: number }): number;
function fitInside<P extends Piece>(object: P, container: Piece | Room, o?: { padding?: number; preserveRatio?: boolean; align?: Offs }): P;
function distribute<T extends Piece>(objects: T[], o: { between: [Spot | V3, Spot | V3]; mode?: "equalGap" | "equalCenter" | "ends"; margin?: number }): T[];
var gem: Shape<{ radius: number; cut?: "brilliant" | "emerald" | "princess" | "rose"; color?: Hex } & Make>;
interface MatHow { color?: Hex; finish?: "polished" | "satin" | "brushed" | "aged"; glaze?: number; rough?: number; temperature?: number; power?: number; alpha?: number; weave?: number; deep?: number }
interface LocalEdit { path: string; kind?: string; part?: string; set?: Record<string, unknown>; color?: Hex; look?: Skin; shift?: Words; spin?: number; scale?: number }
var scene: StyleScene & {
  design(who?: Who): { parts: DesignPart[] };
  dependents(who: Who, options?: { deep?: boolean }): string[];
  checkDesign(who?: Who, options?: { tolerance?: number; contact?: boolean; limit?: number }): DesignCheck;
  revise(edits: Many<DesignEdit | TargetEdit>): Revised;
  require<T extends Many<Piece> | string>(who: T, what: Requirement): T;
  graph(options?: { only?: Many<DesignNode["kind"]> }): DesignGraph;
  snapshot(): DesignData;
  restore(data: DesignData | object): { roots: Piece[]; parts: Record<string, Piece>; notes: { part: string; reason: string }[] };
  sync(data: DesignData | object): { updated: string[]; missing: string[] };
  edit(edits: LocalEdit[] | DesignEdit[]): void;
  select(q: string | Choose): Selection;
  nearest(who: Who | V3, o?: { n?: number; within?: number }): Near[];
  above(who: Who, o?: { within?: number }): Near[]; below(who: Who, o?: { within?: number }): Near[];
  inside(who: Who): string[]; touching(who: Who, o?: { gap?: number }): Near[];
  facing(to: View | Who | V3, o?: { of?: Who; within?: number }): { who: string; off: number }[];
  freeSpace(on: Who, o?: FreeAsk): Free[]; emptySpace(on: Who, o?: FreeAsk): Free[];
  report(): any;
  describe(factory: PartFactory, filter?: { param?: string; slot?: string; contract?: boolean }): PieceDescription & { kind: "factory"; derived: boolean };
  describe(piece: Piece, filter?: { param?: string; slot?: string; source?: boolean; joints?: boolean; contract?: boolean }): PieceDescription;
  contour(points: V3[]): Contour3;
  between(a: Spot, b: Spot, o?: { gap?: RoomGap }): Room; between(a: Piece | string, b: Piece | string): string[];
  manual(): void;
  add<T extends Many<Piece | Pair<Piece> | Crowd | string>>(x: T, ...more: Many<Piece | Pair<Piece> | Crowd | string>[]): T;
  get(name: string): Piece;
  bounds: Piece["bounds"]; raycast: Piece["raycast"]; closestPoint: Piece["closestPoint"]; normalAt: Piece["normalAt"]; contains: Piece["contains"]; sampleSurface: Piece["sampleSurface"];
  list(who?: Piece | string): { parts: string[]; size: V3 };
  inspect(who: Many<Piece | string>): any;
  neighbors(who: Many<Piece | string>, o?: { within?: number; n?: number }): { who: string; gap: number; side: Side }[];
  seam(a: Rim3, b: Rim3): Record<"gap" | "turn" | "bend", { most: number; mean: number; at: V3 }>;
  issues(who?: Many<Piece | string>, o?: { n?: number }): any[];
  intersections(who?: Many<Piece | string>, o?: { n?: number; all?: boolean }): { bad: any[]; seated: any };
  floating(who?: Many<Piece | string>, o?: { n?: number }): any[];
  section(o?: { of?: Many<Piece | string>; axis?: "x" | "y" | "z"; at?: number | `${number}%`; full?: boolean }): any;
  visible(cam: View | string, who?: Many<Piece | string>, o?: { aspect?: number; n?: number; deep?: number }): any;
  sweep(who?: Many<Piece | string>): Swept[];
  sweep(who: Many<Piece | string> | undefined, plan: Record<string, [from: number, to: number] | [from: number, to: number, start: number, end: number]>): Swept;
  picture(path: string, o?: { of?: Many<Piece | string>; show?: string[]; from?: View["from"] | [number, number]; axis?: "x" | "y" | "z"; at?: number | string; n?: number }): any;
};
type Span = number | [number, number];
interface Crowd { readonly name: string; readonly count: number; toString(): string }
type Placed = V3 | { at: V3; spin?: number; scale?: number | V3; lean?: Words; kind?: number } | { point: V3; normal?: V3; spin?: number; scale?: number | V3 };
interface CrowdRule { count?: number; on?: Many<Where | string>; area?: [number, number] | [number, number][]; at?: V3; along?: Piece | (Where | [number, number])[] | [number, number][][]; side?: Span; grid?: { on?: Many<Where>; cols?: number; rows?: number; stagger?: number; margin?: Span; size?: [number, number] }; gap?: Span; scale?: Span; turn?: "any" | number | [number, number] | false; lean?: number; sink?: number; follow?: number; slope?: [number, number]; height?: [number, number]; avoid?: Many<Piece | Crowd | string | V3 | { path: Piece | [number, number][]; width?: number }>; clear?: number; map?: string | ((x: number, z: number) => number); clump?: number; loose?: number; skip?: number; eye?: Where; vary?: number; seed?: number }
function crowd(name: string, kinds: Piece | string | (Piece | string | [Piece | string, number])[] | ((k: number) => Piece), rule: CrowdRule | Placed[]): Crowd;
type Size = number | `${number}${"KB" | "MB" | "GB"}`;
function budget(want: "mobile-web" | "web" | "pc" | { target?: "mobile-web" | "web" | "pc"; tris?: number; draws?: number; tex?: Size; file?: Size; side?: number; near?: number }): void;
function detail(how: "fine" | "normal" | "low" | "poly" | number): void;
function look(skin: Skin): Worn;
interface WoodSpec { ring?: number; contrast?: number; color?: Hex; wave?: number; pore?: number; seed?: number; log?: number; vary?: number; streak?: number; red?: number; ray?: number }
interface VeinSpec { vein?: number; gap?: number; color?: Hex; dye?: Hex; contrast?: number; flow?: number; seed?: number; thread?: number; strands?: number; twigs?: number; hairs?: number; fan?: number; rust?: Hex; dark?: Hex; pale?: Hex; grit?: number; block?: V3; net?: number; shard?: number; fill?: number }
interface PoreSpec { band?: number; contrast?: number; color?: Hex; pore?: number; holes?: number; flow?: number; seed?: number; wave?: number; dark?: Hex; pale?: Hex; grit?: number; block?: V3 }
interface CutSpec { w?: number; h?: number; d?: number; grain?: "w" | "h" | "d" | "around"; turn?: number; depth?: number; leaf?: number; match?: "mix" | "slip" | "book"; off?: [number, number]; log?: number; fold?: boolean; tile?: [number, number]; mm?: number; tie?: [number, number]; many?: [number, number]; from?: number; wrap?: boolean }
interface SlabCutSpec extends CutSpec { fullBack?: boolean }
interface LaySpec { to?: Flank | V3; turn?: number; flip?: boolean; vee?: boolean }
interface Stock<S, C = CutSpec> { with(o: S): Stock<S, C>; cut(o?: C): Hewn }
interface Hewn { readonly mat: string; polish(k?: number): Hewn; coat(k?: number): Hewn; fill(k?: number): Hewn; rain(k?: number): Hewn; sheen(k?: number): Hewn; split(mm?: number): Hewn; wear(k?: number): Hewn; turned(k?: number): Hewn; brush(k?: number): Hewn; tarnish(k?: number): Hewn; ripe(k?: number): Hewn; bloom(k?: number): Hewn; bake(k?: number): Hewn }
function wood(o?: WoodSpec): Stock<WoodSpec>;
function stone(o?: VeinSpec): Stock<VeinSpec, SlabCutSpec>;
interface RockSpec { grain?: number; color?: Hex; dark?: Hex; pale?: Hex; black?: number; white?: number; spot?: number; spots?: number; flow?: number; band?: number; layer?: number; cloud?: number; rust?: Hex; stain?: number; seed?: number; block?: V3 }
function rock(o?: RockSpec): Stock<RockSpec, SlabCutSpec>;
function faces(list: Hewn[], o?: { width?: number; mm?: number; tiled?: boolean }): { mat: string; size: [number, number]; at: [number, number, number, number][] };
interface BarkSpec { color?: Hex; dark?: Hex; ridge?: number; length?: number; depth?: number; gap?: number; flake?: number; grey?: number; green?: number; moss?: Hex; seed?: number }
function bark(o?: BarkSpec): Stock<BarkSpec>;
interface PlasterSpec { color?: Hex; blade?: number; arc?: number; depth?: number; wave?: number; drag?: number; cloud?: number; seed?: number }
function plaster(o?: PlasterSpec): Stock<PlasterSpec>;
interface CastSpec { color?: Hex; cloud?: number; pock?: number; pit?: number; pits?: number; leak?: number; grit?: number; cone?: number; seed?: number }
function cast(o?: CastSpec): Stock<CastSpec>;
function porous(o?: PoreSpec): Stock<PoreSpec, SlabCutSpec>;
interface MetalSpec { color?: Hex; patina?: Hex; feed?: number; line?: number; seed?: number }
function metal(o?: MetalSpec): Stock<MetalSpec>;
interface FabricSpec { name?: string; color?: Hex; thread?: number; weft?: Hex; twill?: number; gap?: number; slub?: number; bump?: number; metal?: number; game?: Record<string, number | number[]> }
function fabric(o?: FabricSpec): Stock<FabricSpec, LaySpec>;
interface HideSpec { name?: string; color?: Hex; grain?: number; bump?: number; vary?: number; game?: Record<string, number | number[]> }
function hide(o?: HideSpec): Stock<HideSpec, {}>;
interface RindSpec { color?: Hex; green?: Hex; flesh?: Hex; depth?: number; pore?: number; pores?: number; pit?: number; tone?: number; streak?: number; scar?: number }
function rind(o?: RindSpec): Stock<RindSpec>;
type Rise = number | ((x: number, z: number, rim: number) => number);
var press: Shape<{ outline: [number, number][]; thick?: Rise; lift?: Rise; rim?: number; cell?: number; step?: number; curve?: boolean } & Make>;
var fruit: Shape<{ outline: [number, number][]; lobes?: number; uneven?: number; segs?: number; seed?: number; sun?: number; crease?: number; many?: { at?: V3; up?: V3; size?: number; sun?: number }[] } & Make>;
interface CrumbSpec { color?: Hex; crust?: Hex; hole?: number; holes?: number; fine?: number; flour?: number; vein?: Hex; veins?: number; depth?: number; seed?: number }
function crumb(o?: CrumbSpec): Stock<CrumbSpec>;
var loaf: Shape<{ width?: number; height?: number; length?: number; from?: number; to?: number; slashes?: { path: [number, number][]; depth?: number; width?: number }[]; uneven?: number; seed?: number; full?: number; segs?: number; foot?: number } & Make>;
var book: Shape<{ width?: number; height?: number; sheets?: number; paper?: number; board?: number; round?: number; square?: number; bands?: number; lift?: number; ribbon?: Look; seed?: number; print?: (u: number, v: number, spine: [number, number]) => [number, number]; cover?: Look; pages?: Look; band?: Look } & Make>;
var ground: { toString(): string };
var f: Omit<typeof import("livwerk"), "f">;
interface View { look?: Many<Piece | string> | Spot | V3; from?: "front" | "left" | "right" | "back" | "top" | Words; eye?: V3; frame?: "wide" | "full" | "medium" | "close" | "detail" | number; lens?: number; side?: "left" | "right" | "up" | "down" | Words; roll?: number; focus?: Piece | Spot | V3; f?: number }
type Ease = "linear" | "in" | "out" | "inout" | "back" | "step";
function render(look: "studio" | "snownight" | "miniature" | "clay" | "isometric" | "cinematic" | "architecture" | "toon" | "blueprint" | StyleName | (string & {}), o?: View & { name?: string; size?: [number, number]; spp?: number; key?: Words; light?: number; glow?: number; fog?: number; snow?: number; back?: Hex; exposure?: number; sky?: () => void }): void;
function moss(on: Many<Piece | Crowd>, o?: { depth?: number; cover?: number; patch?: number; steep?: number; seed?: number; mat?: Look; name?: string }): Piece;
function snow(on: Many<Piece | Crowd>, o?: Snow): Piece;
type Snow = { depth?: number; cover?: number; patch?: number; melt?: number; press?: Many<Piece>; against?: Many<Piece>; bank?: number; lip?: number; lumps?: number; steep?: number; least?: number; cell?: number; seed?: number; mat?: Look; name?: string };
function film(o: { size?: [number, number]; fps?: number; spp?: number; shutter?: number; sound?: string | { path: string; from?: number; gain?: number }; hdr?: boolean }): void;
function shot(secs: number, o?: View & { to?: Many<View>; follow?: boolean; ease?: Ease; shake?: boolean | number; fade?: number; skip?: boolean; sky?: object | (() => void) }): { secs: number; start: number; end: number; at(k: number): number };
function settle(secs?: number): { calm: boolean };
function wind(o: Words, gust?: number): void;
function fire(where: Where, o?: { size?: number; at?: number; for?: number; smoke?: number; heat?: number; glow?: number; color?: string; seed?: number }): void;
function smoke(where: Where, o?: { size?: number; at?: number; for?: number; thick?: number; color?: string; seed?: number }): void;
type Loose = Many<Piece | string> | { of: Many<Piece | string>; at?: Where; name?: string };
function lowpoly(what: Many<Piece> | string, o?: { name?: string; tris?: number; size?: number; bake?: boolean; tol?: number; fill?: number; parts?: Record<string, number | { tris?: number; gain?: number; keep?: boolean }>; apart?: Loose | Loose[]; eye?: V3 | Where[]; mid?: number; far?: number; textures?: "bc7" | "ktx2" | "png"; format?: "fmesh" | "glb" }): void;
type PairSize = [number, number];
interface LengthConvert { (n: number): number; (v: PairSize): PairSize; (v: V3): V3; (v: number[]): number[] }
var mm: LengthConvert;
var cm: LengthConvert;
type Concept = "piece" | "region" | "face" | "anchor" | "path" | "pattern" | "port" | "recipe";
function kindOf(x: unknown): Concept | undefined;
interface DesignRule { kind: string; sources: string[]; [key: string]: unknown }
interface DesignPart { path: string; parent?: string; kind: string; size?: V3; key?: string; revision: number; editable: Record<string, Record<string, unknown>>; relations: DesignRule[] }
interface PieceDescription { relations?: DesignRule[] }
interface DesignEdit { path: string; relation?: string; change: Record<string, unknown>; revision?: number }
interface TargetEdit { target: Piece | Room | Path | Pattern<any> | Spot; relation?: string; change: Record<string, unknown>; revision?: number }
interface Revised { updated: string[]; revision: number }
interface DesignIssue { path: string; relation: string; kind: string; status: "violated" | "unresolved"; what?: string; expected?: number; actual?: number; error?: number; tolerance?: number; unit?: string; reason?: string; message?: string; sources: string[]; editable?: Record<string, Record<string, unknown>> }
interface DesignCheck { ok: boolean; checked: number; satisfied: number; violated: number; unchecked: number; unresolved: number; issues: DesignIssue[]; pending: { path: string; relation: string; reason: string; sources: string[] }[] }
interface DesignData { format: "livwerk.design"; version: number; roots: number[]; parts: object[]; cells: object[]; notes: { part: string; reason: string }[] }
interface DesignNode { id: string; kind: "piece" | "region" | "pattern" | "path" | "position" | "relation" | "joint" | "port"; type?: string; of?: string; data?: Record<string, unknown>; editable?: Record<string, unknown>; [key: string]: unknown }
interface DesignGraph { version: number; nodes: DesignNode[]; edges: { from: string; to: string; kind: string; [key: string]: unknown }[] }
type Within = number | [min: number | null, max: number | null];
interface Requirement { name?: string; tolerance?: number; clearance?: { to: Many<Piece>; min?: number; max?: number }; contact?: Many<Piece>; size?: { width?: Within; height?: Within; depth?: Within }; level?: true | number; flush?: [Spot, Spot]; inside?: Piece | Room; test?: (part: Piece) => boolean | { expected?: number; actual?: number; error?: number; what?: string } }
interface Pattern<T> extends Array<T> {
  readonly kind: string; readonly closed: boolean; readonly first: T; readonly last: T;
  map<R>(fn: (value: T, index: number, array: T[]) => R, self?: unknown): Pattern<R>;
  filter(fn: (value: T, index: number, array: T[]) => unknown, self?: unknown): Pattern<T>;
  slice(start?: number, end?: number): Pattern<T>;
  reverse(): Pattern<T>;
  rotate(steps?: number): Pattern<T>;
  alternate(every: number): Pattern<T>[];
  alternate<R>(...turns: ((value: T, index: number, array: T[]) => R)[]): Pattern<R>;
  edges<R>(fn: (a: T, b: T, i: number, side?: Flank) => R): Pattern<R>;
  edges<R>(options: { except: Many<Flank | number> }, fn: (a: T, b: T, i: number, side?: Flank) => R): Pattern<R>;
  pairs<R>(fn: (a: T, b: T, i: number) => R): Pattern<R>;
  loop<R>(fn: (a: T, b: T, i: number) => R): Pattern<R>;
  loop<R>(options: { along: number }, fn: (a: Spot, b: Spot, i: number) => R): Pattern<R>;
  neighbors(index: number): T[];
  opposite(index: number): T;
  cross<U>(other: U[]): Pattern<T>;
  cross<U, R>(other: U[], fn: (a: T, b: U, row: number, column: number) => R): Pattern<R>;
  mirror(across?: Flank): Pattern<T>;
  transform(options: { shift?: Words; spin?: number; scale?: number }): Pattern<T>;
  project(target: Piece | Spot, along?: Side | V3): Pattern<Spot>;
  set(change: Record<string, unknown>): this;
  readonly rows: Pattern<T>[]; readonly columns: Pattern<T>[]; readonly boundary: Pattern<T>; readonly twins: [T, T][];
}
interface Corners<T> extends Pattern<T> {
  map<R>(fn: (value: T, index: number, array: T[]) => R, self?: unknown): Corners<R>;
  readonly front: [T, T]; readonly back: [T, T]; readonly left: [T, T]; readonly right: [T, T];
}
interface Cells extends Pattern<Room> { readonly gaps: Room[]; readonly dividers: Pattern<Piece>; get(name: string): Room }
interface GridOptions { rows: number; columns: number; gap?: number }
interface RoomGrid { cells: Pattern<Room>; boundary: Pattern<Room>; horizontal: Pattern<Room>; vertical: Pattern<Room>; rows: Pattern<Room>[]; columns: Pattern<Room>[] }
interface Room {
  readonly border: Path; readonly mouth: Spot;
  readonly top: Spot; readonly bottom: Spot; readonly left: Spot; readonly right: Spot; readonly front: Spot; readonly back: Spot;
  readonly name?: string;
  named(name: string): Room;
  at(side: Flank | "center", offsets?: Offs): Spot;
  grid(options: GridOptions): RoomGrid;
  fit(target: BoardRecipe | BoardType | SpaceRecipe, options?: { gap?: RoomGap }): Piece;
  fill(target: Piece | BoardRecipe | BoardType | SpaceRecipe | ((size: RoomSize) => Piece), options?: { gap?: RoomGap }): Piece;
  slice(along: Side, at: number, thick: number): Room;
  rib(name: string, options: Make & { along?: Side; at?: number; thick: number }): Piece;
  rim(name: string, options: Make & ({ section: PairSize; radius?: never } | { radius: number; section?: never })): Piece;
  set(change: Record<string, unknown>): this;
}
interface RegionOptions { size: V3; center?: V3; up?: V3; front?: V3 }
function region(piece: Piece): Room;
function region(name: string, options: RegionOptions): Room;
function region(options: RegionOptions): Room;
interface Recipe<O, T> { (options?: Partial<O>): T; derive(options: Partial<O>): Recipe<O, T> }
type SpaceRecipe = Recipe<any, Piece> | Defined<any, Piece>;
function recipe<O, T>(make: (options: O) => T, defaults?: Partial<O>): Recipe<O, T>;
interface NamedFactory<O, T> { (name: string, options: O): T; (options: O): T }
interface Defined<O, T> extends NamedFactory<Partial<O>, T> { (name?: string): T; derive(options: Partial<O>): Defined<O, T> }
interface Definable<O, T> extends NamedFactory<O, T> { define(options: Partial<O>): Defined<O, T> }
type CornerBox = NamedFactory<Make & { from: V3; to: V3; size?: never }, Piece>;
interface SpanOptions { trim?: number | PairSize; front?: V3; spin?: number; below?: Piece; align?: Flank; offset?: Offs; gap?: number }
interface SupportOptions { to?: typeof ground | Spot | Piece | number; splay?: number; outward?: V3; sink?: number; along?: Side | "normal" | V3 }
interface SpanRecipe {
  between(a: Where, b: Where, options?: SpanOptions): Piece;
  support(anchor: Where, options?: SupportOptions): Piece;
  along(path: PathInput, options?: { loop?: boolean }): Piece;
  from(a: Where): { to(b: Where, options?: SpanOptions | SupportOptions): Piece };
  derive(options: Record<string, unknown>): SpanRecipe;
}
type RodSpan = Definable<Make & { radius: number; top?: number; height?: never }, SpanRecipe>;
var beam: Definable<Make & { section: PairSize }, SpanRecipe>;
var post: typeof beam;
interface BoardOptions extends Make { thick: number; up?: number; overhang?: number }
interface BoardRecipe {
  readonly thick: number;
  fit(room: Room, options?: { gap?: RoomGap }): Piece;
  cover(face: Spot, options?: { gap?: number; overhang?: number }): Piece;
  between(a: Spot, b: Spot, options?: { align?: Flank; gap?: RoomGap }): Piece;
  derive(options: Partial<BoardOptions>): BoardRecipe;
}
interface BoardType {
  (name: string, options: Partial<BoardOptions> & { size: PairSize }): Piece;
  (options: Partial<BoardOptions> & { size: PairSize }): Piece;
  (name?: string, options?: Partial<BoardOptions>): BoardRecipe;
  (options: Partial<BoardOptions>): BoardRecipe;
  derive(options: Partial<BoardOptions>): BoardType;
}
interface BoardFactory {
  (name: string, options: BoardOptions & { size: PairSize }): Piece;
  (options: BoardOptions & { size: PairSize }): Piece;
  (name: string, thick: number | BoardOptions, options?: Partial<BoardOptions>): BoardRecipe;
  (thick: number | BoardOptions, options?: Partial<BoardOptions>): BoardRecipe;
  define(options: BoardOptions): BoardType;
}
var board: BoardFactory;
type PanelInput = BoardType | BoardRecipe | BoardOptions | number | (() => BoardRecipe);
interface Spaced { readonly inside: Room; region(name: string): Room }
interface Hosted extends Piece { readonly inside: Room & ((x: never) => never); region(name: string): Room }
interface Framed extends Hosted { wall(side: Flank): Piece; readonly walls: Readonly<Partial<Record<Flank, Piece>>> }
type CaseOptions = Pick<Make, "mat" | "key" | "tags" | "float" | "through">;
type FrameOptions = CaseOptions & Partial<Record<Flank, PanelInput | false>> & ({ size: V3 } | { between: Piece[]; below: Piece; height: number; depth: number; gap?: number });
var frame: Definable<FrameOptions, Framed>;
var shell: Definable<CaseOptions & { size: V3; wall: PanelInput; open?: Many<Flank> }, Framed>;
interface TrayOptions extends CaseOptions { wall: PanelInput; bottom?: PanelInput; front?: PanelInput }
interface TrayFactory extends Definable<TrayOptions, (size: RoomSize) => Framed> {
  (name: string, options: TrayOptions & { size: V3 }): Framed;
  (options: TrayOptions & { size: V3 }): Framed;
}
var tray: TrayFactory;
interface RingOptions { count: number; radius?: number | string; span?: number; from?: number }
function ring(face: Spot, options: RingOptions): Pattern<Spot>;
function around<T>(face: Spot, options: RingOptions, fn: (at: Spot, index: number) => T): Pattern<T>;
function corners(face: Spot, options?: { inset?: number | PairSize }): Corners<Spot>;
function gridOn(face: Spot, options: GridOptions & { depth?: number }): RoomGrid & { anchors: Pattern<Spot> };
type LineOptions = { ends?: boolean } & ({ count: number; spacing?: never } | { spacing: number; count?: never });
function line(face: Spot, options: LineOptions & { along?: Side; inset?: number }): Pattern<Spot>;
function line(a: Where, b: Where, options: LineOptions): Pattern<Spot>;
function pairs<T, R>(list: T[], fn: (a: T, b: T, index: number) => R): Pattern<R>;
function cycle<T, R>(list: T[], fn: (a: T, b: T, index: number) => R): Pattern<R>;
function loop<R>(list: Piece[], options: { along: number }, fn: (a: Spot, b: Spot, index: number) => R): Pattern<R>;
function loop<T, R>(list: T[], fn: (a: T, b: T, index: number) => R): Pattern<R>;
interface PivotPort { readonly name?: string; readonly axis: Line; readonly seat: Spot }
interface Piece { port(name: string, port: PivotPort): this; port(name: string): PivotPort; within(x: Piece, o?: At): this }
type Pivot = Piece | Line | PivotPort;
function hinge(name: string, still: Pivot, moving: Pivot, options?: { range?: PairSize; value?: number; gap?: number; seat?: [End, End] }): Bond;
function slide(name: string, still: Pivot, moving: Pivot, options?: { range?: PairSize; value?: number }): Bond;
interface SectionSpec { readonly sectionPlan: unique symbol }
type SectionItem = PanelInput | SectionSpec | SpaceRecipe | ((size: RoomSize) => Piece);
function across(...sections: SectionItem[]): SectionSpec;
function down(...sections: SectionItem[]): SectionSpec;
function stack(...sections: SectionItem[]): SectionSpec;
function layers(...sections: SectionItem[]): SectionSpec;
function space(name: string, track?: RoomTrack, content?: SectionItem): SectionSpec;
function repeat(name: string, options: { along: Side; count: number; between?: PanelInput; content?: SectionItem }): SectionSpec;
function layout(name: string, options: CaseOptions & { size: V3 }, tree: SectionSpec): Hosted;
type FeatureShape = { at?: PairSize | Spot; free?: boolean } & ({ size: PairSize; round?: number } | { radius: number } | { slot: PairSize } | { outline: Dot[] });
type CutoutOptions = FeatureShape & CaseOptions & { depth?: number };
type BossOptions = FeatureShape & CaseOptions & { height: number; sink?: number };
interface BarOptions extends CaseOptions { along?: Side; width: number; length?: number; inset?: number; at?: number }
var strip: Definable<Make & { section: PairSize }, { along(path: PathInput | V3[], options?: { loop?: boolean }): Piece }>;
interface Spot {
  readonly border: Path; readonly normal: V3; readonly position: V3; readonly size: [number, number];
  region(depth: number, options?: { inset?: number }): Room;
  cutout(name: string, options: CutoutOptions): Room;
  recess(name: string, options: CutoutOptions & { depth: number }): Room;
  boss(name: string, options: BossOptions): Room;
  rib(name: string, options: BarOptions & { height: number }): Room;
  groove(name: string, options: BarOptions & { depth: number }): Room;
  groove(name: string, options: { along: Path | Contour3; width: number; depth: number }): Piece;
  drill(at: Many<Spot> | PairSize | PairSize[], options: { name?: string; radius: number; depth?: number; counterbore?: { radius: number; depth: number }; countersink?: number }): Pattern<Room>;
  vents(options: { name?: string; count: number; size: PairSize; gap: number; round?: number; depth?: number }): Pattern<Room>;
  feet(options: Make & { name?: string; inset: number | PairSize; radius: number; height: number }): Pattern<Piece>;
  lip(options: CaseOptions & { name?: string; thick: number; height: number; inset?: number }): Piece;
}
interface Line { chamfer(width: number): Piece; round(radius: number): Piece }
interface Rim3 { chamfer(width: number): Piece; round(radius: number): Piece }
interface Piece { opening(name: string): Room; shell(options: { wall: number; open?: Many<Flank> | false }): this & Spaced }
function gusset(name: string, a: Spot, b: Spot, options: Make & { size: number | PairSize; thick: number; at?: number; hollow?: number }): Piece;
function gusset(a: Spot, b: Spot, options: Make & { size: number | PairSize; thick: number; at?: number; hollow?: number }): Piece;
type Play = number | "press" | "snug" | "sliding" | "loose";
function mortise(end: Spot, into: Spot, options: { name?: string; depth: number; size?: PairSize; radius?: number; round?: number; at?: PairSize; play?: Play; room?: number }): { tenon: Room; mortise: Room };
interface Path {
  readonly closed: boolean; readonly length: number; readonly span: number; readonly points: V3[]; readonly normal: V3; readonly rim: V3[];
  at(t: number): V3;
  tangent(t: number): V3;
  sample(options?: { count?: number; spacing?: number; start?: number }): V3[];
  anchors(options: { start?: number; ends?: boolean; normal?: "up" | "out" | "in" } & ({ count: number; spacing?: never } | { spacing: number; count?: never })): Pattern<Spot>;
  offset(distance: number, lift?: number): Path;
  round(radius: number, options?: { segs?: number }): Path;
  segment(from: number, to: number): Path;
  reverse(): Path;
  set(change: Record<string, unknown>): this;
}
type PathInput = Path | Contour3 | Rim3;
function path(from: Piece | Spot | Room | Path | Contour3 | Rim3 | Line | Where[], options?: { closed?: boolean; smooth?: boolean }): Path;
function parabola(a: Where, b: Where, options?: { sag?: number; rise?: number }): Path;
function arc(a: Where, b: Where, options: { rise: number }): Path;
function planks(path: Path, options: Make & { name?: string; count: number; width: number; thick?: number; gap?: string | number; follow?: "tangent" | "level" }): Pattern<Piece>;
function row<T>(options: { between: [Path | Piece | [Where, Where], Path | Piece | [Where, Where]]; ends?: boolean; match: "vertical" | "across" | "fraction" | "nearest" } & ({ count: number; spacing?: never } | { count?: never; spacing: number }), fn: (a: Spot, i: number, b: Spot) => T): Pattern<T>;
type Handle = "knob" | "pull" | false | (() => Piece);
interface PullOptions { length?: number; section?: PairSize; reach?: number; mat?: Look }
interface CabinetOptions { size: V3; panel?: number | BoardOptions; back?: number; plinth?: number; overhang?: number; columns?: number | RoomTrack[]; rows?: number | RoomTrack[] | ((column: number) => number | RoomTrack[] | undefined); mat?: Look; fill?: (cell: Room, column: number, row: number) => SpaceRecipe | Piece | null | undefined | void }
interface TableOptions { size: V3; thick?: number; leg?: number | PairSize; inset?: number; splay?: number; apron?: PairSize | false; round?: number; mat?: Look }
var furniture: {
  cabinet(name: string, options: CabinetOptions): Piece; cabinet(options: CabinetOptions): Piece;
  table(name: string, options: TableOptions): Piece; table(options: TableOptions): Piece;
  stool(name: string, options?: { height?: number; radius?: number; thick?: number; legs?: number; splay?: number; rung?: number | false; mat?: Look }): Piece; stool(options?: { height?: number; radius?: number; thick?: number; legs?: number; splay?: number; rung?: number | false; mat?: Look }): Piece;
  drawer(options?: { wall?: number; bottom?: number; front?: number; mat?: Look; metal?: Look; handle?: Handle; travel?: number; open?: number; play?: number }): SpaceRecipe;
  door(options?: { thick?: number; side?: "left" | "right"; mat?: Look; metal?: Look; panel?: boolean | { rail?: number; inset?: number; glass?: Look }; handle?: Handle; open?: number; limit?: number; play?: number }): SpaceRecipe;
  panelled(name: string, options: { size: V3; rail?: number; inset?: number; mat?: Look; glass?: Look }): Piece;
  shelves(room: Room, options?: { count?: number; thick?: number; mat?: Look }): Cells;
  pull(options?: PullOptions): Piece; pull(name: string, options?: PullOptions): Piece;
  knob(options?: { radius?: number; height?: number; mat?: Look }): Piece; knob(name: string, options?: { radius?: number; height?: number; mat?: Look }): Piece;
};
interface WallOpening { size: PairSize; sill?: number; at?: number }
interface RailingOptions { height?: number; spacing?: number; post?: number; rail?: number; lines?: number; mat?: Look }
interface TrussOptions { bays?: number; chord?: number; web?: number; mat?: Look }
var building: {
  wall(name: string, options: { length: number; height?: number; thick?: number; mat?: Look; openings?: Record<string, WallOpening> }): Piece;
  window(options?: { frame?: number; depth?: number; rows?: number; columns?: number; bar?: number; glass?: number; sill?: number; mat?: Look; pane?: Look }): SpaceRecipe;
  door(options?: { frame?: number; depth?: number; thick?: number; side?: "left" | "right"; open?: number; limit?: number; play?: number; mat?: Look; leaf?: Look; metal?: Look; handle?: false | (() => Piece) }): SpaceRecipe;
  fill(wall: Piece, recipes: Record<string, SpaceRecipe>): Piece[];
  railing(name: string, along: PathInput | Where[], options?: RailingOptions): Piece; railing(along: PathInput | Where[], options?: RailingOptions): Piece;
  truss(name: string, lower: PathInput | Where[], upper: PathInput | Where[], options?: TrussOptions): Piece; truss(lower: PathInput | Where[], upper: PathInput | Where[], options?: TrussOptions): Piece;
};
type Thread = "M2" | "M2.5" | "M3" | "M4" | "M5" | "M6" | "M8" | "M10" | "M12" | "M16" | "M20";
var machine: {
  metric(size: Thread): { radius: number; clearance: number; tapped: number; flats: number; head: number; nut: number; cap: number; capHeight: number };
  bolt(size: Thread, options?: { length?: number; head?: "hex" | "socket"; mat?: Look }): Piece;
  nut(size: Thread, options?: { mat?: Look }): Piece;
  washer(size: Thread, options?: { mat?: Look }): Piece;
  fasten(face: Spot, at: Many<Spot> | PairSize | PairSize[], size: Thread, options?: { length?: number; head?: "hex" | "socket"; washer?: boolean; depth?: number; hole?: string; mat?: Look }): Pattern<Piece>;
  standoff(size: Thread, options?: { height?: number; radius?: number; mat?: Look }): Piece;
  bearing(options?: { bore?: number; outer?: number; width?: number; balls?: number; mat?: Look }): Piece;
  shaft(options: { radius: number; length: number; chamfer?: number; mat?: Look }): Piece;
  flange(options: { radius: number; thick?: number; bore?: number; bolts?: number; size?: Thread; hub?: { radius: number; height: number }; mat?: Look }): Piece;
  bracket(options: { size: V3; thick?: number; holes?: number; thread?: Thread; gusset?: boolean; mat?: Look }): Piece;
};
interface EnclosureOptions { size: V3; wall?: number; lid?: number; lip?: number; round?: number; play?: number; mat?: Look; lidMat?: Look; screws?: { thread?: Thread; inset?: number }; vents?: { side?: Flank; count?: number; size?: PairSize; gap?: number }; feet?: true | { inset?: number; radius?: number; height?: number; mat?: Look }; board?: { size: PairSize; rise?: number; thick?: number; mat?: Look } }
var casing: {
  enclosure(name: string, options: EnclosureOptions): Piece & { readonly space: Room }; enclosure(options: EnclosureOptions): Piece & { readonly space: Room };
  standoffs(floor: Spot, at: (Spot | PairSize)[], options?: { name?: string; height?: number; radius?: number; thread?: Thread }): Room[];
};
interface WorldPoint { x: number; z: number; y: number; slope: number; near(way?: string): number }
interface WorldNoise { size?: number; seed?: number; octaves?: number; gain?: number }
interface WorldGround { height?: (x: number, z: number) => number; color?: (p: WorldPoint) => Hex | [number, number, number]; look?: Look }
interface WorldWay { path: ([x: number, z: number] | V3)[]; type?: "road" | "river" | "line"; width?: number; shoulder?: number; depth?: number; level?: boolean; look?: Look; kind?: string; every?: number; side?: number | number[]; turn?: number; rough?: number }
interface WorldCover { kinds: string | (string | [name: string, share: number])[]; gap?: number | [number, number]; where?: (p: WorldPoint) => number; slope?: [number, number]; height?: [number, number]; clear?: number; avoid?: string | string[]; scale?: number | [number, number]; spin?: number; lean?: number; sink?: number; follow?: number; seed?: number }
type WorldSite = { at: [x: number, z: number]; spin?: number; scale?: number; pad?: number; rim?: number; y?: number; name?: string } & ({ kind: string; make?: never } | { make: () => Many<Piece> | void; kind?: never });
interface WorldCell { i: number; j: number; x: number; z: number; size: number; seed: number; rand(n: number): number; height(x: number, z: number): number; near(x: number, z: number, way?: string): number }
interface WorldRecipe { size?: number; cell?: number; step?: number; seed?: number; sea?: number; deep?: number; ground?: WorldGround; ways?: Record<string, WorldWay | WorldWay[]>; kinds?: Record<string, Piece | PartFactory | (() => Many<Piece> | void) | { make: () => Many<Piece> | void; inside?: () => Many<Piece> | void }>; cover?: Record<string, WorldCover>; sites?: WorldSite[]; fill?: (cell: WorldCell) => Many<Piece> | void; start?: { eye?: V3; look?: V3 }; texture?: number }
interface World { readonly name: string; readonly size: number; height(x: number, z: number): number; spot(x: number, z: number): WorldPoint; tour(path: [x: number, z: number][], options?: { above?: number; ahead?: number; tilt?: number; keys?: number; lens?: number }): object }
var world: { (name: string, recipe: WorldRecipe): World; noise(x: number, z: number, seed?: number): number; fbm(x: number, z: number, options?: WorldNoise): number; ridge(x: number, z: number, options?: WorldNoise): number };
type Time = number;
interface Impact { time: Time; a: string; b: string; at: V3; normal: V3; velocity: V3; speed: number; impulse: number }
interface Moment { center: V3; low: V3; high: V3; velocity: V3 }
interface Simulated {
  calm: boolean; cached: boolean; ms: number; fault: string | null; breaks: [string, Time][];
  hits(a?: Many<Piece> | string, b?: Many<Piece> | string): Impact[];
  landed(who: Many<Piece> | string): Time | null;
  at(who: Many<Piece> | string, time: Time): Moment; at(who: Many<Piece> | string, times: Time[]): Moment[];
  inside(liquid: Liquid, who: Many<Piece>, time?: Time): number;
  of(who: Piece | Liquid | string): { kind: "cloth" | "jelly" | "rope" | "liquid"; liters?: number; landed?: Time | null; still?: Time | null; stretch?: number; deep?: number; crossings?: number; volume?: [low: number, high: number]; pull?: number; pieces?: number } | null;
}
function simulate(secs?: number): Simulated;
type Cut = { at: Time; where?: number };
interface Cord { from: Where; to?: Where; length?: number; slack?: number; stiff?: number; damp?: number; grip?: number; mat?: Look; cut?: Cut | Cut[]; tags?: string | string[]; key?: string | number }
function rope(name: string, o: Cord & { radius?: number; twist?: boolean | number }): Piece;
function chain(name: string, o: Cord & { link?: number; wire?: number }): Piece;
interface Liquid { readonly name: string; toString(): string }
type Brew = "water" | "tea" | "wine" | "juice" | "milk" | "oil" | "honey" | "chocolate" | "paint";
type LiquidSpec = Brew | { kind?: Brew; color?: Hex; clarity?: number; viscosity?: number; tension?: number; density?: number; cling?: number; mat?: Look };
function pour(from: Where, o?: { of?: Of; liters?: number; at?: Begin; for?: Time; rate?: number; radius?: number; speed?: number; dir?: Words; rough?: number; liquid?: LiquidSpec; into?: Liquid; fine?: number; name?: string; seed?: number }): Liquid;
function fluid(container: Many<Piece> | string, o?: { of?: Of; fill?: number; liquid?: LiquidSpec; into?: Liquid; fine?: number; name?: string; seed?: number }): Liquid;
function splash(at: Where, o?: { of?: Of; liters?: number; at?: Begin; volume?: number; speed?: number; spread?: number; dir?: Words; liquid?: LiquidSpec; into?: Liquid; fine?: number; name?: string; seed?: number }): Liquid;
function wet<T extends Many<Piece> | string>(who: T, o?: { at?: Time; until?: Time; amount?: number; dry?: Time; soak?: Time }): T;
function water(name: string, size: number | [number, number], o?: { depth?: number; flow?: Words; rough?: number; foam?: number; spray?: number; color?: Hex; clear?: number; seed?: number; [more: string]: unknown }): Piece;
interface SocketHow { holes?: Where[]; pitch?: number; along?: "left" | "up"; bore?: number; play?: number }
interface SwapOptions { map?: Record<string, string | null> }
interface PartChanges { part: string; params: Record<string, unknown>; changes: ({ path: string } & Record<string, unknown>)[]; opened: Record<string, number> }
interface Piece {
  opened(): Record<string, number>;
  opened(share: number): this;
  opened(joint: string, share: number): this;
  opened(shares: Record<string, number>): this;
  replace(part: PartFactory, options?: SwapOptions & { with?: PartOptions }): this;
  update(params: PartOptions, options?: SwapOptions): this;
  changes(): PartChanges;
}
interface Selection {
  replace(part: PartFactory, options?: SwapOptions & { with?: PartOptions }): this;
  update(params: PartOptions, options?: SwapOptions): this;
}
interface PhysicsSpec { mass?: number; density?: number; friction?: number; bounce?: number }
interface PhysicsNow { mass: number; density: number | null; friction: number; bounce: number; from: "mass" | "density" | "material" | "mixed" }
type GoalWish = number | { min?: number; max?: number };
interface PartDef { physics?: PhysicsSpec; goals?: Record<string, string | string[] | { by: string | string[]; note?: string; unit?: string }> }
interface PartFactory { solve(goals: Record<string, GoalWish>, given?: PartOptions): { params: Record<string, number>; reached: Record<string, { was: number; now: number; by: string[] }> } }
interface PartContract { version: 1; sockets: Record<string, Record<string, unknown>>; joints: Record<string, { kind: "hinge" | "rail"; range: [number, number]; unit: string }>; parts: string[]; partCount?: number; anchors?: string[]; goals?: Record<string, { by: string[]; unit: string; note?: string; value: number }>; physics?: PhysicsSpec }
interface PieceDescription { goals?: Record<string, { by: string[]; unit: string; note?: string }>; contract?: PartContract }
interface Piece { measure(name: string): number; measure(name: string, from: Spot, to: Spot): this; measure(name: string, value: number): this; hinge(side: "axis", degrees?: [number, number], opts?: { value: number }): this; drives(other: Piece, ratio: number): this; button(travel?: number, direction?: "left" | "right" | "up" | "down" | "front" | "back"): this }
interface Piece { physics(spec: PhysicsSpec): this; physics(): PhysicsNow }
interface Selection { physics(spec: PhysicsSpec): this }
function upgrade(parts: Many<Piece>, next: PartFactory, options?: SwapOptions & { with?: PartOptions }): { part: string; upgraded: number; changes: number; opened: number };
interface Bone extends Spot { readonly bone: string }
interface Piece {
  bone(name: string, along?: number): Bone;
  lookAt(to: Where | string, how?: When & Kept & { most?: number }): this;
  reach(to: Where | "here", how?: When & Kept & { hand?: Many<string>; pull?: number; pole?: Words }): this;
  grab(what: Piece | Spot, how?: { at?: number; for?: number; hand?: string; back?: number; pull?: number; carry?: boolean }): this;
  release(what: Piece, how?: { at?: number; fall?: boolean; coast?: number; bounce?: number; grip?: number; heavy?: number }): this;
  wave(how?: { at?: number; for?: number; hand?: string; times?: number; wide?: number }): this;
  blink(how?: { at?: number; times?: number; every?: number; until?: number }): this;
  smile(how?: When & { hold?: boolean | number; amount?: number; fade?: number }): this;
  jump(how?: { at?: number; height?: number; to?: Words | Where; spin?: number; squash?: number }): this;
  tilt(how?: { at?: number; for?: number; to?: "left" | "right"; deg?: number; hold?: boolean | number; back?: number }): this;
  shake(how?: { at?: number; for?: number; deg?: number; beat?: number }): this;
  peck(what: Where, how?: { at?: number; times?: number; beat?: number; hand?: string }): this;
  sway(bones: Many<string>, how?: { beat?: number; damp?: number; most?: number; amount?: number }): this;
}
interface Kept { hold?: boolean | number; back?: number }
type Moments<T> = [seconds: number, value: T][];
type Grow = number | V3;
interface When { at?: Begin; for?: number; ease?: Ease }
interface GoHow extends When { to?: Words | Where; hop?: number; hops?: number; spin?: number; lean?: Words; grow?: Grow; roll?: boolean; pop?: boolean; hide?: boolean; path?: Piece | Where[]; face?: boolean; orbit?: number; joint?: number | Record<string, number>; open?: number | Record<string, number>; every?: number; stagger?: number; about?: Where | "center" | "foot" | "top" }
interface GoPhysics { at?: number; fall?: boolean; break?: boolean | number; cloth?: boolean; jelly?: boolean; push?: Words; turn?: Words; spin?: number; bounce?: number; heavy?: number; grip?: number; tough?: number; pin?: unknown; stiff?: number; inner?: Look; seed?: number }
function go<T extends Many<Piece> | string>(who: T, how: GoHow | GoPhysics | { swim: Words | Where[]; [what: string]: unknown }): T;
interface Keyed { to?: Moments<Words | Where>; spin?: Moments<number>; lean?: Moments<Words>; grow?: Moments<Grow>; stretch?: Moments<number>; hide?: Moments<boolean | number>; color?: Moments<Hex>; rough?: Moments<number>; metal?: Moments<number>; glow?: Moments<Hex | 0 | { color?: Hex; temperature?: number; power?: number }>; joint?: Moments<number> | Record<string, Moments<number>>; face?: Record<string, Moments<number>> }
interface KeyedLight { power?: Moments<number>; color?: Moments<Hex>; yaw?: Moments<number>; pitch?: Moments<number>; at?: Moments<V3> }
function keys<T extends Many<Piece> | string>(who: T, values: Keyed | KeyedLight, how?: { ease?: Ease | "spline"; about?: Where | "center" | "foot" | "top" }): T;
type Moved = { [k in keyof Keyed]?: Keyed[k] extends Moments<infer V> | undefined ? V : never };
function animate<T extends Many<Piece>>(who: T, at: (seconds: number, index: number) => Moved & { about?: Where | "center" | "foot" | "top" }): T;
function attach<T extends Many<Piece> | Spot>(who: T, to: Piece | Spot | Bone, how?: { at?: number; since?: Begin; until?: Begin; snap?: boolean | number; ease?: Ease }): T;
function become<T extends Piece>(from: Piece, into: T, how?: When & { fine?: number }): T;
function release<T extends Many<Piece>>(who: T, how?: { at?: Begin; push?: Words; turn?: Words; fall?: boolean; coast?: number; bounce?: number; grip?: number; heavy?: number }): T;
function follow<T extends Many<Piece>>(who: T, to: Piece | Spot | Bone | Where[], how?: { at?: number; lag?: number; face?: boolean } | GoHow): T;
type BoneHow = Where | { at: Where; on?: string; to?: Where; hold?: Many<Piece> };
function rig<T extends Piece>(who: T, bones: Record<string, BoneHow>, how?: { soft?: number; wear?: Many<Piece> }): T;
interface PlayHow { at?: number; for?: number; hold?: boolean | number; fade?: number; layer?: string; ease?: Ease; weight?: number | Moments<number> }
function play<T extends Many<Piece>>(who: T, clip: string | Record<number, string>, how?: PlayHow & { loop?: boolean | number; speed?: number; from?: number; bones?: Many<string>; add?: boolean; by?: number | Moments<number> }): T;
interface BonePose extends Words { spin?: number; shift?: Words; grow?: Grow }
function pose<T extends Many<Piece>>(who: T, bones: Record<string, BonePose>, how?: PlayHow): T;
function face<T extends Many<Piece>>(who: T, shapes: Record<string, number>, how?: PlayHow): T;
type Instrument = "bell" | "pluck" | "mallet" | "pad" | "bass" | "pipe";
type Effect = "tick" | "clunk" | "clink" | "splash" | "drip" | "whoosh" | "rustle" | "flap" | "boing" | "thud" | "chirp" | "ring" | "lamp" | "hum";
function sound(kind: Effect, how?: { at?: number; for?: number; gain?: number; pan?: number; pitch?: number; times?: number; every?: number }): void;
function melody(instrument: Instrument, notes: string, how?: { at?: number; beat?: number; gain?: number; pan?: number; hold?: number; shift?: number }): number;
interface Title { at?: number; for?: number; size?: number; place?: "center" | "left" | "right" | "top" | "bottom" | [across: number, down: number]; align?: "left" | "center" | "right"; color?: string; fade?: number; bold?: number; spacing?: number; leading?: number; shadow?: number; font?: string }
function title(text: string, how?: Title): void;
function caption(text: string, how?: Title): void;
type Tone = number | [red: number, green: number, blue: number];
function grade(look: { exposure?: number; contrast?: number; saturation?: number; warmth?: number; tint?: number; shadows?: Tone; highlights?: Tone; lift?: Tone; gamma?: Tone; gain?: Tone; vignette?: number; grain?: number }): void;
function clip(path: string, how?: { from?: number; to?: number; for?: number; fade?: number }): { secs: number; start: number; end: number; at(k: number): number };
interface WoodLook { color?: Hex; ring?: number; contrast?: number; finish?: "raw" | "satin" | "oiled" | "lacquered"; seed?: number; grain?: "w" | "h" | "d" }
type MatOf<O> = (o?: O) => Look;
interface MatSet extends Record<"gold" | "silver" | "brass" | "copper" | "steel" | "chrome" | "satin" | "silk" | "velvet" | "glass" | "frostedGlass" | "ceramic" | "pearl" | "gem" | "emissive" | "plastic" | "rubber", MatOf<MatHow>>, Record<"oak" | "walnut" | "maple" | "pine" | "cherry" | "mahogany" | "teak" | "ash" | "birch" | "ebony", MatOf<WoodLook>> {
  leather: MatOf<{ color?: Hex; grain?: number; polish?: number; age?: number }>;
  suede: MatOf<{ color?: Hex }>;
  concrete: MatOf<{ color?: Hex; finish?: "smooth" | "polished" | "formed"; pores?: number; seed?: number }>;
  terrazzo: MatOf<{ color?: Hex; chips?: Hex[]; size?: number; seed?: number }>;
  marble: MatOf<{ color?: Hex; vein?: Hex; contrast?: number; polish?: number; seed?: number }>;
  granite: MatOf<{ color?: Hex; grain?: number; polish?: number; seed?: number }>;
  stone: MatOf<{ color?: Hex; seed?: number }>;
  terracotta: MatOf<{ color?: Hex; seed?: number }>;
  linen: MatOf<{ color?: Hex; thread?: number }>;
  denim: MatOf<{ color?: Hex; thread?: number }>;
  wool: MatOf<{ color?: Hex; thread?: number }>;
  paper: MatOf<{ color?: Hex }>;
  carPaint: MatOf<{ color?: Hex; flake?: number }>;
  water: MatOf<{ tint?: Hex; clarity?: number; ripple?: number; size?: number; seed?: number }>;
  jelly: MatOf<{ color?: Hex; clarity?: number; rough?: number }>;
  ice: MatOf<{ tint?: Hex; frost?: number; cracks?: number; seed?: number }>;
}
var mat: Readonly<MatSet>;
type Tint = Hex | [number, number, number];
type StyleName = "realistic" | "anime" | "illustration";
interface StyleKnob { value?: number | Tint; min?: number; max?: number; note?: string; to: Many<string> }
interface StyleLight {
  lamps?: { from: Words; color?: Tint; power?: number; size?: number; focus?: number; aspect?: number }[];
  sky?: { top?: Tint; horizon?: Tint; ground?: Tint; strength?: number }; floor?: { color?: Tint; rough?: number; shine?: number }; back?: { top?: Tint; horizon?: Tint };
  lens?: number; blur?: number; glow?: number; fog?: number;
  display?: { exposure?: number; contrast?: number; white?: number; saturation?: number; bloom?: number; vignette?: number; grain?: number; temp?: number; lift?: number };
}
interface StyleShade { model?: "trace" | "cel" | "paint"; tones?: number; simplify?: number; chroma?: number; light?: number; gloss?: number; metal?: number; rim?: number; rim_width?: number; rim_color?: Tint; edge_warmth?: number; aa?: number; warm?: Tint; steps?: number; unify?: number; brush?: number; detail?: number; glass?: number; jitter?: number; hold?: number }
interface StyleShadow { color?: Tint; tint?: number; dark?: number; deep?: number; edge?: number; soft?: number; contact?: number; reach?: number; rays?: number; spread?: number; strength?: number }
interface StyleLine { width?: number; color?: Tint; inner?: number; crease?: number; wobble?: number; light?: number; trace?: number; strength?: number; loose?: number }
interface StyleBack { top?: Tint; horizon?: Tint; floor?: Tint; clouds?: number; cloud?: Tint; cloud_shade?: Tint; pool?: number; pool_shade?: number; pool_turn?: number; paper?: Tint; wash?: Tint; wash2?: Tint; room?: number; strength?: number; grain?: number; tooth?: number }
type StylePass = { id?: string } & ({ pass: "grade"; contrast?: number; saturation?: number; lift?: number; temp?: number; gamma?: number; shadows?: Tint; highlights?: Tint; split?: number } | { pass: "bloom"; amount?: number; at?: number; radius?: number } | { pass: "vignette"; amount?: number; color?: Tint } | { pass: "grain"; amount?: number } | { pass: "paper"; amount?: number; size?: number } | { pass: "halftone"; size?: number; amount?: number; turn?: number; color?: Tint });
interface StyleShader { stage: "surface" | "post" | "compute"; code: string; fallback: "skip" | StylePass; inputs?: string[]; params?: Record<string, { value: number | Tint; min?: number; max?: number; note?: string }>; size?: [number, number]; steps?: number; note?: string }
interface StyleSpec {
  api: 1; title?: string; note?: string; base?: StyleName | string;
  light?: StyleLight; shade?: StyleShade; shadow?: StyleShadow; line?: StyleLine; back?: StyleBack;
  post?: (StylePass | ({ shader: string; id?: string } & Record<string, unknown>))[]; shaders?: Record<string, StyleShader>;
  params?: Record<string, StyleKnob>; presets?: Record<string, Record<string, unknown>>;
}
interface StylePack { readonly kind: "livwerk.style"; readonly name: string; readonly pack: Readonly<StyleSpec> }
function style(name: string, pack: StyleSpec): StylePack;
type Fate = "full" | "baked" | "still" | "close" | "none";
interface MaterialSupport { material: string; pieces: number; on: string[]; cpu: Fate; gpu: Fate; web: Fate; glb: Fate; changes: { what: string; why: string; cpu?: Fate; gpu?: Fate; web?: Fate; glb?: Fate }[] }
interface StyleScene {
  style(which?: StyleName | StylePack | null, options?: { preset?: string; [param: string]: unknown }): object | null;
  styles(): { name: string; title?: string; note?: string; model: string; params: Record<string, StyleKnob>; presets: string[]; shaders: { name: string; stage: string; fallback: unknown }[] }[];
  materials(who?: Many<Piece | string>): MaterialSupport[];
}
interface FurPoint { at: V3; to: V3 }
interface FurOptions {
  length?: number; width?: number; thick?: number; density?: number; vary?: number;
  fluff?: number; frizz?: number; curl?: number; clump?: number; wisps?: number; ruffle?: number; lean?: number; comb?: string | V3 | Offs; droop?: number; taper?: number;
  color?: string; tip?: string; shade?: number; rough?: number; soft?: number; gloss?: number;
  clear?: Many<Piece>; gap?: number; mask?: (p: FurPoint) => number; long?: (p: FurPoint) => number; paint?: (p: FurPoint) => string | [string, string] | undefined;
  wet?: number | [number, number][]; sway?: boolean; stiff?: number; drag?: number;
  seed?: number; name?: string; key?: string | number; tags?: string[];
}
function fur(on: Many<Piece>, options?: FurOptions): Piece;
type AirSun = Words & { power?: number; tint?: Hex };
interface AirClouds { cover?: number; base?: number; height?: number; size?: number; density?: number; fray?: number; veil?: number; seed?: number }
interface AirFog { density?: number; base?: number; height?: number; patch?: number }
interface AirSea { level?: number; height?: number; length?: number; chop?: number; foam?: number; tint?: Hex; clarity?: number; seed?: number; fish?: number; mantas?: number }
interface AirOptions { sun?: AirSun; haze?: number; ozone?: number; ground?: number; stars?: number; night?: boolean; hour?: number; day?: number; rain?: number; thunder?: boolean; clouds?: number | AirClouds; fog?: number | AirFog; wind?: Words; sea?: boolean | number | AirSea; inside?: { at: V3; size: V3 } }
interface AirSky { (show?: boolean): void; readonly settings: object }
function air(options?: AirOptions): AirSky;
interface LandHold { at: [x: number, z: number]; radius: number; y?: number; blend?: number }
interface LandOptions { size?: number; cells?: number; seed?: number; height?: number; shape?: "hills" | "island" | "valley" | "cliffs"; rough?: number; erode?: number; sea?: number; snow?: number; hold?: LandHold[]; grass?: Hex; rock?: Hex; sand?: Hex; key?: string | number; tags?: string[] }
interface Land extends Piece { level(x: number, z: number): number; slope(x: number, z: number): number }
function land(name: string, options?: LandOptions): Land;
function waterfall(name: string, options: { from: V3; to: V3; width?: number; spread?: number; seed?: number }): Piece;
function sprout<T extends Piece | Piece[] | string>(tree: T, options?: { at?: number; for?: number }): T;
interface Stuff { like: string; density?: number; soft?: number; grip?: number; bounce?: number; breaks?: number; soak?: number; thin?: number; viscosity?: number; tension?: number; color?: Hex; clarity?: number; [look: string]: unknown }
type Of = string | Stuff;
type Begin = Time | { hit: [Piece | string, Piece | string]; from?: number; nth?: number };
interface Make { of?: Of; wet?: number }
interface Cord { of?: Of }
interface Spot { along(share: number): Spot }
}
declare module "forge" { export * from "livwerk"; }
declare module "part:*" {
  import type { PartDef, PartFactory } from "livwerk";
  export const part: PartDef;
  const make: PartFactory;
  export default make;
}
declare module "asset:*" {
  import type { Hex, Layer } from "livwerk";
  const use: ((o?: { tile?: number; color?: Hex; bump?: number; rough?: number; on?: Layer | Layer[]; name?: string; [more: string]: unknown }) => any) & { readonly mat?: never };
  export default use;
}
