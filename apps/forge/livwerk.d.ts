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
  "figure.base": {
    args: {
      path: string;
      id: string;
      layout?: string;
    };
    ret: any;
  };
  "figure.gate": {
    args: {
      body: string;
      mesh: string;
      seam_loops?: string[];
      allow?: string[];
      posed?: string;
    };
    ret: any;
  };
  "figure.girth": {
    args: {
      id: string;
      at?: number | number[];
      range?: [number, number];
      mode?: string;
      n?: number;
      sel?: object;
    };
    ret: any;
  };
  "figure.joint": {
    args: {
      body: string;
      tests?: boolean;
      extreme?: boolean;
    };
    ret: any;
  };
  "figure.joint_check": {
    args: {
      body: string;
      joint: string;
      side?: string;
      mesh?: string;
      rot?: object;
      rest?: string;
      pivot?: [number, number, number];
      selfhit?: boolean;
    };
    ret: any;
  };
  "figure.load": {
    args: {
      path: string;
      id: string;
    };
    ret: {id: string, verts: number, tris: number, bones: number, rig: string};
  };
  "figure.local": {
    args: {
      body: string;
      mesh?: string;
    };
    ret: any;
  };
  "figure.marks": {
    args: {
      body: string;
      mesh?: string;
    };
    ret: any;
  };
  "figure.pose": {
    args: {
      body: string;
      id: string;
      rot: object;
      from?: string;
    };
    ret: any;
  };
  "figure.pose_check": {
    args: {
      body: string;
      mesh?: string;
      down?: object;
    };
    ret: any;
  };
  "figure.save": {
    args: {
      id: string;
      from: string;
      path: string;
    };
    ret: {id: string, path: string, bytes: number, moved_verts: number, max_move_mm: number};
  };
  "figure.selfhit": {
    args: {
      id: string;
      rest: string;
      reach?: number;
      min_depth?: number;
      sel?: object;
    };
    ret: any;
  };
  "figure.shape": {
    args: {
      id: string;
      path: string;
      name?: string;
      weight?: number;
    };
    ret: {id: string, name: string, moved_verts: number, max_mm: number};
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
  "file.check": {
    args: {
      path: string;
      max_tris?: number;
      max_tex?: number;
      max_mats?: number;
      strict?: boolean;
    };
    ret: {path: string, format: string, ok: boolean, objects: number, tris: number, mats: number, textures: number, problems: {level: string, what: string}[]};
  };
  "file.load": {
    args: {
      path: string;
      id: string;
      split?: boolean;
      lights?: boolean;
      rig?: string;
      clips?: string | string[];
      objects?: string[];
      subdiv?: number;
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
      textures?: "png" | "jpg" | "ktx2" | "bc7";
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
  "hair.attach": {
    args: {
      body: string;
      out: string;
      canon?: boolean;
      canon_file?: string;
      source?: string;
    };
    ret: any;
  };
  "hair.bake": {
    args: {
      style: string;
      attach: string;
      canon: string;
      id?: string;
      detail?: number;
      swap?: object;
      drop?: string[];
      rig?: string;
      bone?: string;
      dump?: string;
    };
    ret: any;
  };
  "hair.from_strands": {
    args: {
      path: string;
      id?: string;
      w_shell_mm?: number;
      w_strand_mm?: number;
      w_fine_mm?: number;
      tip_taper?: number;
      root_taper?: number;
      roll_deg?: number;
      normal_blend?: number;
      rig?: string;
      bone?: string;
    };
    ret: any;
  };
  "head.micro": {
    args: {
      in: string;
      out: string;
      eye_mat?: string;
      clear_mat?: string;
      face_mat?: string;
      lash_mat?: string;
      iris_ratio?: number;
      marks_out?: string;
    };
    ret: any;
  };
  "head.split_lip": {
    args: {
      in: string;
      out: string;
      mouth_mat?: string;
      face_mat?: string;
      lip_mat?: string;
      rings?: number;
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
      leaf?: {cells?: object[], cover?: number, mat?: string, many?: number, scale?: [number, number], under?: number, spread?: number, up?: number, cross?: boolean, rows?: number, fold?: number, droop?: number, lift?: [number, number, number], dark?: [number, number], warm?: number, dim?: number, deep?: number, lump?: number, size?: number, colors?: [number, number, number][], share?: number};
      twigs?: {mat?: string, under?: number, wide?: number, most?: number, shortest?: number, least?: number, step?: number, tint?: [number, number, number], all?: boolean};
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
  "mesh.uv_stretch": {
    args: {
      id: string;
      res?: number;
      sel?: object;
    };
    ret: any;
  };
  "mesh.volume": {
    args: {
      id: string;
      sel?: object;
    };
    ret: any;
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
  "shape.wrap": {
    args: {
      id: string;
      target: string;
      mats?: string[];
      pin_boundary?: boolean;
      stages?: number[];
      iters?: number;
      min_dot?: number;
      max_dist_mm?: number;
      pairs?: any;
      pair_weight?: number;
      from?: string;
      shape_out?: string;
      shape_name?: string;
      order?: number;
      nodata?: object;
      follow?: {sel: object, mode?: string, reach?: number}[];
    };
    ret: any;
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
      band?: number;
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
  "align.attach": {
    args: {
      character: number | string;
      port: string | {bone?: string, at: [number, number, number], axis: [number, number, number], kind?: string, length?: number, radius?: number, up?: [number, number, number], skin?: boolean};
      to: string | {bone?: string, at: [number, number, number], axis: [number, number, number], kind?: string, length?: number, radius?: number, up?: [number, number, number], skin?: boolean};
      target?: number | string;
      depth?: number;
      follow?: number;
      range?: [number, number];
      ref?: number | string;
      tilt?: number;
      twist?: number;
      pitch?: number;
      press?: number;
      open?: string;
      open_at?: number;
      bend?: string[];
      bend_max?: number;
      weight?: number;
      fade?: number;
      mover?: string;
      spine?: string[];
      spine_keep?: number;
      chest_keep?: number;
      limbs?: {upper: string, lower: string, end: string, keep?: string, pin?: string, on?: string, bend?: [number, number, number]}[];
      ground?: number;
    };
    ret: {port: string | {}, to: string | {}, target?: string, depth: number, follow: number, range?: [number, number], ref?: number, tilt: number, twist: number, pitch: number, press?: number, open?: string, open_at?: number, bend?: string[], bend_max?: number, back?: number, weight: number, fade: number, mover?: string, spine?: string[], spine_keep: number, chest_keep: number, limbs?: {}[], ground: number, w: number, auto_ref?: number, seen?: [number, number], missing: string[], aligned: boolean, why?: string, out: {off_mm: number, angle_deg: number, before_mm: number, before_deg: number, along_mm: number, ref_mm: number, depth_mm: number, pitch_deg: number, body_mm: number, body_at?: string[]}, limbs_out: {end: string, keep: number, kneel: number, end_off_mm: number, mid_off_mm: number}[]} | null;
  };
  "align.detach": {
    args: {
      character: number | string;
    };
    ret: null;
  };
  "align.info": {
    args: {
      character: number | string;
    };
    ret: {port: string | {}, to: string | {}, target?: string, depth: number, follow: number, range?: [number, number], ref?: number, tilt: number, twist: number, pitch: number, press?: number, open?: string, open_at?: number, bend?: string[], bend_max?: number, back?: number, weight: number, fade: number, mover?: string, spine?: string[], spine_keep: number, chest_keep: number, limbs?: {}[], ground: number, w: number, auto_ref?: number, seen?: [number, number], missing: string[], aligned: boolean, why?: string, out: {off_mm: number, angle_deg: number, before_mm: number, before_deg: number, along_mm: number, ref_mm: number, depth_mm: number, pitch_deg: number, body_mm: number, body_at?: string[]}, limbs_out: {end: string, keep: number, kneel: number, end_off_mm: number, mid_off_mm: number}[]} | null;
  };
  "align.set": {
    args: {
      character: number | string;
      port?: string | {bone?: string, at: [number, number, number], axis: [number, number, number], kind?: string, length?: number, radius?: number, up?: [number, number, number], skin?: boolean};
      to?: string | {bone?: string, at: [number, number, number], axis: [number, number, number], kind?: string, length?: number, radius?: number, up?: [number, number, number], skin?: boolean};
      target?: number | string | null;
      depth?: number;
      follow?: number;
      range?: [number, number] | null;
      ref?: number | string;
      tilt?: number;
      twist?: number;
      pitch?: number;
      press?: number | null;
      open?: string;
      open_at?: number;
      bend?: string[];
      bend_max?: number;
      weight?: number;
      fade?: number;
      mover?: string;
      spine?: string[];
      spine_keep?: number;
      chest_keep?: number;
      limbs?: {upper: string, lower: string, end: string, keep?: string, pin?: string, on?: string, bend?: [number, number, number]}[];
      ground?: number;
    };
    ret: {port: string | {}, to: string | {}, target?: string, depth: number, follow: number, range?: [number, number], ref?: number, tilt: number, twist: number, pitch: number, press?: number, open?: string, open_at?: number, bend?: string[], bend_max?: number, back?: number, weight: number, fade: number, mover?: string, spine?: string[], spine_keep: number, chest_keep: number, limbs?: {}[], ground: number, w: number, auto_ref?: number, seen?: [number, number], missing: string[], aligned: boolean, why?: string, out: {off_mm: number, angle_deg: number, before_mm: number, before_deg: number, along_mm: number, ref_mm: number, depth_mm: number, pitch_deg: number, body_mm: number, body_at?: string[]}, limbs_out: {end: string, keep: number, kneel: number, end_off_mm: number, mid_off_mm: number}[]} | null;
  };
  "asset.info": {
    args: {
      asset: {path?: string, blob?: string, url?: string, fnv?: string, demo?: boolean};
    };
    ret: {fnv: string, scenery: boolean, bounds: [number[], number[]], nodes: {name: string, parent: number}[], parts: {name: string, node: number, material: number, vertices: number, triangles: number, normals: boolean, uvs: boolean, colors: boolean}[], materials: {name: string, base_color: number[], double_sided: boolean, alpha_mode: string, texture: string | null, maps: string[], params: [string, number[]][]}[], lights: number, splats: number, bodies: number, colliders: number};
  };
  "asset.prepare": {
    args: {
      blob: string;
      style?: string;
      scenery?: {lod?: boolean | "own", lod_tris?: number, lod_err?: number, cache?: string};
      clips?: boolean;
      sound?: boolean;
      envmap?: boolean;
    };
    ret: {blob: string, stage: "parse" | "textures" | "ready", ready: boolean};
  };
  "audio.capture": {
    args: {
      path?: string;
      blob?: string;
      window?: number;
      stems?: boolean;
      stop?: boolean;
    };
    ret: {capturing?: boolean, rate: number, window?: number, stems?: boolean, seconds?: number, peak?: [number, number], rms?: [number, number], hash?: string, ended?: object[], meter?: {window: number, rms_db: [number, number][], peak_db: number[], groups: Record<string, [number, number][]>}, path?: string, blob?: string};
  };
  "audio.door": {
    args: {
      id: string;
      open?: number;
    };
    ret: {id: string, open: number};
  };
  "audio.feed": {
    args: {
      voice: number;
      blob: string;
    };
    ret: {voice: number, left: number, starved: number};
  };
  "audio.get": {
    args: {};
    ret: {device: string | null, rate: number, master: number, mixed_seconds: number, sounds: {id: string, seconds: number, rate: number, channels: number}[], voices: {voice: number, sound: string, seconds: number, gain: number, pan: number, pitch: number, loop: boolean, group: string, lowpass: number, reverb: number, placed: boolean, space?: [number, number], heard?: {gain: number, pan: number, cut: number, pitch: number, wet: number, wide: number, path: number}, fade_to?: number}[], groups: Record<string, {gain: number, lowpass: number, reverb: number}>, reverb: {room: number, damp: number, gain: number}};
  };
  "audio.group": {
    args: {
      group: string;
      gain?: number;
      lowpass?: number;
      reverb?: number;
      fade?: number;
      duck_by?: string;
      duck_gain?: number;
      duck_fade?: number;
      hall?: boolean | {room?: number, damp?: number, spread?: number, hipass?: number, dry?: number, wet?: number, predelay?: number, feedback?: number};
    };
    ret: {group: string, gain: number, lowpass: number, reverb: number, hall?: {room: number, damp: number, spread: number, hipass: number, dry: number, wet: number, predelay: number, feedback: number}};
  };
  "audio.listener": {
    args: {
      at?: [number, number, number];
      ahead?: [number, number, number];
      path?: {t: number, at: [number, number, number], ahead?: [number, number, number]}[];
      camera?: boolean;
    };
    ret: {mode: "camera" | "fixed" | "path", at: number[], ahead: number[]};
  };
  "audio.load": {
    args: {
      id: string;
      path?: string;
      blob?: string;
      url?: string;
      fnv?: string;
      live?: {rate?: number, channels?: number};
    };
    ret: {id: string, seconds: number, rate: number, channels: number, fnv: string};
  };
  "audio.play": {
    args: {
      sound?: string;
      gain?: number;
      pan?: number;
      pitch?: number;
      loop?: boolean;
      group?: string;
      lowpass?: number;
      reverb?: number;
      at?: [number, number, number];
      entity?: string;
      bone?: string;
      range?: number;
      offset?: number;
      falloff?: string;
      unit?: number;
      cap?: number;
      panning?: number;
      air_db?: number;
      air_hz?: number;
      doppler?: number;
      bed?: string;
      pick?: string[];
      vary?: {pitch?: number, gain?: number};
      delay?: number;
      limit?: number;
      steal?: boolean;
      cooldown?: number;
    };
    ret: {voice: number | null, sound: string, skipped?: "limit" | "cooldown"};
  };
  "audio.render": {
    args: {
      seconds: number;
      path?: string;
      blob?: string;
    };
    ret: {seconds: number, rate: number, peak: [number, number], rms: [number, number], hash: string, ended: {type: "audio.ended", voice: number, sound: string, group: string, how: "done" | "stopped" | "cut", mixed_seconds: number}[], path?: string, blob?: string};
  };
  "audio.reverb": {
    args: {
      room?: number;
      damp?: number;
      gain?: number;
    };
    ret: {room: number, damp: number, gain: number};
  };
  "audio.rooms": {
    args: {
      rooms?: {id: string, min?: [number, number, number], max?: [number, number, number], boxes?: {min: [number, number, number], max: [number, number, number]}[], seconds?: number, bright?: number, wet?: number}[];
      doors?: {id?: string, a: string, b: string, at: [number, number, number], size?: [number, number, number], open?: number, db?: number, hz?: number}[];
      wall?: {db?: number, hz?: number};
      outside?: {seconds?: number, bright?: number, wet?: number};
      off?: boolean;
    };
    ret: {on: boolean, rooms: number, doors: number, here: string};
  };
  "audio.set": {
    args: {
      voice: number;
      gain?: number;
      pan?: number;
      pitch?: number;
      lowpass?: number;
      reverb?: number;
      fade?: number;
    };
    ret: {voice: number, gain: number, pan: number, pitch: number, lowpass: number, reverb: number, fade_to?: number};
  };
  "audio.stop": {
    args: {
      voice?: number;
      sound?: string;
      group?: string;
    };
    ret: {stopped: number};
  };
  "audio.unload": {
    args: {
      id: string;
    };
    ret: {id: string, stopped: number};
  };
  "audio.volume": {
    args: {
      master?: number;
      group?: string;
      gain?: number;
      fade?: number;
    };
    ret: {master: number, groups: Record<string, number>};
  };
  "body.export": {
    args: {
      character: number | string;
      path: string;
    };
    ret: {path: string, bytes: number, version: number, vertices: number, triangles: number, nodes: number, joints: number, parts: {name: string, material: string, vertices: number, triangles: number, skinned: boolean}[]};
  };
  "body.info": {
    args: {
      character: number | string;
    };
    ret: {character: number, id: string, pack: string, topo: string, subdiv: number, control_vertices: number, control_quads: number, inner_vertices: number, vertices: number, triangles: number, bones: number, groups: string[], parts: string[], materials: string[], generic: number, fit_nodes: number, shapes: object, hints: string[], ddm: {name: string, vertices: number, bones: number, unit: number, active: boolean, stale: boolean, made_for: string, data_for: object, hints: string[]} | null};
  };
  "body.set": {
    args: {
      character: number | string;
      subdiv?: number;
      shapes?: object;
      clear?: boolean;
      ddm?: object | null;
    };
    ret: {character: number, id: string, pack: string, topo: string, subdiv: number, control_vertices: number, control_quads: number, inner_vertices: number, vertices: number, triangles: number, bones: number, groups: string[], parts: string[], materials: string[], generic: number, fit_nodes: number, shapes: object, hints: string[], ddm: {name: string, vertices: number, bones: number, unit: number, active: boolean, stale: boolean, made_for: string, data_for: object, hints: string[]} | null};
  };
  "camera.follow": {
    args: {
      entity?: number | string;
      bone?: string;
      mode?: string;
      offset?: [number, number, number];
      smooth?: number;
      off?: boolean;
      collide?: boolean;
    };
    ret: {eye: [number, number, number], target: [number, number, number], forward: [number, number, number], yaw: number, pitch: number, distance: number, fov: number, follow: {entity: string, bone: string | null, mode: string, offset: [number, number, number], smooth: number, at: [number, number, number], collide?: {want: number, reach: number, shown?: number}} | null, up: [number, number, number], shift: [number, number]};
  };
  "camera.list": {
    args: {};
    ret: {current: object, saved: Record<string, {yaw: number, pitch: number, distance: number, fov: number, target: [number, number, number], follow: {entity: string, bone: string | null, mode: string} | null}>};
  };
  "camera.look": {
    args: {
      position?: [number, number, number];
      target?: [number, number, number];
      forward?: [number, number, number];
      heading?: number;
      tilt?: number;
      distance?: number;
      fov?: number;
      up?: [number, number, number];
      shift?: [number, number];
    };
    ret: {eye: [number, number, number], target: [number, number, number], forward: [number, number, number], yaw: number, pitch: number, distance: number, fov: number, follow: {entity: string, bone: string | null, mode: string, offset: [number, number, number], smooth: number, at: [number, number, number], collide?: {want: number, reach: number, shown?: number}} | null, up: [number, number, number], shift: [number, number]};
  };
  "camera.orbit": {
    args: {
      yaw?: number;
      pitch?: number;
      distance?: number;
      fov?: number;
      target?: [number, number, number];
      clamp?: boolean;
    };
    ret: {yaw: number, pitch: number, distance: number, fov: number, target: [number, number, number]};
  };
  "camera.remove": {
    args: {
      name: string;
    };
    ret: {saved: number};
  };
  "camera.save": {
    args: {
      name: string;
    };
    ret: {name: string, saved: number};
  };
  "camera.use": {
    args: {
      name: string;
    };
    ret: {eye: [number, number, number], target: [number, number, number], forward: [number, number, number], yaw: number, pitch: number, distance: number, fov: number, follow: {entity: string, bone: string | null, mode: string, offset: [number, number, number], smooth: number, at: [number, number, number], collide?: {want: number, reach: number, shown?: number}} | null, up: [number, number, number], shift: [number, number]};
  };
  "canvas.clear": {
    args: {};
    ret: null;
  };
  "canvas.info": {
    args: {};
    ret: {state: "none" | "running" | "done" | "failed", done: number, total: number, queued: number, label: string | null, error: string | null, gpu_ms: number, build_ms: number, slowest: {ms: number, chunk: number, label: string | null}, passes: string[], targets: {name: string, size: [number, number], format: string, mips: boolean}[], show: string | null, saves: number, bytes: number};
  };
  "canvas.load": {
    args: {
      passes: Record<string, {path?: string, blob?: string, code?: string}>;
      targets: Record<string, {size: [number, number], format?: "rgba32float" | "rgba16float" | "rgba8unorm", mips?: boolean}>;
      steps?: {draw?: string, to?: string, inputs?: (string | null)[], frame?: number, time?: number, rects?: [number, number, number, number][], tiles?: {area?: [number, number, number, number], size: [number, number], batch?: number}, mip?: string, copy?: [string, string], label?: string}[];
      budget?: number;
    };
    ret: {state: "none" | "running" | "done" | "failed", done: number, total: number, queued: number, label: string | null, error: string | null, gpu_ms: number, build_ms: number, slowest: {ms: number, chunk: number, label: string | null}, passes: string[], targets: {name: string, size: [number, number], format: string, mips: boolean}[], show: string | null, saves: number, bytes: number};
  };
  "canvas.run": {
    args: {
      steps: {draw?: string, to?: string, inputs?: (string | null)[], frame?: number, time?: number, rects?: [number, number, number, number][], tiles?: {area?: [number, number, number, number], size: [number, number], batch?: number}, mip?: string, copy?: [string, string], label?: string}[];
      budget?: number;
    };
    ret: {state: "none" | "running" | "done" | "failed", done: number, total: number, queued: number, label: string | null, error: string | null, gpu_ms: number, build_ms: number, slowest: {ms: number, chunk: number, label: string | null}, passes: string[], targets: {name: string, size: [number, number], format: string, mips: boolean}[], show: string | null, saves: number, bytes: number};
  };
  "canvas.save": {
    args: {
      target: string;
      path: string;
      level?: number;
      as?: "png" | "raw";
    };
    ret: {state: "none" | "running" | "done" | "failed", done: number, total: number, queued: number, label: string | null, error: string | null, gpu_ms: number, build_ms: number, slowest: {ms: number, chunk: number, label: string | null}, passes: string[], targets: {name: string, size: [number, number], format: string, mips: boolean}[], show: string | null, saves: number, bytes: number};
  };
  "canvas.show": {
    args: {
      target?: string | null;
      srgb?: boolean;
    };
    ret: {state: "none" | "running" | "done" | "failed", done: number, total: number, queued: number, label: string | null, error: string | null, gpu_ms: number, build_ms: number, slowest: {ms: number, chunk: number, label: string | null}, passes: string[], targets: {name: string, size: [number, number], format: string, mips: boolean}[], show: string | null, saves: number, bytes: number};
  };
  "chain.attach": {
    args: {
      character: number | string;
      root: string;
      bones?: number;
      tip?: number;
      radius?: number;
      radius_tip?: number;
      density?: number;
      host?: number | string | false;
      end?: [number, number, number] | {character?: number | string, bone: string, offset?: number[], shift?: number[]} | false;
      on?: boolean;
      ground?: number | false;
      gravity?: [number, number, number];
      stretch?: number;
      shrink?: number;
      bend_max?: number;
      stiff_root?: number;
      stiff_tip?: number;
      damping?: number;
      friction?: number;
      thickness?: number;
      jump?: number;
      substeps?: number;
      iterations?: number;
    };
    ret: any;
  };
  "chain.detach": {
    args: {
      character: number | string;
      root?: string;
    };
    ret: {detached: number};
  };
  "chain.info": {
    args: {
      character: number | string;
      root?: string;
    };
    ret: {chains: unknown[], ms: {steps: number, solve: number, skin: number, all_chains: number}};
  };
  "chain.pull": {
    args: {
      character: number | string;
      root?: string;
      name?: string;
      node?: number;
      u?: number;
      to?: [number, number, number] | {character?: number | string, bone: string, offset?: number[], shift?: number[]};
      weight?: number;
    };
    ret: {name: string, node: number, to: unknown, weight: number, at: number[] | null};
  };
  "chain.release": {
    args: {
      character: number | string;
      root?: string;
      name?: string;
    };
    ret: {released: number};
  };
  "chain.rod": {
    args: {
      id?: string;
      n?: number;
      length?: number;
      r_root?: number;
      r_tip?: number;
      sides?: number;
      color?: number[];
    };
    ret: {character: number, id: string, root: string, bones: number};
  };
  "chain.set": {
    args: {
      character: number | string;
      root?: string;
      host?: number | string | false;
      end?: [number, number, number] | {character?: number | string, bone: string, offset?: number[], shift?: number[]} | false;
      on?: boolean;
      ground?: number | false;
      gravity?: [number, number, number];
      stretch?: number;
      shrink?: number;
      bend_max?: number;
      stiff_root?: number;
      stiff_tip?: number;
      damping?: number;
      friction?: number;
      thickness?: number;
      jump?: number;
      substeps?: number;
      iterations?: number;
    };
    ret: {chains: unknown[]};
  };
  "character.has": {
    args: {
      character: number | string;
      nodes?: string[];
      morphs?: string[];
    };
    ret: {nodes: boolean[], morphs: boolean[]};
  };
  "character.list": {
    args: {};
    ret: {character: number, id: string, name: string, clip: string | null, time: number, paused: boolean}[];
  };
  "character.load": {
    args: {
      blob?: string;
      path?: string;
      demo?: boolean;
      id?: string;
      url?: string;
      fnv?: string;
    };
    ret: {character: number, id: string, clips: {name: string, duration: number}[], morphs: string[], bones: number, vertices: number, triangles: number, bounds: [number[], number[]], notes?: string[]};
  };
  "character.place": {
    args: {
      character: number | string;
      position?: [number, number, number];
      rotation?: [number, number, number];
      yaw?: number;
      parent?: number | string | null;
      bone?: string;
      reset?: boolean;
    };
    ret: {entity: number, id: string, position: [number, number, number], rotation: [number, number, number], scale: number, parent: string | null, bone: string | null};
  };
  "character.unload": {
    args: {
      character: number | string;
    };
    ret: null;
  };
  "clips.attach": {
    args: {
      character: number | string;
      path?: string;
      blob?: string;
      url?: string;
      fnv?: string;
      slot?: string;
      mode?: string;
      prefix?: string;
      ground?: boolean | {};
      in_place?: boolean;
      measure?: string[];
    };
    ret: {clips: {name: string, duration: number, slot?: string}[], slots: Record<string, {clips: number, mode: string, scale: number, bones: number, dropped: number, dropped_names: string[]}>};
  };
  "clips.detach": {
    args: {
      character: number | string;
      slot?: string;
    };
    ret: {clips: {name: string, duration: number, slot?: string}[], slots: Record<string, {clips: number, mode: string, scale: number, bones: number, dropped: number, dropped_names: string[]}>};
  };
  "clips.list": {
    args: {
      character: number | string;
    };
    ret: {clips: {name: string, duration: number, slot?: string}[], slots: Record<string, {clips: number, mode: string, scale: number, bones: number, dropped: number, dropped_names: string[]}>};
  };
  "cloth.cape": {
    args: {
      host: number | string;
      neck: string;
      bone?: string;
      id?: string;
      drop?: number;
      back?: number;
      tilt?: number;
      gap?: number;
      rx?: number;
      rz?: number;
      shoulder?: string;
      seat?: number | boolean;
      wrap?: number;
      flare?: number;
      length?: number;
      nu?: number;
      nv?: number;
      grade?: number;
      dense?: number;
      color?: number[];
      lining?: number[];
      settle?: number;
      on?: boolean;
      rate?: number;
      ground?: number | false;
      gravity?: [number, number, number];
      wind?: [number, number, number];
      gust?: number;
      density?: number;
      stretch?: number;
      limit?: number;
      clip?: number;
      bend?: number;
      hem?: number;
      shear?: number;
      compress?: number;
      air?: number;
      damping?: number;
      calm?: number;
      smooth?: number;
      friction?: number;
      thickness?: number;
      self_fat?: number;
      mend?: number;
      jump?: number;
      substeps?: number;
      iterations?: number;
      tether?: number;
      leash?: number;
      stray?: number;
      recover?: number;
      clear?: number;
      lazy?: boolean;
      glide?: number;
      pins?: number;
      open?: number[];
      under?: string[];
      chains?: string[];
      guard?: number;
    };
    ret: any;
  };
  "cloth.grab": {
    args: {
      cloth: number | string;
      name?: string;
      uv?: [number, number];
      vertex?: number;
      to?: [number, number, number];
      lift?: [number, number, number];
      stiff?: number;
    };
    ret: {name: string, vertex: number, from: [number, number, number], to: [number, number, number], stiff: number};
  };
  "cloth.info": {
    args: {
      cloth: number | string;
      measure?: boolean;
    };
    ret: any;
  };
  "cloth.ready": {
    args: {
      cloth: number | string;
    };
    ret: {ready: boolean, busy: boolean};
  };
  "cloth.release": {
    args: {
      cloth: number | string;
      name?: string;
    };
    ret: {released: number};
  };
  "cloth.remove": {
    args: {
      cloth: number | string;
    };
    ret: null;
  };
  "cloth.reset": {
    args: {
      cloth: number | string;
      settle?: number;
      pose?: boolean;
    };
    ret: any;
  };
  "cloth.set": {
    args: {
      cloth: number | string;
      on?: boolean;
      rate?: number;
      ground?: number | false;
      gravity?: [number, number, number];
      wind?: [number, number, number];
      gust?: number;
      density?: number;
      stretch?: number;
      limit?: number;
      clip?: number;
      bend?: number;
      hem?: number;
      shear?: number;
      compress?: number;
      air?: number;
      damping?: number;
      calm?: number;
      smooth?: number;
      friction?: number;
      thickness?: number;
      self_fat?: number;
      mend?: number;
      jump?: number;
      substeps?: number;
      iterations?: number;
      tether?: number;
      leash?: number;
      stray?: number;
      recover?: number;
      clear?: number;
      lazy?: boolean;
      glide?: number;
      pins?: number;
      open?: number[];
      under?: string[];
      chains?: string[];
      guard?: number;
    };
    ret: any;
  };
  "cloth.wear": {
    args: {
      character: number | string;
      host: number | string;
      bone?: string;
      net?: string;
      skip?: string[];
      settle?: number;
      ground?: number;
      thickness?: number;
      guard?: number;
      tether?: number;
      leash?: number;
      stray?: number;
      recover?: number;
      under?: string[];
      chains?: string[];
    };
    ret: {cloth: number, id: string, pins: number, garment: boolean, coarse_verts: number, render_verts: number, links: number, skin_points: number, contacts: number, depth_mm: number, max_speed: number, log: string[]};
  };
  "cloth.wind": {
    args: {
      cloth?: number | string;
      velocity?: [number, number, number];
      gust?: number;
    };
    ret: {cloths: number};
  };
  "cloud.set": {
    args: {
      density?: number;
      y?: number;
      thick?: number;
      cover?: number;
      size?: number;
      relief?: number;
      detail?: number;
      flow?: [number, number];
      shift?: [number, number];
      color?: [number, number, number];
      haze?: number;
      puff?: number;
      shade?: number;
      fade?: number;
      off?: boolean;
    };
    ret: {density: number, y: number, thick: number, cover: number, size: number, relief: number, detail: number, flow: [number, number], shift: [number, number], color: [number, number, number], haze: number, puff: number, shade: number, fade: number, on: boolean};
  };
  "collide.info": {
    args: {};
    ret: {on: boolean, cell: number, slope: number, step: number, radius: number, height: number, min_area: number, skip: string[], no_walk: string[], triangles: number, bytes: number, blocks: {id: string, triangles: number, bytes: number, tiles: [number, number], moving: string[], off?: string[], build_ms?: number}[], work?: {rekeyed: number, rebuilt: number}};
  };
  "collide.query": {
    args: {
      points: [number, number, number][];
    };
    ret: {points: {floor: number | null, walk: boolean, pushed: boolean, at: [number, number] | null}[]};
  };
  "collide.set": {
    args: {
      on?: boolean;
      cell?: number;
      slope?: number;
      step?: number;
      radius?: number;
      height?: number;
      min_area?: number;
      skip?: string[];
      no_walk?: string[];
    };
    ret: {on: boolean, cell: number, slope: number, step: number, radius: number, height: number, min_area: number, skip: string[], no_walk: string[], triangles: number, bytes: number, blocks: {id: string, triangles: number, bytes: number, tiles: [number, number], moving: string[], off?: string[], build_ms?: number}[], work?: {rekeyed: number, rebuilt: number}};
  };
  "data.env": {
    args: {
      name: string;
    };
    ret: {value: string | null};
  };
  "data.path": {
    args: {
      path: string;
      join?: string[];
    };
    ret: {path: string, name: string | null, stem: string | null, ext: string | null, absolute: boolean};
  };
  "data.put": {
    args: {
      id: string;
      text: string;
    };
    ret: {id: string, bytes: number};
  };
  "data.source_text": {
    args: {
      source: {path?: string, blob?: string, url?: string, fnv?: string, bytes?: number};
      what?: string;
    };
    ret: {text: string, source: {path?: string, blob?: string, url?: string, fnv: string, bytes?: number}};
  };
  "data.stat": {
    args: {
      path: string;
      image?: boolean;
    };
    ret: {exists: boolean, file: boolean, bytes?: number, width?: number, height?: number, image_error?: string};
  };
  "data.text": {
    args: {
      blob?: string;
      path?: string;
      json?: boolean;
    };
    ret: {text: string, json_error?: string};
  };
  "decal.layer": {
    args: {
      character: number | string;
      material: string;
      path?: string;
      blob?: string;
      url?: string;
      opacity?: number;
      off?: boolean;
    };
    ret: {material: string, map: "layer", on: boolean, source?: object, size?: [number, number] | null, opacity?: number, removed?: boolean};
  };
  "decal.list": {
    args: {
      character: number | string;
    };
    ret: {decals: Record<string, object>, missing: string[]};
  };
  "decal.remove": {
    args: {
      character: number | string;
      name?: string;
    };
    ret: {removed: string[]};
  };
  "decal.set": {
    args: {
      character: number | string;
      name: string;
      order?: number;
      shape?: string;
      points?: string[];
      offset?: [number, number, number];
      dir?: [number, number, number];
      up?: [number, number, number];
      size?: [number, number];
      depth?: number;
      soft?: number;
      width?: [number, number, number];
      color?: [number, number, number];
      opacity?: number;
      blend?: string;
      target?: string;
      mirror?: boolean;
      on?: string[];
      image?: {size: [number, number], alpha: string};
    };
    ret: {name: string, decal: object};
  };
  "engine.audit": {
    args: {
      deep?: boolean;
    };
    ret: {ok: boolean, problems: string[], deform_gpu_only: string[]};
  };
  "engine.commands": {
    args: {
      name?: string;
      full?: boolean;
    };
    ret: {commands: {}[], plugins?: string[], schedule?: [string, number, string][], states?: {}[], views?: {}[]};
  };
  "engine.schema": {
    args: {
      component?: string;
    };
    ret: {states: {name: string, doc: string, exact: boolean, version: number, migrations: number[], fields: {path: string, type: string, doc: string, example: string}[]}[], views: {name: string, doc: string}[]};
  };
  "engine.selfcheck": {
    args: {};
    ret: {math_digest: string};
  };
  "engine.times": {
    args: {};
    ret: {avg_us: Record<string, number>, max_us: Record<string, number>, sum_us: Record<string, number>, total_avg_us: number, characters: number, calls: number};
  };
  "eye.box": {
    args: {
      entity?: string;
      bones?: string[];
      size?: [number, number];
      limit?: number;
    };
    ret: {size: [number, number], count: number, truncated: boolean, rows: {id: string, on_screen: boolean, inside: number, box?: [number, number, number, number], center?: [number, number], depth?: [number, number], where?: string, approx?: string[], world: {min: number[], max: number[]}, bones?: Record<string, {pixel?: [number, number], depth?: number, on_screen: boolean}>}[]};
  };
  "eye.capture": {
    args: {
      kinds: string[];
      path?: string;
      blob?: string;
      depth_range?: [number, number];
    };
    ret: {capture: number, kinds: string[], pending: number, next: string};
  };
  "eye.look": {
    args: {
      size?: [number, number];
      entity?: string;
      by?: string;
      path?: string;
      blob?: string;
      legend?: boolean;
      limit?: number;
      parts?: number;
      legend_limit?: number;
    };
    ret: {size: [number, number], step: number, background: number, ground: number, entities: {id: string, pixels: number, share: number, box: [number, number, number, number], depth: [number, number], hidden: number, hidden_by?: Record<string, number>, clipped: number, approx?: string[], parts?: {}[]}[], approximate?: string, not_visible?: string[], legend?: {color: string, entity: string, part?: string, material?: string, bone?: string, pixels: number}[], image?: {path?: string, blob?: string, width: number, height: number, bytes: number}, truncated: boolean};
  };
  "eye.mesh": {
    args: {
      character: number | string;
      path: string;
    };
    ret: {path: string, bytes: number, vertices: number, parts: {part: number, material: string, vertices: number, triangles: number}[]};
  };
  "eye.pick": {
    args: {
      x: number;
      y: number;
      size?: [number, number];
      full?: boolean;
    };
    ret: {hit: boolean, entity?: string, part?: string, material?: string, bone?: string, soft?: string, triangle?: number, position?: [number, number, number], distance?: number, depth?: number, normal?: [number, number, number], uv?: [number, number], outline?: boolean, approx?: string[], behind?: {entity: string, part: string, distance: number}[], pixel: [number, number], size: [number, number]};
  };
  "eye.results": {
    args: {
      capture?: number;
      limit?: number;
    };
    ret: {pending: number, in_flight: number, results: {capture: number, kind: string, step: number, size?: [number, number], image?: {}, error?: string}[]};
  };
  "eye.strip": {
    args: {
      steps?: number;
      frames?: number;
      dt?: number;
      replay?: boolean | string | {};
      size?: [number, number];
      cols?: number;
      mode?: string;
      entity?: string;
      path?: string;
      blob?: string;
    };
    ret: {source: string, steps: number, tile: [number, number], cols: number, frames: {step: number, changed: number, entities: Record<string, {box: [number, number, number, number] | null, pixels: number}>}[], most_change?: {step: number, changed: number}, approximate?: string, image?: {path?: string, blob?: string, width: number, height: number, bytes: number}};
  };
  "eye.why": {
    args: {
      entity: string;
      size?: [number, number];
    };
    ret: {entity: string, visible: boolean, reason: "visible" | "not_loaded" | "no_geometry" | "nan" | "zero_scale" | "transparent" | "behind_camera" | "out_of_view" | "too_small" | "culled" | "occluded", detail: string, hint?: string, approximate?: string, approx?: string[], checks: string[], size: [number, number]};
  };
  "eyes.attach": {
    args: {
      character: number | string;
      look: [string, string] | string;
      fwd?: [number, number, number];
      up?: [number, number, number];
      seed?: number;
      pupil?: number;
      lids?: {pairs: [string, string][], close: string}[];
      head?: [string, string];
      range?: "anime" | "real" | number[];
    };
    ret: {look: [string, string], head: boolean, lid_keys: number};
  };
  "eyes.detach": {
    args: {
      character: number | string;
    };
    ret: null;
  };
  "eyes.look": {
    args: {
      character: number | string;
      target: string | [number, number, number];
      face?: boolean;
    };
    ret: null;
  };
  "eyes.set": {
    args: {
      character: number | string;
      lum?: number;
      arousal?: number;
      speaking?: boolean;
      blink?: boolean;
      range?: "anime" | "real" | number[];
    };
    ret: {lum: number, arousal: number, speaking: boolean, blink: boolean, range: number[] | null};
  };
  "field.attach": {
    args: {
      character: number | string;
    };
    ret: {attached: boolean, prims: number, cells: number};
  };
  "field.detach": {
    args: {
      character: number | string;
    };
    ret: null;
  };
  "field.info": {
    args: {
      character: number | string;
    };
    ret: {attached: boolean, prims: number, cells: number};
  };
  "field.path": {
    args: {
      character: number | string;
      from: [number, number, number];
      to: [number, number, number];
      offset?: number;
    };
    ret: {points: number[][], length: number};
  };
  "field.query": {
    args: {
      character: number | string;
      points: [number, number, number][];
    };
    ret: {hits: ({dist: number, dir: number[], bone: string} | null)[]};
  };
  "field.slice": {
    args: {
      character: number | string;
      origin: [number, number, number];
      u: [number, number, number];
      v: [number, number, number];
      nx?: number;
      ny?: number;
    };
    ret: {nx: number, ny: number, mm: number[][]};
  };
  "flesh.attach": {
    args: {
      character: number | string;
      bone?: string;
      keys?: string[];
      prefix?: string;
      groups?: {bone: string, keys?: string[], prefix?: string, sway?: boolean | {k?: number, freq?: number, damp?: number}, apart?: boolean}[];
      sway?: boolean | {k?: number, freq?: number, damp?: number};
      apart?: boolean;
      on?: boolean;
      firm?: number;
      gravity?: [number, number, number];
    };
    ret: {on: boolean, firm: number, gravity: number[], groups: {bone: string, keys: string[], dir: number[] | null, weights: number[] | null}[], missing: string[]};
  };
  "flesh.detach": {
    args: {
      character: number | string;
    };
    ret: null;
  };
  "flesh.info": {
    args: {
      character: number | string;
    };
    ret: {on: boolean, firm: number, gravity: number[], groups: {bone: string, keys: string[], dir: number[] | null, weights: number[] | null}[], missing: string[]};
  };
  "flesh.set": {
    args: {
      character: number | string;
      on?: boolean;
      firm?: number;
      gravity?: [number, number, number];
    };
    ret: {on: boolean, firm: number, gravity: number[], groups: {bone: string, keys: string[], dir: number[] | null, weights: number[] | null}[], missing: string[]};
  };
  "fog.set": {
    args: {
      density?: number;
      start?: number;
      color?: [number, number, number];
      low?: number;
      height?: number;
      sun?: [number, number, number];
      aniso?: number;
      falloff?: number;
      patch?: number;
      patch_size?: number;
      hug?: number;
      off?: boolean;
    };
    ret: {density: number, start: number, color: [number, number, number], low: number, height: number, sun: [number, number, number], aniso: number, falloff: number, patch: number, patch_size: number, hug: number, on: boolean};
  };
  "fog.volume": {
    args: {
      id?: string;
      center?: [number, number, number];
      size?: [number, number, number] | number;
      density?: number;
      color?: [number, number, number] | null;
      wisp?: number;
      off?: boolean;
    };
    ret: {count: number, max: number, volumes: Record<string, {center: [number, number, number], size: [number, number, number], density: number, color?: [number, number, number], wisp?: number}>};
  };
  "follow.attach": {
    args: {
      character: number | string;
      host: number | string;
      bones?: any;
      morphs?: boolean;
      pin?: any;
      on?: boolean;
    };
    ret: {host: string, on: boolean, morphs: boolean, bones?: object, bound?: [string, string][], loose?: string[], keys?: number, missing?: string[], pin?: {mode: string, reach: number, power: number, samples: number, rigid?: string[], lift?: number, materials?: string[], bones?: string[], keys?: object, anchors: number, near: number, far: number, error?: string}} | null;
  };
  "follow.detach": {
    args: {
      character: number | string;
    };
    ret: null;
  };
  "follow.info": {
    args: {
      character: number | string;
    };
    ret: {host: string, on: boolean, morphs: boolean, bones?: object, bound?: [string, string][], loose?: string[], keys?: number, missing?: string[], pin?: {mode: string, reach: number, power: number, samples: number, rigid?: string[], lift?: number, materials?: string[], bones?: string[], keys?: object, anchors: number, near: number, far: number, error?: string}} | null;
  };
  "footing.attach": {
    args: {
      character: number | string;
      legs: "asset" | {upper: string, lower: string, end: string, toe?: string}[];
      terrain?: boolean;
      stride?: boolean;
      pivot?: boolean;
      lead?: "asset" | [string, number][];
      enabled?: boolean;
    };
    ret: object | null;
  };
  "footing.detach": {
    args: {
      character: number | string;
    };
    ret: null;
  };
  "footing.info": {
    args: {
      character: number | string;
    };
    ret: object | null;
  };
  "footing.set": {
    args: {
      character: number | string;
      enabled?: boolean;
      terrain?: boolean;
      stride?: boolean;
      pivot?: boolean;
    };
    ret: object | null;
  };
  "game.open": {
    args: {
      dir: string;
      pass?: any;
    };
    ret: {id: string, name: string, dir: string};
  };
  "game.passed": {
    args: {};
    ret: {from: string | null, pass: any};
  };
  "grass.set": {
    args: {
      id?: string;
      map?: {path?: string, blob?: string, size: [number, number]} | null;
      tone?: {path?: string, blob?: string} | null;
      area?: [number, number, number, number];
      y?: number;
      density?: number;
      height?: [number, number];
      width?: number;
      reach?: number;
      bend?: number;
      clump?: [number, number];
      wind?: number;
      press?: [number, number, number, number];
      root?: [number, number, number];
      tip?: [number, number, number];
      dry?: [number, number, number];
      gain?: number;
      gloss?: number;
      through?: number;
      off?: boolean;
    };
    ret: {count: number, max: number, fields: Record<string, object>};
  };
  "ground.attach": {
    args: {
      character: number | string;
      height?: number;
      tilt?: number;
      skip?: string[];
      soft?: (string | {bone: string, facing?: [number, number, number], sink?: number})[];
      sink?: number;
      lean?: string[];
      limbs?: {upper: string, lower: string, end: string}[];
      press?: boolean;
      enabled?: boolean;
    };
    ret: {height: number, tilt: number, skip?: string[], soft?: (string | {})[], sink?: number, lean?: string[], press?: boolean, base?: number, enabled: boolean, missing: string[], points: number, lowest?: {bone: string, soft: boolean}, gaps_mm?: Record<string, number>, limbs?: {upper: string, lower: string, end: string}[], limbs_mm?: (number | null)[][], out: {before_mm: number, lift_mm: number, tilt_deg: number}} | null;
  };
  "ground.detach": {
    args: {
      character: number | string;
    };
    ret: null;
  };
  "ground.info": {
    args: {
      character: number | string;
    };
    ret: {height: number, tilt: number, skip?: string[], soft?: (string | {})[], sink?: number, lean?: string[], press?: boolean, base?: number, enabled: boolean, missing: string[], points: number, lowest?: {bone: string, soft: boolean}, gaps_mm?: Record<string, number>, limbs?: {upper: string, lower: string, end: string}[], limbs_mm?: (number | null)[][], out: {before_mm: number, lift_mm: number, tilt_deg: number}} | null;
  };
  "ground.set": {
    args: {
      character: number | string;
      enabled?: boolean;
      height?: number;
      tilt?: number;
    };
    ret: {height: number, tilt: number, skip?: string[], soft?: (string | {})[], sink?: number, lean?: string[], press?: boolean, base?: number, enabled: boolean, missing: string[], points: number, lowest?: {bone: string, soft: boolean}, gaps_mm?: Record<string, number>, limbs?: {upper: string, lower: string, end: string}[], limbs_mm?: (number | null)[][], out: {before_mm: number, lift_mm: number, tilt_deg: number}} | null;
  };
  "gshead.dump": {
    args: {
      character: number | string;
      path: string;
    };
    ret: {character: number, path: string, pending: boolean};
  };
  "gshead.info": {
    args: {
      character: number | string;
    };
    ret: {character: number, id: string, on: boolean, name?: string, count?: number, shading?: string, hidden?: string[], layers: {layer: string, name: string, count: number, on: boolean, fnv: string, host?: string, hide?: boolean}[], scale?: number, exposure?: number, bias?: number, outline?: boolean, antialias?: boolean};
  };
  "gshead.set": {
    args: {
      character: number | string;
      layer?: string;
      path?: string;
      blob?: string;
      url?: string;
      fnv?: string;
      on?: boolean;
      host?: number | string;
      hide?: boolean;
      scale?: number;
      exposure?: number;
      bias?: number;
      outline?: boolean;
      antialias?: boolean;
      off?: boolean;
    };
    ret: {character: number, id: string, on: boolean, name?: string, count?: number, shading?: string, hidden?: string[], layers: {layer: string, name: string, count: number, on: boolean, fnv: string, host?: string, hide?: boolean}[], scale?: number, exposure?: number, bias?: number, outline?: boolean, antialias?: boolean};
  };
  "gshead.verts": {
    args: {
      character: number | string;
      path: string;
      as?: string;
    };
    ret: {character: number, path: string, as: string, topo: string, verts: number, pending: boolean};
  };
  "helper.attach": {
    args: {
      character: number | string;
      rules: object;
      on?: boolean;
      over_clip?: boolean;
    };
    ret: {on: boolean, over_clip: boolean, rules: number, missing: string[], bones: Record<string, {source: string, chain: string[], mirror_x: boolean, deg: number, rot: number[], rule: number[], off_deg: number}>};
  };
  "helper.detach": {
    args: {
      character: number | string;
    };
    ret: null;
  };
  "helper.info": {
    args: {
      character: number | string;
    };
    ret: {on: boolean, over_clip: boolean, rules: number, missing: string[], bones: Record<string, {source: string, chain: string[], mirror_x: boolean, deg: number, rot: number[], rule: number[], off_deg: number}>};
  };
  "helper.set": {
    args: {
      character: number | string;
      on?: boolean;
      over_clip?: boolean;
    };
    ret: {on: boolean, over_clip: boolean, rules: number, missing: string[], bones: Record<string, {source: string, chain: string[], mirror_x: boolean, deg: number, rot: number[], rule: number[], off_deg: number}>};
  };
  "ik.attach": {
    args: {
      character: number | string;
      rig: {slots: string[], limb?: Record<string, {follow?: string, pole?: string, plant?: boolean, desc?: {}}>, pelvis?: boolean, glide?: [number, number]};
      follow?: boolean;
    };
    ret: {actors: number, slots: number, limbs: Record<string, {ok: boolean, mode: string}>, pelvis: boolean, missing: string[]};
  };
  "ik.body": {
    args: {
      character: number | string;
      shapes?: {}[];
      sockets?: {}[];
      limb?: Record<string, {obs?: [number | string, number][], part_end?: number, part_upper?: number}>;
    };
    ret: {shapes: number, sockets: number, missing: string[]};
  };
  "ik.detach": {
    args: {
      character: number | string;
    };
    ret: {actors: number};
  };
  "ik.info": {
    args: {
      character: number | string;
    };
    ret: {actors: number, slots?: number, limbs?: {}, pelvis?: boolean, missing?: string[]};
  };
  "ik.pair": {
    args: {
      pairs?: {}[];
      pushes?: {}[];
    };
    ret: {pairs: number, pushes: number};
  };
  "ik.reset": {
    args: {};
    ret: null;
  };
  "ik.side.drop": {
    args: {
      name: string;
    };
    ret: {was: boolean};
  };
  "ik.side.info": {
    args: {
      name: string;
    };
    ret: {exists: boolean, valid: boolean, actors?: number, pairs?: number[], pushes?: number[], time?: number, chan?: {}[]};
  };
  "ik.side.make": {
    args: {
      name: string;
      actors: ({limbs?: {}[], shapes?: {}[], sockets?: {}[], pelvis?: boolean, plant?: boolean[]} | {copy: number | string, plant?: boolean[]})[];
      links?: {follower: number | string, leader: number | string, as: [number, number]};
      bind?: {character: number | string, model?: boolean}[];
      doc?: {component: string, entity?: string, field: string};
      snap?: {component: string, entity?: string, field: string, what?: string};
    };
    ret: {actors: number, pairs: number, pushes: number, valid: boolean};
  };
  "ik.side.state": {
    args: {
      name: string;
      limbs: ({mode: string, partner?: number, attach?: number, surface?: number, standoff?: number, w_pos?: number, w_rot?: number, w_bend?: number} | null)[][];
      fade?: number;
    };
    ret: null;
  };
  "ik.state": {
    args: {
      character: number | string;
      limbs: Record<string, {mode: string, w_pos?: number, w_rot?: number, w_bend?: number, partner?: number | string, attach?: number, anchor?: string, standoff?: number, surface?: number, follow?: string, pole?: string}>;
      fade?: number;
      glide?: boolean;
      glide_s?: number;
    };
    ret: {actors: number, slots: number, limbs: Record<string, {ok: boolean, mode: string}>, pelvis: boolean, missing: string[]};
  };
  "image.brightest": {
    args: {
      path: string;
      weights: number[];
      rows?: [number, number];
    };
    ret: {width: number, height: number, rows: [number, number], x: number | null, y: number | null, value: number | null};
  };
  "image.diff": {
    args: {
      a: string;
      b: string;
      threshold?: number;
      grid?: number;
      fit?: boolean;
      path?: string;
      blob?: string;
      max_mismatch?: number;
      max_mean?: number;
    };
    ret: {same: boolean, size: [number, number], threshold: number, mismatch: number, mean_abs: number, rms: number, max: number, psnr?: number, box?: [number, number, number, number], worst?: {box: [number, number, number, number], mismatch: number, where: string}, verdict: string, fitted?: boolean, image?: {}};
  };
  "input.get": {
    args: {};
    ret: {keys: string[], buttons: number[], pointer: [number, number] | null, size: [number, number], focused: boolean, pads: {pad: number, name: string, buttons: string[], axes: Record<string, number>}[], ime: {on: boolean, area: [number, number, number, number] | null}};
  };
  "input.ime": {
    args: {
      on?: boolean;
      area?: [number, number, number, number];
    };
    ret: {on: boolean, area: [number, number, number, number] | null};
  };
  "input.rumble": {
    args: {
      pad?: number;
      low?: number;
      high?: number;
      seconds?: number;
    };
    ret: {pads: number[]};
  };
  "input.send": {
    args: {
      events: ({type: "key", key: string, down: boolean, repeat?: boolean} | {type: "tap", key: string} | {type: "pointer", x: number, y: number} | {type: "pointer", leave: true} | {type: "button", button?: number, down: boolean, x?: number, y?: number} | {type: "click", x: number, y: number, button?: number} | {type: "wheel", dx?: number, dy?: number} | {type: "motion", dx: number, dy: number} | {type: "text", text: string} | {type: "focus", focused: boolean} | {type: "resize", size: [number, number]} | {type: "pad", pad: number, connected: boolean, name?: string} | {type: "pad_button", pad: number, button: string, down: boolean} | {type: "pad_axis", pad: number, axis: string, value: number})[];
    };
    ret: {events: number, now: {keys: string[], buttons: number[], pointer: [number, number] | null, size: [number, number], focused: boolean, pads: {pad: number, name: string, buttons: string[], axes: Record<string, number>}[], ime: {on: boolean, area: [number, number, number, number] | null}}};
  };
  "jiggle.attach": {
    args: {
      character: number | string;
      set: {chains: {}[], colliders?: {}[]} | "asset";
      tune?: {head?: {}, cloth?: {}, colliders?: boolean, links?: boolean | "all", link_stretch?: [number, number]};
      tag?: string;
      hips?: string;
      jump?: number;
      air?: number;
    };
    ret: {tags: string[], body?: {}, items?: {}, log: string[]};
  };
  "jiggle.detach": {
    args: {
      character: number | string;
      tag?: string;
    };
    ret: {tags: string[]};
  };
  "jiggle.info": {
    args: {
      character: number | string;
    };
    ret: {tags: string[], body?: {}, items?: {}, log: string[]};
  };
  "jiggle.reset": {
    args: {
      character: number | string;
    };
    ret: null;
  };
  "jiggle.weight": {
    args: {
      character: number | string;
      chain: string;
      weight: number;
    };
    ret: {chains: string[]};
  };
  "jointfix.attach": {
    args: {
      character: number | string;
      drives: object[] | object;
      rename?: object;
      on?: boolean;
      gain?: number;
    };
    ret: {on: boolean, gain: number, stale: boolean, made_for: string, body: string, missing: string[], drives: Record<string, {keys: number, sides: Record<string, {bone: string, parent: string, angle_deg: number, dir: number[], tri: number, weights: Record<string, number>} | {bones: {bone: string, parent: string}[], nearest: number, dist: number, sigma: number, weights: Record<string, number>}>}>};
  };
  "jointfix.detach": {
    args: {
      character: number | string;
    };
    ret: null;
  };
  "jointfix.info": {
    args: {
      character: number | string;
    };
    ret: {on: boolean, gain: number, stale: boolean, made_for: string, body: string, missing: string[], drives: Record<string, {keys: number, sides: Record<string, {bone: string, parent: string, angle_deg: number, dir: number[], tri: number, weights: Record<string, number>} | {bones: {bone: string, parent: string}[], nearest: number, dist: number, sigma: number, weights: Record<string, number>}>}>};
  };
  "jointfix.set": {
    args: {
      character: number | string;
      on?: boolean;
      gain?: number;
      restamp?: boolean;
    };
    ret: {on: boolean, gain: number, stale: boolean, made_for: string, body: string, missing: string[], drives: Record<string, {keys: number, sides: Record<string, {bone: string, parent: string, angle_deg: number, dir: number[], tri: number, weights: Record<string, number>} | {bones: {bone: string, parent: string}[], nearest: number, dist: number, sigma: number, weights: Record<string, number>}>}>};
  };
  "landmark.list": {
    args: {
      character: number | string;
    };
    ret: {landmarks: Record<string, {pos: [number, number, number], bone: string, from: "asset" | "set", pinned: boolean, face?: number, w?: number[], now: [number, number, number]}>};
  };
  "landmark.set": {
    args: {
      character: number | string;
      points?: Record<string, {pos?: [number, number, number], bone?: string, face?: number, w?: [number, number, number, number]} | null>;
      clear?: boolean;
    };
    ret: {count: number};
  };
  "light.ambient": {
    args: {
      sky?: [number, number, number];
      ground?: [number, number, number];
    };
    ret: {sky: number[], ground: number[]};
  };
  "light.asset": {
    args: {
      entity: number | string;
      gain?: number;
      clear?: boolean;
      sun?: boolean;
    };
    ret: {added: number, count: number, suns: {name: string, yaw: number, pitch: number, color: number[], intensity: number}[]};
  };
  "light.beams": {
    args: {
      density?: number;
      aniso?: number;
      floor?: number;
      fall?: number;
      sun?: number;
      lamps?: number;
      most?: number;
      reach?: number;
      rows?: number;
      dust?: number;
      actors?: boolean;
      off?: boolean;
    };
    ret: {on: boolean, density?: number, aniso?: number, floor?: number, fall?: number, sun?: number, lamps?: number, most?: number, reach?: number, rows?: number, dust?: number, actors?: boolean};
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
      blob?: string;
      url?: string;
      rotate?: number;
      gain?: number;
      background?: number | false;
      off?: boolean;
    };
    ret: {source: object, size: [number, number] | null, rotate: number, gain: number, background: number | null} | null;
  };
  "light.list": {
    args: {};
    ret: {key: {yaw: number, pitch: number, color: number[], intensity: number} | null, more: Record<string, {yaw: number, pitch: number, color: number[], intensity: number}>, ambient: {sky: number[], ground: number[]}, env: {sky: number[], horizon: number[], ground: number[]}};
  };
  "light.many": {
    args: {
      lights?: {position: number[], end?: number[], color?: number[], intensity?: number, range?: number, radius?: number, cone?: number, soft?: number, target?: number[]}[];
      rings?: {center: number[], radius: number, count: number, phase?: number, color?: number[], intensity?: number, range?: number, size?: number, cone?: number, soft?: number, target?: number[]}[];
      clear?: boolean;
      off?: boolean;
    };
    ret: {count: number, added: number, bounds: number[][] | null, key: string | null};
  };
  "light.occluders": {
    args: {
      list: {entity: number | string, half: [number, number, number], center?: [number, number, number], bone?: string, strength?: number}[];
    };
    ret: {count: number, shown: number};
  };
  "light.probe": {
    args: {
      position?: [number, number, number];
      size?: number;
      bounces?: number;
      gain?: number;
      off?: boolean;
    };
    ret: {baked: boolean, position?: number[], size?: [number, number], bounces?: number, gain?: number, ms?: number};
  };
  "light.rig": {
    args: {
      name: string;
      yaw?: number;
    };
    ret: {key: object | null, more: Record<string, object>, ambient: object, env: object};
  };
  "light.rtao": {
    args: {
      on?: boolean;
      off?: boolean;
      reset?: boolean;
      rays?: number;
      settle?: number;
      reach?: number;
      far?: number;
      clamp?: number;
      light_gain?: number;
      sky_gain?: number;
      gi_gain?: number;
      probe?: number;
      history?: number;
      sharp?: number;
      many?: number;
      picks?: number;
      cells?: number;
      half?: boolean;
      lamps?: boolean;
      cache?: boolean;
      fine?: boolean;
      seen?: boolean;
      actors?: boolean;
      denoise?: boolean;
    };
    ret: {on: boolean, rays: number, settle: number, reach: number, far: number, clamp: number, light_gain: number, sky_gain: number, gi_gain: number, probe: number, history: number, sharp: number, many: number, half: boolean, lamps: boolean, actors: boolean, denoise: boolean, status: {supported: boolean, active: boolean, grid: number[], rays: number, frames: number, bytes: number, why: string}};
  };
  "light.rtgi": {
    args: {
      on?: boolean;
      off?: boolean;
      reset?: boolean;
      min?: [number, number, number];
      max?: [number, number, number];
      cell?: number | [number, number, number];
      rays?: number;
      per_frame?: number;
      blend?: number;
      gain?: number;
      sky_gain?: number;
      light_gain?: number;
      bounce?: number;
      settle?: number;
      catchup?: number;
      vis?: boolean;
      sky?: "auto" | "env" | "ambient";
    };
    ret: {on: boolean, min: number[] | null, max: number[] | null, cell: number[] | null, rays: number, per_frame: number, blend: number, gain: number, sky: string, sky_gain: number, light_gain: number, bounce: number, settle: number, catchup: number, vis: boolean, grid: {dims: number[], probes: number, min: number[], cell: number[]} | null, status: {supported: boolean, active: boolean, probes: number, instances: number, meshes: number, triangles: number, bytes: number, build_ms: number, frames: number, updated: number, clipped: number, why: string}};
  };
  "light.rtprobe": {
    args: {
      at?: [number, number, number];
      off?: boolean;
      size?: number;
      blend?: number;
      haze?: number;
      light_gain?: number;
      sky_gain?: number;
      gi_gain?: number;
      many?: number;
    };
    ret: {on: boolean, active: boolean, why: string};
  };
  "light.rtrefl": {
    args: {
      on?: boolean;
      off?: boolean;
      reset?: boolean;
      quality?: string;
      rough_lo?: number;
      rough_hi?: number;
      rays?: number;
      settle?: number;
      blend?: number;
      radius?: number;
      light_gain?: number;
      emit_gain?: number;
      sky_gain?: number;
      gi_gain?: number;
      probe?: number;
      other_rough?: number;
      many?: number;
      picks?: number;
      share?: number;
      crisp?: number;
      cells?: number;
      half?: boolean;
      denoise?: boolean;
      weave?: boolean;
      actors?: boolean;
      maps?: boolean;
      cache?: boolean;
      seen?: boolean;
      screen?: boolean;
      fine?: boolean;
      alone?: boolean;
      glass?: boolean;
      lamp_shadow?: boolean;
    };
    ret: {on: boolean, rough_lo: number, rough_hi: number, rays: number, settle: number, blend: number, radius: number, light_gain: number, emit_gain: number, sky_gain: number, gi_gain: number, probe: number, other_rough: number, many: number, share: number, cells: number, quality: string, half: boolean, denoise: boolean, weave: boolean, actors: boolean, screen: boolean, lamp_shadow: boolean, status: {supported: boolean, active: boolean, grid: number[], step: number, rays: number, frames: number, bytes: number, instances: number, triangles: number, build_ms: number, why: string}};
  };
  "light.rtshadow": {
    args: {
      on?: boolean;
      off?: boolean;
      reset?: boolean;
      quality?: string;
      spp?: number;
      many_spp?: number;
      picks?: number;
      settle_spp?: number;
      blend?: number;
      history?: number;
      filter?: number;
      cell?: number;
      slots?: number;
      candidates?: number;
      sun?: boolean;
      lamps?: boolean;
      many?: boolean;
      denoise?: boolean;
      unshadowed?: boolean;
      actors?: boolean;
      movers?: boolean;
      gloss?: boolean;
      fine?: boolean;
      half?: boolean;
    };
    ret: {on: boolean, quality: string, spp: number, many_spp: number, picks: number, settle_spp: number, blend: number, history: number, filter: number, cell: number, slots: number, candidates: number, sun: boolean, lamps: boolean, many: boolean, denoise: boolean, unshadowed: boolean, half: boolean, status: {supported: boolean, sun: boolean, lamps: boolean, many: string, lights: number, dims: number[], cell: number, entries: number, bytes: number, screen_bytes: number, res: number[], history: number, why: string}};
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
  "light.solve": {
    args: {
      min?: [number, number, number];
      max?: [number, number, number];
      cell?: number | [number, number, number];
      patch?: number;
      rays?: number;
      probe_rays?: number;
      bounces?: number;
      gain?: number;
      vis?: boolean;
      threads?: number;
      background?: "auto" | "thread" | "slices" | "off";
      shot_wait?: boolean;
      cache?: string;
      off?: boolean;
    };
    ret: {solved: boolean, same?: boolean, cached?: boolean, background?: {mode: string, shot_wait: boolean, frames: number, started: number, applied: number, pending: boolean, age: {n: number, mean: number, max: number}, lag_frames: {n: number, mean: number, max: number}, job_ms: {n: number, mean: number, max: number}, ages: number[]}, stale?: boolean, key?: string, dims?: number[], min?: number[], cell?: number[], probes?: number, patch?: number, patches?: number, taps?: number, links?: number, rays?: number, probe_rays?: number, misses?: number, vis?: boolean, bounces?: number, gain?: number, threads?: number, solves?: number, precompute?: {ms?: number, read_ms?: number, tree_ms: number, patch_ms?: number, link_ms?: number, probe_ms?: number}, cache?: {path: string, bytes?: number, error?: string}, solve?: {ms: number, direct_ms: number, bounce_ms: number, probe_ms: number, lamps: number, invalid: number, unfilled: number, mean: number[]}, was?: boolean};
  };
  "light.volume": {
    args: {
      min?: [number, number, number];
      max?: [number, number, number];
      cell?: number | [number, number, number];
      sky?: [number, number, number];
      calibrate?: boolean;
      size?: number;
      bounces?: number;
      range?: number;
      gain?: number;
      cache?: string;
      slice?: number;
      vis?: boolean;
      off?: boolean;
    };
    ret: {baked: boolean, done?: boolean, cached?: boolean, same?: boolean, dims?: number[], probes?: number, min?: number[], cell?: number[], bounces?: number, sky?: number[], scale?: number, mean?: number[], top?: number[], ms?: number, ms_per_probe?: number, cache?: {path?: string, bytes?: number, error?: string}, pass?: number, probe?: number, progress?: number};
  };
  "lipsync.attach": {
    args: {
      character: number | string;
      keys?: "asset" | [string, string, string, string, string];
      gain?: number;
    };
    ret: {keys: string[], gain: number, speaking: boolean, time: number | null, duration: number | null, weights: number[]} | null;
  };
  "lipsync.detach": {
    args: {
      character: number | string;
    };
    ret: null;
  };
  "lipsync.info": {
    args: {
      character: number | string;
    };
    ret: {keys: string[], gain: number, speaking: boolean, time: number | null, duration: number | null, weights: number[]} | null;
  };
  "lipsync.say": {
    args: {
      character: number | string;
      text?: string;
      rate?: number;
      path?: string;
      blob?: string;
      url?: string;
      fnv?: string;
    };
    ret: {keys: string[], gain: number, speaking: boolean, time: number | null, duration: number | null, weights: number[]} | null;
  };
  "lipsync.set": {
    args: {
      character: number | string;
      gain?: number;
      stop?: boolean;
    };
    ret: {keys: string[], gain: number, speaking: boolean, time: number | null, duration: number | null, weights: number[]} | null;
  };
  "look.load": {
    args: {
      name: string;
      text: string;
      style?: string;
      base?: string;
    };
    ret: {name: string, style: string, kinds: string[]};
  };
  "look.params": {
    args: {
      style?: string;
    };
    ret: {style: string, kinds: {kind: string, parent: string, doc: string}[], params: {name: string, type: string, default: number | number[], min: number, max: number, doc: string}[], styles: string[], default_style: string, presets: string[]};
  };
  "look.use": {
    args: {
      character: number | string;
      style?: string;
      preset?: string;
    };
    ret: {style: string, preset: string, fog?: Record<string, number | number[]>};
  };
  "marks.set": {
    args: {
      size?: number;
      texels?: number;
      fade?: [number, number, number, number];
      center?: [number, number] | null;
      wipe?: boolean;
      off?: boolean;
    };
    ret: {on: boolean, size?: number, texels?: number, fade?: [number, number, number, number], center?: [number, number] | null, texel?: number};
  };
  "marks.stamp": {
    args: {
      list: number[];
    };
    ret: {waiting: number, dropped: number};
  };
  "material.get": {
    args: {
      character: number | string;
      material?: string;
      params?: boolean;
    };
    ret: {style: string, preset: string, materials: Record<string, {kind: string, params: Record<string, number | number[]>}>};
  };
  "material.put": {
    args: {
      character: number | string;
      materials?: Record<string, object | null>;
    };
    ret: {character: number, id: string, materials: string[]};
  };
  "material.set": {
    args: {
      character: number | string;
      material?: string;
      kind?: string;
      set?: Record<string, number | number[]>;
      clear?: boolean;
    };
    ret: {materials: string[]};
  };
  "material.texture": {
    args: {
      character: number | string;
      material: string;
      map?: string;
      path?: string;
      blob?: string;
      url?: string;
      off?: boolean;
    };
    ret: {material: string, map: string, on: boolean, source?: object, size?: [number, number] | null, removed?: boolean};
  };
  "mimic.attach": {
    args: {
      character: number | string;
      bones: object[] | string;
      on?: boolean;
    };
    ret: {on: boolean, missing: string[], bones: {bone: string, source: string, ratio: number, bound: boolean, source_deg?: number}[]};
  };
  "mimic.detach": {
    args: {
      character: number | string;
    };
    ret: null;
  };
  "mimic.info": {
    args: {
      character: number | string;
    };
    ret: {on: boolean, missing: string[], bones: {bone: string, source: string, ratio: number, bound: boolean, source_deg?: number}[]};
  };
  "mimic.set": {
    args: {
      character: number | string;
      on?: boolean;
    };
    ret: {on: boolean, missing: string[], bones: {bone: string, source: string, ratio: number, bound: boolean, source_deg?: number}[]};
  };
  "mirror.clear": {
    args: {
      name?: string;
    };
    ret: {mirrors: number};
  };
  "mirror.list": {
    args: {};
    ret: {mirrors: Record<string, object>, active: string | null, rect: number[], lamps: boolean, bytes: number, draws: number, panels: number};
  };
  "mirror.set": {
    args: {
      name: string;
      center?: [number, number, number];
      normal?: [number, number, number];
      up?: [number, number, number];
      size?: [number, number];
      shape?: "rect" | "round" | "arch";
      tint?: [number, number, number];
      lod?: number;
      reach?: number;
      pixels?: number;
      every?: number;
      bend?: number;
      look?: [number, number, number];
      skip?: string[];
    };
    ret: {mirrors: number};
  };
  "model.info": {
    args: {
      character: number | string;
    };
    ret: {character: number, id: string, nodes: string[], parents: number[], order: number[], parts: {name: string, node: number, skin: number, verts: number, weighted: boolean}[], skins: {joints: number[]}[]};
  };
  "morph.set": {
    args: {
      character: number | string;
      name: string;
      weight: number;
    };
    ret: null;
  };
  "motion.get": {
    args: {
      character: number | string;
      find?: string[];
    };
    ret: {clip: number, time: number, speed: number, loop: boolean, paused: boolean, fade: {clip: number, time: number, speed: number, loop: boolean, left: number, total: number, hold: boolean} | null, found: ({clip: number, duration: number} | null)[]};
  };
  "motion.pause": {
    args: {
      character: number | string;
      paused?: boolean;
    };
    ret: {time: number};
  };
  "motion.play": {
    args: {
      character: number | string;
      clip: string;
      loop?: boolean;
      speed?: number;
      time?: number;
      fade?: number;
    };
    ret: {duration: number};
  };
  "motion.set": {
    args: {
      character: number | string;
      clip?: number;
      time?: number;
      speed?: number;
      loop?: boolean;
      paused?: boolean;
      fade?: {clip: number, time: number, speed: number, loop: boolean, left: number, total: number, hold: boolean} | null;
    };
    ret: null;
  };
  "motion.stop": {
    args: {
      character: number | string;
    };
    ret: null;
  };
  "mover.list": {
    args: {
      scenery?: number | string;
      time?: number;
      matrices?: boolean;
    };
    ret: {time: number, groups: {scenery: string, name: string, instances: number, spec: {}, at: {instance: number, position: [number, number, number], matrix?: number[][]}[]}[]};
  };
  "mover.remove": {
    args: {
      scenery: number | string;
      name?: string;
    };
    ret: {scenery: string, groups: string[]};
  };
  "mover.set": {
    args: {
      scenery: number | string;
      name: string;
      pick?: "all" | {proto: string | string[]} | {instances: number[]};
      each?: boolean;
      pivot?: [number, number, number];
      offset?: {position?: [number, number, number], rotation?: [number, number, number], scale?: number} | null;
      spin?: {axis?: [number, number, number], speed?: number, angle?: number} | null;
      bob?: {axis?: [number, number, number], height?: number, period?: number, tilt?: number, phase?: number} | null;
      swing?: {axis?: [number, number, number] | null, angle?: number, period?: number, wind?: number, phase?: number} | null;
      orbit?: {center?: [number, number, number], axis?: [number, number, number], speed?: number, angle?: number} | null;
      path?: {points?: [number, number, number][], speed?: number, closed?: boolean, face?: boolean, at?: number} | null;
      stagger?: number;
      start?: number;
      parent?: string | null;
      blend?: number;
    };
    ret: {scenery: string, name: string, instances: number, spec: {}, at: {instance: number, position: [number, number, number]}[]};
  };
  "object.digest": {
    args: {
      object?: number | string;
      blob?: string;
    };
    ret: {parts: number, vertices: number, triangles: number, digest: string};
  };
  "object.list": {
    args: {};
    ret: {object: number, id: string, name: string, position: [number, number, number], rotation: [number, number, number], scale: number, parent: string | null, bone: string | null}[];
  };
  "object.load": {
    args: {
      shape?: string;
      size?: [number, number, number];
      color?: number[];
      recipe?: [string, object][];
      path?: string;
      blob?: string;
      url?: string;
      fnv?: string;
      id?: string;
      position?: [number, number, number];
      rotation?: [number, number, number];
      yaw?: number;
      scale?: number;
      parent?: number | string | null;
      bone?: string;
    };
    ret: {object: number, id: string, bones: number, vertices: number, triangles: number, clips: string[], bounds: [number[], number[]], position: [number, number, number], rotation: [number, number, number], scale: number, parent: string | null, bone: string | null, notes?: string[]};
  };
  "object.set": {
    args: {
      object: number | string;
      position?: [number, number, number];
      rotation?: [number, number, number];
      yaw?: number;
      scale?: number;
      parent?: number | string | null;
      bone?: string;
      reset?: boolean;
    };
    ret: {entity: number, id: string, position: [number, number, number], rotation: [number, number, number], scale: number, parent: string | null, bone: string | null};
  };
  "object.unload": {
    args: {
      object: number | string;
    };
    ret: null;
  };
  "particle.clear": {
    args: {};
    ret: {cleared: number};
  };
  "particle.emit": {
    args: {
      list?: object[];
      kind?: string;
      at?: [number, number, number];
      count?: number;
      velocity?: [number, number, number];
      spread?: number;
      box?: [number, number, number];
      along?: number;
      floor?: [number, number, number];
      up?: [number, number, number];
      scale?: number;
      tint?: [number, number, number];
    };
    ret: {made: number, alive: number};
  };
  "particle.kind": {
    args: {
      id: string;
      shape?: "spark" | "smoke" | "chip" | "drop";
      life?: number | [number, number];
      size?: number | [number, number];
      grow?: number;
      stretch?: number;
      gravity?: number;
      drag?: number;
      wind?: number;
      rough?: number;
      bounce?: number;
      spin?: number;
      glow?: number;
      lit?: number;
      colors?: [number, number, number, number][];
    };
    ret: {id: string, kinds: number};
  };
  "plant.attach": {
    args: {
      character: number | string;
      limbs?: {upper: string, lower: string, end: string, on?: number, off?: number}[];
      probes?: string[];
      ground?: number;
      on?: number;
      off?: number;
      slide?: number;
      speed?: number;
      blend?: number;
      enabled?: boolean;
    };
    ret: {limbs: {upper: string, lower: string, end: string, on?: number, off?: number}[], probes?: string[], ground: number, on: number, off: number, slide: number, speed: number, blend: number, enabled: boolean, missing: string[], lift_mm: number, out: {end: string, bound: boolean, locked: boolean, weight: number, lowest_mm: number, moved_mm: number, off_mm: number, after_mm: number}[]} | null;
  };
  "plant.detach": {
    args: {
      character: number | string;
    };
    ret: null;
  };
  "plant.info": {
    args: {
      character: number | string;
    };
    ret: {limbs: {upper: string, lower: string, end: string, on?: number, off?: number}[], probes?: string[], ground: number, on: number, off: number, slide: number, speed: number, blend: number, enabled: boolean, missing: string[], lift_mm: number, out: {end: string, bound: boolean, locked: boolean, weight: number, lowest_mm: number, moved_mm: number, off_mm: number, after_mm: number}[]} | null;
  };
  "plant.set": {
    args: {
      character: number | string;
      enabled?: boolean;
      ground?: number;
      release?: boolean;
    };
    ret: {limbs: {upper: string, lower: string, end: string, on?: number, off?: number}[], probes?: string[], ground: number, on: number, off: number, slide: number, speed: number, blend: number, enabled: boolean, missing: string[], lift_mm: number, out: {end: string, bound: boolean, locked: boolean, weight: number, lowest_mm: number, moved_mm: number, off_mm: number, after_mm: number}[]} | null;
  };
  "player.attach": {
    args: {
      character: number | string;
      speeds?: [number, number];
      jump?: number;
      gravity?: number;
      air?: number;
      fly?: [number, number, number] | false;
      keys?: boolean;
      binds?: {rise?: string[], fall?: string[], press?: string[]};
      ride?: [number, number, number] | false;
      flight?: {accel?: number, max_alt?: number, max_range?: number, land_height?: number, lift?: number};
      clips?: {air?: string, fly?: string, hover?: string, jump?: string, land?: string, ride?: string, summon?: string};
    };
    ret: {mode: string, speed: number, velocity: number[], position: number[], yaw: number, intent: {move: number[], sprint: boolean, rise: number, jump: number, fly: number, press?: string[]}, speeds: number[], jump: number, gravity: number, air: number, fly: number[], keys: boolean, binds: {rise: string[], fall: string[], press: string[]}, pressed?: string[], clips: {air: string, fly: string, hover: string, jump?: string, land?: string, ride?: string, summon?: string}, airtime: number, walk: boolean, ride?: number[], flight?: {accel: number, max_alt: number, max_range: number, land_height: number, lift: number}, since?: number, prev?: string, hint?: string};
  };
  "player.detach": {
    args: {
      character: number | string;
    };
    ret: null;
  };
  "player.info": {
    args: {
      character: number | string;
    };
    ret: {mode: string, speed: number, velocity: number[], position: number[], yaw: number, intent: {move: number[], sprint: boolean, rise: number, jump: number, fly: number, press?: string[]}, speeds: number[], jump: number, gravity: number, air: number, fly: number[], keys: boolean, binds: {rise: string[], fall: string[], press: string[]}, pressed?: string[], clips: {air: string, fly: string, hover: string, jump?: string, land?: string, ride?: string, summon?: string}, airtime: number, walk: boolean, ride?: number[], flight?: {accel: number, max_alt: number, max_range: number, land_height: number, lift: number}, since?: number, prev?: string, hint?: string};
  };
  "player.input": {
    args: {
      character: number | string;
      move?: [number, number];
      sprint?: boolean;
      rise?: number;
      jump?: boolean | number;
      fly?: boolean | number;
      press?: string | string[];
    };
    ret: {character: number, intent: {move: number[], sprint: boolean, rise: number, jump: number, fly: number, press?: string[]}, mode: string};
  };
  "player.set": {
    args: {
      character: number | string;
      velocity?: [number, number, number];
      move?: [number, number];
      sprint?: boolean;
      rise?: number;
      jump?: number;
      fly?: number;
    };
    ret: {velocity: number[], move: number[], sprint: boolean, rise: number, jump: number, fly: number};
  };
  "port.list": {
    args: {
      character: number | string;
    };
    ret: {ports: Record<string, {bone?: string, at: [number, number, number], axis: [number, number, number], kind?: string, length?: number, radius?: number, up?: [number, number, number], skin?: boolean} & {now?: {at: [number, number, number], axis: [number, number, number]}, now_radius?: number}>};
  };
  "port.set": {
    args: {
      character: number | string;
      ports?: Record<string, {bone?: string, at: [number, number, number], axis: [number, number, number], kind?: string, length?: number, radius?: number, up?: [number, number, number], skin?: boolean} | null>;
      clear?: boolean;
    };
    ret: {count: number};
  };
  "pose.bone": {
    args: {
      character: number | string;
      bone: string;
      rotation: [number, number, number];
    };
    ret: {overrides: number};
  };
  "pose.clear": {
    args: {
      character: number | string;
    };
    ret: null;
  };
  "pose.export": {
    args: {
      character: number | string;
      path?: string;
      name?: string;
      relative?: string;
    };
    ret: {mode: string, bones: number, moves: number, bytes: number, text?: string};
  };
  "pose.list": {
    args: {
      character: number | string;
    };
    ret: {layers: Record<string, {name: string, mode: string, weight: number, bones: number, moves: number, root: boolean, ik: string[], missing: string[], warning: string}>};
  };
  "pose.load": {
    args: {
      character: number | string;
      path?: string;
      blob?: string;
      url?: string;
      fnv?: string;
      slot?: string;
      weight?: number;
    };
    ret: {layers: Record<string, {name: string, mode: string, weight: number, bones: number, moves: number, root: boolean, ik: string[], missing: string[], warning: string}>};
  };
  "pose.mix": {
    args: {
      character: number | string;
      weights: Record<string, number>;
    };
    ret: {layers: Record<string, {name: string, mode: string, weight: number, bones: number, moves: number, root: boolean, ik: string[], missing: string[], warning: string}>};
  };
  "pose.set": {
    args: {
      character: number | string;
      clip: string;
      time?: number;
    };
    ret: null;
  };
  "pose.unload": {
    args: {
      character: number | string;
      slot?: string;
    };
    ret: {layers: Record<string, {name: string, mode: string, weight: number, bones: number, moves: number, root: boolean, ik: string[], missing: string[], warning: string}>};
  };
  "press.at": {
    args: {
      name: string;
      x: number;
      y: number;
      radius?: number;
      depth?: number;
      toward?: string;
      shape?: string;
      hand?: string;
      roll?: number;
      follow?: boolean;
      fresh?: boolean;
      grab?: boolean;
      lift?: number;
      squeeze?: number;
      size?: [number, number];
    };
    ret: {hit: boolean, dragged?: boolean, grabbed?: boolean, pull?: number[], name?: string, entity?: string, hit_bone?: string, soft?: string, position?: number[], tip?: number[], fingers?: number, a?: number[], b?: number[], radius?: number, stick?: boolean, stamp?: boolean, depth?: number, character?: string, bone?: string};
  };
  "press.list": {
    args: {};
    ret: {presses: {name: string, a: number[], b: number[], radius: number, stick: boolean, character?: string, bone?: string, depth?: number, stamp?: boolean, world: number[][] | null}[]};
  };
  "press.remove": {
    args: {
      name?: string;
    };
    ret: {removed: number};
  };
  "press.set": {
    args: {
      name: string;
      a: [number, number, number];
      radius: number;
      b?: [number, number, number];
      stick?: boolean;
      character?: number | string;
      bone?: string;
    };
    ret: {a: number[], b: number[], radius: number, stick: boolean, character?: string, bone?: string, depth?: number, stamp?: boolean};
  };
  "reach.attach": {
    args: {
      character: number | string;
      name: string;
      limb: {upper: string, lower: string, end: string};
      port: string | {bone?: string, at: [number, number, number], axis: [number, number, number], kind?: string, length?: number, radius?: number, up?: [number, number, number], skin?: boolean};
      to?: string | {bone?: string, at: [number, number, number], axis: [number, number, number], kind?: string, length?: number, radius?: number, up?: [number, number, number], skin?: boolean};
      target?: number | string;
      depth?: number;
      roll?: number;
      shift?: [number, number];
      grip?: number;
      aim?: boolean;
      surface?: boolean;
      wrap?: boolean;
      weight?: number;
      fade?: number;
    };
    ret: Record<string, {limb: {upper: string, lower: string, end: string}, port: string | {}, to: string | {}, target?: string, depth: number, roll: number, shift: number[], grip: number, aim: boolean, surface: boolean, wrap: boolean, weight: number, fade: number, w: number, missing: string[], reached: boolean, why?: string, out: {off_mm: number, angle_deg: number}}> | null;
  };
  "reach.detach": {
    args: {
      character: number | string;
      name?: string;
    };
    ret: null;
  };
  "reach.info": {
    args: {
      character: number | string;
    };
    ret: Record<string, {limb: {upper: string, lower: string, end: string}, port: string | {}, to: string | {}, target?: string, depth: number, roll: number, shift: number[], grip: number, aim: boolean, surface: boolean, wrap: boolean, weight: number, fade: number, w: number, missing: string[], reached: boolean, why?: string, out: {off_mm: number, angle_deg: number}}> | null;
  };
  "reach.set": {
    args: {
      character: number | string;
      name: string;
      limb?: {upper: string, lower: string, end: string};
      port?: string | {bone?: string, at: [number, number, number], axis: [number, number, number], kind?: string, length?: number, radius?: number, up?: [number, number, number], skin?: boolean};
      to?: string | {bone?: string, at: [number, number, number], axis: [number, number, number], kind?: string, length?: number, radius?: number, up?: [number, number, number], skin?: boolean};
      target?: number | string | null;
      depth?: number;
      roll?: number;
      shift?: [number, number];
      grip?: number;
      aim?: boolean;
      surface?: boolean;
      wrap?: boolean;
      weight?: number;
      fade?: number;
    };
    ret: Record<string, {limb: {upper: string, lower: string, end: string}, port: string | {}, to: string | {}, target?: string, depth: number, roll: number, shift: number[], grip: number, aim: boolean, surface: boolean, wrap: boolean, weight: number, fade: number, w: number, missing: string[], reached: boolean, why?: string, out: {off_mm: number, angle_deg: number}}> | null;
  };
  "record.bisect": {
    args: {
      where: [string, string, unknown?, number?][];
      entity?: string;
      replay?: boolean | string | {};
      steps?: number;
      every?: number;
      views?: string[];
      view_args?: {};
    };
    ret: {found: boolean, steps: number, checked: number, unmatched: number, first_fail?: {step: number, index: number, entity: string, cond: unknown, actual: unknown, last_ok_step?: number, commands: [number, string][]}, note?: string};
  };
  "record.play": {
    args: {
      recording?: {};
      path?: string;
      upto?: number;
      report?: boolean;
    };
    ret: {ok: boolean, items: number, frames: number, digest: string, expected: string, first_mismatch?: {}, errors: {}[], verified: boolean, migrated: string[]};
  };
  "record.start": {
    args: {
      digest_every?: number;
    };
    ret: {recording: boolean};
  };
  "record.stop": {
    args: {
      path?: string;
      brief?: boolean;
    };
    ret: {recording?: {}, steps: number, frames: number, digest: string};
  };
  "render.bench": {
    args: {
      frames?: number;
      size?: [number, number];
    };
    ret: {frames: number, frame_ms: number, render_ms: number, triangles: number, pending: number, adapter: string};
  };
  "render.cut": {
    args: {};
    ret: {cut: number};
  };
  "render.finish": {
    args: {};
    ret: null;
  };
  "render.set": {
    args: {
      outline?: number;
      ground?: boolean;
      bundles?: boolean;
      upload_bytes?: number;
      ao?: boolean;
      lod?: boolean;
      background?: [number, number, number] | [[number, number, number], [number, number, number]] | null;
      reflect?: number;
      reflect_long?: boolean;
      rt_lod_share?: number;
      rt_lod?: number;
      reflect_half?: boolean;
      dof?: number;
      focus?: number;
      motion?: number;
      motion_far?: number;
      shutter?: number;
      motion_max?: number;
      motion_hold?: {ids: (number | string)[], max?: number} | null;
      exposure?: number;
      adapt?: number;
      exposure_range?: [number, number];
      local?: [number, number];
      reflect_sky?: number;
      leaf?: [number, number, number];
      shadow_hold?: number;
      cull?: boolean;
      lod_px?: number;
      temporal?: {on?: boolean, scale?: number, sharpen?: number, mode?: "own" | "dlss", quality?: "quality" | "balanced" | "performance" | "ultra" | "dlaa", preset?: string, rr?: "auto" | "on" | "off"};
    };
    ret: {outline: number, ground: boolean, bundles: boolean, upload_bytes: number, ao: boolean, lod: boolean, background: [[number, number, number], [number, number, number]] | null, reflect: number, reflect_long: boolean, reflect_half: boolean, rt_lod: number, dof: number, focus: number, motion: number, motion_far: number, shutter: number, motion_max: number, exposure: number, adapt: number, exposure_range: [number, number], local: [number, number], reflect_sky: number, leaf: [number, number, number], shadow_hold: number, cull: boolean, lod_px: number, temporal: {on: boolean, scale: number, sharpen: number, mode?: string, quality?: string, preset?: string, rr?: string}};
  };
  "render.shot": {
    args: {
      path: string;
      size?: [number, number];
      samples?: number;
      aperture?: number;
      focus?: number;
      warm?: number;
      live?: boolean;
      memory?: boolean;
    };
    ret: {path: string, width: number, height: number, bytes: number, triangles: number, ms: number, samples?: number, warm?: number, memory?: {used_mb: number, reserved_mb: number, blocks: number, top: [string, number, number][]}, events?: {type: string}[]};
  };
  "render.textures": {
    args: {
      limit?: number;
      compress?: boolean;
      cache?: string | false;
      stream?: boolean;
      budget?: number;
    };
    ret: {limit: number, compress: boolean, cache?: string, stream?: boolean, budget?: number};
  };
  "render.trace": {
    args: {
      path: string;
      size?: [number, number];
      spp?: number;
      bounces?: number;
      thin?: number;
      skip?: string[];
      denoise?: boolean | number;
      threads?: number;
      seed?: number;
      flat?: Record<string, [number, number, number]>;
      albedo?: boolean;
    };
    ret: {path: string, width: number, height: number, bytes: number, spp: number, bounces: number, threads: number, instances: number, triangles: number, build_ms: number, ms: number, mean: number[], exposure: number, albedo?: string};
  };
  "rigid.attach": {
    args: {
      object: number | string;
      shape?: string;
      kind?: string;
      mass?: number;
      friction?: number;
      bounce?: number;
      gravity?: number;
      linear?: [number, number, number];
      angular?: [number, number, number];
      node?: string;
    };
    ret: {object: string};
  };
  "rigid.detach": {
    args: {
      object: number | string;
    };
    ret: null;
  };
  "rigid.info": {
    args: {};
    ret: {on: boolean, gravity: number[], ground: number | null, scenery: boolean, colliders: number, bodies: {object: string, node: string, kinematic: boolean, asleep: boolean, mass: number, position: number[]}[]};
  };
  "rigid.push": {
    args: {
      object: number | string;
      impulse?: [number, number, number];
      at?: [number, number, number];
      torque?: [number, number, number];
      node?: string;
    };
    ret: {object: string, velocity: number[]};
  };
  "rigid.reset": {
    args: {
      object?: number | string;
    };
    ret: null;
  };
  "rigid.set": {
    args: {
      on?: boolean;
      gravity?: [number, number, number];
      ground?: number | false;
      scenery?: boolean;
    };
    ret: {on: boolean, gravity: number[], ground: number | null, scenery: boolean, colliders: number, bodies: {object: string, node: string, kinematic: boolean, asleep: boolean, mass: number, position: number[]}[]};
  };
  "rigik.attach": {
    args: {
      character: number | string;
      chains?: string;
      mode?: string;
    };
    ret: {mode: string, chains: {handle: string, solved: boolean, gap_mm: number, loops: number}[], missing: string[]} | null;
  };
  "rigik.detach": {
    args: {
      character: number | string;
    };
    ret: null;
  };
  "rigik.info": {
    args: {
      character: number | string;
    };
    ret: {mode: string, chains: {handle: string, solved: boolean, gap_mm: number, loops: number}[], missing: string[]} | null;
  };
  "rigik.set": {
    args: {
      character: number | string;
      mode?: string;
    };
    ret: {mode: string, chains: {handle: string, solved: boolean, gap_mm: number, loops: number}[], missing: string[]} | null;
  };
  "rope.body": {
    args: {
      id: string;
      at?: number[];
      mass?: number;
      radius?: number;
      gravity?: number;
      drag?: number;
      velocity?: number[];
      push?: number[];
      remove?: boolean;
    };
    ret: {id: string, at: number[], velocity: number[], mass: number, radius: number, gravity: number, drag: number, removed?: boolean};
  };
  "rope.cut": {
    args: {
      rope?: string;
      link?: number;
      from?: number[];
      to?: number[];
      radius?: number;
    };
    ret: {cut: {rope: string, link: number, pieces: (string | null)[]}[]};
  };
  "rope.get": {
    args: {
      dims?: number;
    };
    ret: {bodies: {[id: string]: {id: string, at: number[], velocity: number[], mass: number, radius: number, gravity: number, drag: number}}, ropes: {[id: string]: {a: string | null, b: string | null, links: number, length: number, stretch: number, points: number[]}}, options: {gravity: number[], substeps: number, iterations: number, damping: number}, time: number, step: number};
  };
  "rope.remove": {
    args: {
      rope?: string;
      body?: string;
      all?: boolean;
    };
    ret: {removed: number};
  };
  "rope.set": {
    args: {
      gravity?: number[];
      substeps?: number;
      iterations?: number;
      damping?: number;
    };
    ret: {gravity: number[], substeps: number, iterations: number, damping: number};
  };
  "rope.tie": {
    args: {
      id: string;
      a: string | number[];
      b: string | number[];
      length?: number;
      links?: number;
      node_mass?: number;
      compliance?: number;
    };
    ret: {id: string, a: string | null, b: string | null, links: number, length: number, stretch: number, points: number[]};
  };
  "save.delete": {
    args: {
      name: string;
    };
    ret: {name: string, deleted: boolean};
  };
  "save.dir": {
    args: {
      path?: string;
    };
    ret: {dir: string, web: boolean};
  };
  "save.export": {
    args: {};
    ret: {saves: Record<string, string>};
  };
  "save.import": {
    args: {
      saves: Record<string, string>;
      replace?: boolean;
    };
    ret: {written: number};
  };
  "save.list": {
    args: {};
    ret: {name: string, bytes: number}[];
  };
  "save.read": {
    args: {
      name: string;
    };
    ret: {name: string, text: string | null, json: any, bytes: number};
  };
  "save.write": {
    args: {
      name: string;
      text?: string;
      json?: any;
    };
    ret: {name: string, bytes: number, fnv: string};
  };
  "scenery.blobs": {
    args: {
      prefix?: string;
    };
    ret: {loaded: {entity: number, id: string, blob: string, pending: boolean}[], blobs: {blob: string, key: string, model: boolean, used: boolean}[]};
  };
  "scenery.digest": {
    args: {
      scenery?: number | string;
      blob?: string;
    };
    ret: {protos: number, instances: number, meshes: number, vertices: number, triangles: number, digest: string};
  };
  "scenery.forget": {
    args: {
      blobs?: string[];
      unused?: boolean;
      over?: number;
    };
    ret: {forgot: string[], in_use: string[]} | {before_bytes: number, bytes: number};
  };
  "scenery.lib": {
    args: {
      trim?: boolean;
      has?: {textures?: string[], meshes?: string[]};
      prefix?: string;
    };
    ret: {meshes: number, mesh_bytes: number, textures: number, texture_bytes: number, has?: {textures: boolean[], meshes: boolean[]}};
  };
  "scenery.list": {
    args: {};
    ret: {scenery: number, id: string, name: string, protos: number, instances: number, triangles: number, bounds: [number[], number[]]}[];
  };
  "scenery.load": {
    args: {
      path?: string;
      blob?: string;
      url?: string;
      position?: [number, number, number];
      rotation?: [number, number, number];
      yaw?: number;
      scale?: number | [number, number, number];
      instances?: {position?: number[], rotation?: number[], yaw?: number, scale?: number | number[], color?: number[]}[];
      lod?: boolean | "own";
      lod_tris?: number;
      lod_err?: number;
      cutout?: boolean | number;
      demo?: number | string;
      id?: string;
      replace?: number | string;
      fnv?: string;
      cache?: string;
    };
    ret: {scenery: number, id: string, protos: number, instances: number, meshes: number, vertices: number, mesh_bytes: number, triangles: number, bounds: [number[], number[]], notes?: string[], lod?: {proto: string, triangles: number[], deviation_mm: number[]}[], lod_ms?: number, lod_from_disk?: number, lod_computed?: number, lod_cap?: {proto: string, from: number, to: number, deviation_mm: number}[]};
  };
  "scenery.share": {
    args: {
      name?: string;
      path?: string;
      blob?: string;
      clear?: boolean;
    };
    ret: {name: string | null, had?: boolean, cleared?: number};
  };
  "scenery.textures": {
    args: {
      scenery: number | string;
    };
    ret: {materials: {name: string, texture: {name: string, mips: [number, number][]} | null, maps: [string, {name: string, mips: [number, number][]}][]}[]};
  };
  "scenery.unload": {
    args: {
      scenery: number | string;
    };
    ret: null;
  };
  "script.cost": {
    args: {
      on?: boolean;
    };
    ret: {on: boolean, calls: Record<string, [number, number, number, number]>};
  };
  "script.errors": {
    args: {};
    ret: {systems: Record<string, {count: number, last: string}>};
  };
  "script.get": {
    args: {
      component: string;
      entity?: string;
      all?: boolean;
      text?: boolean;
    };
    ret: {state: Record<string, unknown> | null, scratch: unknown, keep: unknown, all?: Record<string, Record<string, unknown>>, state_text?: string | null};
  };
  "script.set": {
    args: {
      component: string;
      entity?: string;
      set?: {} | null;
      num?: {};
      scratch?: unknown;
      keep?: unknown;
    };
    ret: null;
  };
  "sky.set": {
    args: {
      gain?: number;
      haze?: number;
      ozone?: number;
      ground?: number;
      cover?: number;
      base?: number;
      thick?: number;
      size?: number;
      density?: number;
      fray?: number;
      veil?: number;
      shade?: number;
      seed?: number;
      sun?: [number, number] | false;
      wind?: [number, number];
      color?: [number, number, number];
      width?: number;
      env?: boolean;
      off?: boolean;
    };
    ret: {on: boolean, gain?: number, haze?: number, ozone?: number, ground?: number, cover?: number, base?: number, thick?: number, size?: number, density?: number, fray?: number, veil?: number, shade?: number, seed?: number, wind?: number[], color?: number[], width?: number, env?: boolean, sun?: number[], light?: number[]};
  };
  "sliders.attach": {
    args: {
      character: number | string;
      rig: {path?: string, blob?: string, url?: string, fnv?: string};
      catalog?: {path?: string, blob?: string, url?: string, fnv?: string};
      clamp?: boolean;
    };
    ret: {profile: string, sliders: number, shape_bones: number, written: number, missing: string[], set: number, catalog: boolean, warnings: number};
  };
  "sliders.detach": {
    args: {
      character: number | string;
    };
    ret: null;
  };
  "sliders.format": {
    args: {
      catalog_kind?: string;
      rig_kind?: string;
      pose_kind?: string;
      preset_kind?: string;
      unlock_extrapolate?: string;
      length_units?: [string, number][];
      legacy_no_rot?: {contains?: string[], prefix?: string, suffix?: string}[];
    };
    ret: {catalog_kind: string, rig_kind: string, pose_kind: string, preset_kind: string, unlock_extrapolate: string, length_units: [string, number][], legacy_no_rot: {contains: string[], prefix: string, suffix: string}[]};
  };
  "sliders.info": {
    args: {
      character: number | string;
      list?: boolean;
    };
    ret: {profile: string, sliders: number, shape_bones: number, written: number, missing: string[], values: Record<string, number>, ids?: string[]};
  };
  "sliders.reset": {
    args: {
      character: number | string;
    };
    ret: {set: number, written: number};
  };
  "sliders.set": {
    args: {
      character: number | string;
      values: Record<string, number>;
    };
    ret: {set: number, written: number};
  };
  "smoke.kind": {
    args: {
      name: string;
      code?: string;
      off?: boolean;
    };
    ret: {count: number, max: number, kinds: string[], bodies: Record<string, object>};
  };
  "smoke.set": {
    args: {
      id?: string;
      kind?: string;
      center?: [number, number, number];
      size?: [number, number, number];
      turn?: [number, number, number];
      density?: number;
      tint?: [number, number, number];
      glow?: [number, number, number];
      aniso?: number;
      steps?: number;
      shadow?: number;
      sun?: number;
      fill?: number;
      args?: number[];
      off?: boolean;
    };
    ret: object;
  };
  "solid.attach": {
    args: {
      character: number | string;
      bones?: string[];
      skip?: string[];
      scale?: number;
      stiff?: number;
      enabled?: boolean;
    };
    ret: {scale: number, stiff: number, bones?: string[], skip?: string[], enabled: boolean, missing: string[], caps: {bone: string, a: number[], b: number[], radius: number}[]} | null;
  };
  "solid.detach": {
    args: {
      character: number | string;
    };
    ret: null;
  };
  "solid.info": {
    args: {
      character: number | string;
    };
    ret: {scale: number, stiff: number, bones?: string[], skip?: string[], enabled: boolean, missing: string[], caps: {bone: string, a: number[], b: number[], radius: number}[]} | null;
  };
  "stats.budget": {
    args: {
      text?: string;
      path?: string;
      clear?: boolean;
    };
    ret: {rows: number, source: string, budget: [string, string, unknown, string][]};
  };
  "stats.check": {
    args: {
      text?: string;
      path?: string;
      extra?: {};
      strict?: boolean;
      report?: boolean;
    };
    ret: {ok: boolean, checked: number, passed: number, failed: {entity: string, cond: [string, string, unknown], actual: unknown, note: string, over?: number}[], unmeasured: string[], source: string, step: number};
  };
  "stats.get": {
    args: {
      systems?: boolean;
      alloc?: boolean;
    };
    ret: {step: number, frames: number, cpu: {step: {last_ms: number, avg_ms: number}, render: {}, phases: Record<string, {}>, slowest?: {}[], systems?: {}}, gpu: {timed: boolean, why?: string, passes?: Record<string, {last_ms: number, avg_ms: number}>, total?: {}}, draw: {}, memory: {}, vram: {}, download: {}};
  };
  "stats.reset": {
    args: {};
    ret: {reset: boolean};
  };
  "stats.slow": {
    args: {
      top?: number;
      by?: string;
    };
    ret: {by: string, step: number, cpu_step_ms: number, rows: {name: string, kind: string, ms: number, share: number}[], unaccounted_ms: number, verdict: string, gpu?: string};
  };
  "stats.stream": {
    args: {};
    ret: {on: boolean, budget_bytes: number, resident_bytes: number, full_bytes: number, saved_bytes: number, textures: number, coarser: number, last_frame: {up: number, down: number, bytes: number, shift: number}, since_start: {up: number, down: number, bytes: number}};
  };
  "style.check": {
    args: {
      name?: string;
      dir?: string;
      files?: Record<string, string>;
    };
    ret: {ok: boolean, style?: object, checked?: string, error?: string};
  };
  "style.list": {
    args: {};
    ret: {styles: {name: string, builtin: boolean, doc: string, output: string, textures: string[], images: string[], shared: Record<string, {value: number | number[], default: number | number[], min: number, max: number, doc: string}>, dir: string | null, interface: number, params: number, entries: string[], outline: string, wgsl_lines: number, gpu: {state: string, error: string, pipelines: number, build_ms: number}, presets: string[]}[], default: string, interface: number, library: string[]};
  };
  "style.load": {
    args: {
      name: string;
      dir?: string;
      files?: Record<string, string>;
    };
    ret: {name: string, interface: number, params: number, entries: string[], outline: string, wgsl_lines: number};
  };
  "style.reload": {
    args: {
      name: string;
    };
    ret: {name: string, interface: number, params: number, entries: string[], outline: string, wgsl_lines: number};
  };
  "style.set": {
    args: {
      name: string;
      set?: Record<string, number | [number, number, number]>;
      reset?: boolean;
    };
    ret: {name: string, shared: Record<string, {value: number | number[], default: number | number[], min: number, max: number, doc: string}>};
  };
  "text.info": {
    args: {
      name?: string;
      size?: [number, number];
    };
    ret: {size: [number, number], texts: {}[]};
  };
  "text.list": {
    args: {};
    ret: {texts: {name: string, text: string, at: number[], face: string, attach?: {entity: string, bone: string}}[]};
  };
  "text.remove": {
    args: {
      name: string;
    };
    ret: {removed: string[]};
  };
  "text.set": {
    args: {
      name: string;
      text?: string;
      at?: [number, number, number];
      attach?: {entity: string, bone?: string} | string | false;
      face?: string;
      rotation?: [number, number, number];
      yaw?: number;
      size?: number;
      min_px?: number;
      max_px?: number;
      width?: number;
      align?: string | number;
      anchor?: [number, number];
      color?: number[];
      outline?: number;
      outline_color?: number[];
      glow?: number;
      glow_color?: number[];
      panel?: {color?: number[], border?: number, border_color?: number[], pad?: number, radius?: number, double?: boolean} | false;
      lit?: boolean;
      depth?: boolean;
      visible?: boolean;
      reveal?: {entity?: string, near?: number, far?: number, rise?: number} | false;
      bob?: [number, number];
    };
    ret: {name: string, text: string, at: number[], attach?: {entity: string, bone?: string}, face: string, rotation: number[], size: number, min_px: number, max_px: number, width: number, align: number, anchor: number[], color: number[], outline: number, outline_color: number[], glow: number, glow_color: number[], panel?: {color: number[], border: number, border_color: number[], pad: number, radius: number, double: boolean}, lit: boolean, depth: boolean, visible: boolean, reveal?: {entity: string, near: number, far: number, rise: number}, bob: number[], lines: number, block: [number, number], missing: string[], hint?: string};
  };
  "time.fixed": {
    args: {
      dt?: number;
      hz?: number;
    };
    ret: {dt: number, hz: number};
  };
  "time.step": {
    args: {
      dt?: number;
      n?: number;
    };
    ret: {step: number, time: number};
  };
  "tissue.attach": {
    args: {
      character: number | string;
      path?: string;
      blob?: string;
      bone?: string;
      bones?: string[] | Record<string, string>;
      limbs?: Record<string, string>;
      on?: boolean;
      gravity?: [number, number, number];
      sway?: number;
      jump?: number;
      proxy_stiff?: number;
      ground?: number | false;
      substeps?: number;
      damping?: number;
      viscosity?: number;
      contact_stiff?: number;
      tier?: string | string[];
      soft?: string | string[];
      fade?: number;
      sleep?: number;
    };
    ret: any;
  };
  "tissue.detach": {
    args: {
      character: number | string;
    };
    ret: null;
  };
  "tissue.info": {
    args: {
      character: number | string;
    };
    ret: any;
  };
  "tissue.reset": {
    args: {
      character: number | string;
    };
    ret: null;
  };
  "tissue.set": {
    args: {
      character: number | string;
      on?: boolean;
      gravity?: [number, number, number];
      sway?: number;
      jump?: number;
      proxy_stiff?: number;
      ground?: number | false;
      substeps?: number;
      damping?: number;
      viscosity?: number;
      contact_stiff?: number;
      tier?: string | string[];
      soft?: string | string[];
      fade?: number;
      sleep?: number;
    };
    ret: any;
  };
  "tissue.threads": {
    args: {
      workers?: number;
    };
    ret: {workers: number, threads: number, cores: number};
  };
  "twist.attach": {
    args: {
      character: number | string;
      pairs: object[] | string;
      on?: boolean;
    };
    ret: {on: boolean, missing: string[], pairs: {bend: string, twist: string, axis: number[], tip?: string, tip_keep?: number, bound: boolean, twist_deg?: number, moved_deg?: number, swing_deg?: number, tip_moved_deg?: number}[]};
  };
  "twist.detach": {
    args: {
      character: number | string;
    };
    ret: null;
  };
  "twist.info": {
    args: {
      character: number | string;
    };
    ret: {on: boolean, missing: string[], pairs: {bend: string, twist: string, axis: number[], tip?: string, tip_keep?: number, bound: boolean, twist_deg?: number, moved_deg?: number, swing_deg?: number, tip_moved_deg?: number}[]};
  };
  "twist.set": {
    args: {
      character: number | string;
      on?: boolean;
    };
    ret: {on: boolean, missing: string[], pairs: {bend: string, twist: string, axis: number[], tip?: string, tip_keep?: number, bound: boolean, twist_deg?: number, moved_deg?: number, swing_deg?: number, tip_moved_deg?: number}[]};
  };
  "ui.at": {
    args: {
      x: number;
      y: number;
    };
    ret: {id: string | null, button: string | null};
  };
  "ui.click": {
    args: {
      id: string;
    };
    ret: {id: string, at: [number, number], clicked: string | null};
  };
  "ui.focus": {
    args: {
      id?: string;
    };
    ret: {focus: string | null, caret: [number, number, number, number] | null};
  };
  "ui.font": {
    args: {
      fonts: {path?: string, blob?: string, url?: string, fnv?: string}[];
    };
    ret: {fonts: {path?: string, blob?: string, fnv: string, bytes: number}[]};
  };
  "ui.get": {
    args: {
      id?: string;
    };
    ret: {size: [number, number], scale: number, height: number, fonts: number, elements: {id: string, kind: string, rect: [number, number, number, number], parent?: string, text?: string, missing?: string, enabled?: boolean, hover?: boolean, pressed?: boolean, focused?: boolean, caret?: number, dragging?: boolean, scroll?: [number, number], shown?: [number, number, number, number], offscreen?: boolean}[], hidden: string[], focus: string | null, caret: [number, number, number, number] | null};
  };
  "ui.load": {
    args: {
      text: string;
      keep?: boolean;
    };
    ret: {loaded: number, elements: number};
  };
  "ui.remove": {
    args: {
      id: string;
    };
    ret: {removed: string[]};
  };
  "ui.set": {
    args: {
      id: string;
      kind?: "box" | "text" | "image" | "button" | "list" | "input";
      parent?: string;
      anchor?: [number, number];
      pos?: [number, number];
      size?: [number, number];
      order?: number;
      visible?: boolean;
      enabled?: boolean;
      drag?: boolean;
      color?: [number, number, number, number];
      radius?: number;
      gradient?: [number, number, number, number];
      gradient_angle?: number;
      shadow?: [number, number, number, number];
      shadow_color?: [number, number, number, number];
      scale?: number;
      rotate?: number;
      opacity?: number;
      border?: number;
      border_color?: [number, number, number, number];
      pad?: number;
      text?: string;
      font_size?: number;
      text_color?: [number, number, number, number];
      align?: "left" | "center" | "right";
      image?: {path?: string, blob?: string, url?: string, fnv?: string};
      slice?: [number, number, number, number];
      dir?: "column" | "row";
      gap?: number;
    };
    ret: {id: string, created: boolean};
  };
  "ui.view": {
    args: {
      height?: number;
    };
    ret: {height: number, size: [number, number], scale: number};
  };
  "walk.attach": {
    args: {
      character: number | string;
      clips: {idle: string, gaits: string[]};
      feet?: [string, string];
      speeds?: Record<string, number>;
      turn?: number;
      accel?: number;
      stepping?: boolean;
      route?: boolean;
    };
    ret: {idle: string, gaits: {clip: string, speed: number, natural?: number, period: number, lead: number}[], turn: number, accel: number, stepping: boolean, route: boolean, speed: number, phase: number, stride: number, turning: number | null, moving: boolean, goal: {target: number[], speed: number, left: number, route: boolean, routing: boolean, path: number[][]} | null, position: number[], yaw: number};
  };
  "walk.detach": {
    args: {
      character: number | string;
    };
    ret: null;
  };
  "walk.info": {
    args: {
      character: number | string;
    };
    ret: {idle: string, gaits: {clip: string, speed: number, natural?: number, period: number, lead: number}[], turn: number, accel: number, stepping: boolean, route: boolean, speed: number, phase: number, stride: number, turning: number | null, moving: boolean, goal: {target: number[], speed: number, left: number, route: boolean, routing: boolean, path: number[][]} | null, position: number[], yaw: number};
  };
  "walk.route": {
    args: {
      from: [number, number] | [number, number, number];
      to: [number, number] | [number, number, number];
      weight?: number;
      limit?: number;
    };
    ret: {found: boolean, path: number[][], length: number, gap: number, spent: number, frames: number, expanded: number, far: boolean, ms: number, ms_max: number, bytes: number, weight: number, limit: number};
  };
  "walk.stop": {
    args: {
      character: number | string;
    };
    ret: {idle: string, gaits: {clip: string, speed: number, natural?: number, period: number, lead: number}[], turn: number, accel: number, stepping: boolean, route: boolean, speed: number, phase: number, stride: number, turning: number | null, moving: boolean, goal: {target: number[], speed: number, left: number, route: boolean, routing: boolean, path: number[][]} | null, position: number[], yaw: number};
  };
  "walk.to": {
    args: {
      character: number | string;
      target: [number, number] | [number, number, number];
      speed?: number | string;
      route?: boolean;
    };
    ret: {idle: string, gaits: {clip: string, speed: number, natural?: number, period: number, lead: number}[], turn: number, accel: number, stepping: boolean, route: boolean, speed: number, phase: number, stride: number, turning: number | null, moving: boolean, goal: {target: number[], speed: number, left: number, route: boolean, routing: boolean, path: number[][]} | null, position: number[], yaw: number};
  };
  "water.ripple": {
    args: {
      pace?: number;
      fine?: number;
      off?: boolean;
    };
    ret: {on: boolean, pace?: number, fine?: number};
  };
  "water.tide": {
    args: {
      wind?: number;
      toward?: number;
      fetch?: number;
      height?: number;
      swell?: number;
      swell_long?: number;
      swell_toward?: number;
      chop?: number;
      size?: number;
      foam?: number;
      pace?: number;
      seed?: number;
      off?: boolean;
    };
    ret: {on: boolean, wind?: number, toward?: number, fetch?: number, height?: number, swell?: number, swell_long?: number, swell_toward?: number, chop?: number, size?: number, foam?: number, pace?: number, seed?: number};
  };
  "wind.set": {
    args: {
      velocity?: [number, number, number];
      gust?: number;
      off?: boolean;
    };
    ret: {velocity: [number, number, number], gust: number, speed: number};
  };
  "window.get": {
    args: {};
    ret: {title: string, size: [number, number], scale: number, fullscreen: boolean, cursor: "normal" | "hidden" | "locked", focused: boolean, visible: boolean};
  };
  "window.set": {
    args: {
      title?: string;
      size?: [number, number];
      fullscreen?: boolean;
      cursor?: "normal" | "hidden" | "locked";
    };
    ret: {title: string, size: [number, number], scale: number, fullscreen: boolean, cursor: "normal" | "hidden" | "locked", focused: boolean, visible: boolean};
  };
  "worker.poll": {
    args: {
      pool: string;
    };
    ret: {done: {id: string, ok?: unknown, err?: {code: string, msg: string}, built: {blob: string, key: string}[]}[], pending: number};
  };
  "worker.send": {
    args: {
      pool: string;
      command: string;
      args?: unknown;
      id?: string;
    };
    ret: {id: string, pending: number};
  };
  "worker.start": {
    args: {
      pool: string;
      entry: string;
      count?: number;
    };
    ret: {pool: string, count: number};
  };
  "worker.stop": {
    args: {
      pool: string;
    };
    ret: null;
  };
  "world.blame": {
    args: {
      entity?: string;
      path?: string;
      limit?: number;
    };
    ret: {total: number, entries: {step: number, by: string, key: string, before: unknown, after: unknown}[], truncated: boolean};
  };
  "world.check": {
    args: {};
    ret: {ok: boolean, checked: number, problems: string[]};
  };
  "world.diff": {
    args: {
      a: string;
      b?: string;
      limit?: number;
    };
    ret: {same: boolean, changed: number, added: number, removed: number, lines: string[], truncated: boolean};
  };
  "world.digest": {
    args: {};
    ret: {digest: string, exact: string, parts: Record<string, string>, step: number};
  };
  "world.drop": {
    args: {
      name: string;
    };
    ret: {worlds: string[]};
  };
  "world.expect": {
    args: {
      entity: string;
      where: [string, string, unknown?, number?][];
      views?: string[];
      view_args?: {};
    };
    ret: {checked: number, entities: number};
  };
  "world.fork": {
    args: {
      name: string;
      text?: string;
    };
    ret: {name: string, digest: string, worlds: string[]};
  };
  "world.get": {
    args: {
      entity?: string;
      component?: string;
      views?: string[];
      view_args?: {};
      text?: boolean;
    };
    ret: {entities?: Record<string, string[]>, doc?: Record<string, Record<string, unknown>>, text?: string, count: number};
  };
  "world.guard": {
    args: {
      on?: boolean;
      entity?: string;
      where?: [string, string, unknown?, number?][];
      views?: string[];
      view_args?: {};
      limit?: number;
    };
    ret: {on: boolean, checks: number, total: number, first?: {step: number, by: string, problem: string}, problems: {step: number, by: string, problem: string}[], truncated: boolean};
  };
  "world.list": {
    args: {};
    ret: {worlds: {name: string, step: number, digest: string}[]};
  };
  "world.load": {
    args: {
      text?: string;
      path?: string;
    };
    ret: {digest: string, entities: number, schedule_changed: boolean, migrated: string[], ignored: string[], hints: string[]};
  };
  "world.query": {
    args: {
      where?: [string, string, unknown?, number?][];
      entity?: string;
      select?: string[];
      views?: string[];
      view_args?: {};
      order?: string;
      limit?: number;
    };
    ret: {count: number, rows: {id: string, values: Record<string, unknown>}[], truncated: boolean};
  };
  "world.sample": {
    args: {
      select?: string[];
      entity?: string;
      steps?: number;
      every?: number;
      dt?: number;
      replay?: boolean | string | {};
      views?: string[];
      view_args?: {};
      expect?: [string, string, unknown?, number?][];
      report?: boolean;
      limit?: number;
    };
    ret: {source: string, steps: number, world_step: [number, number], samples: number, columns: string[], rows: unknown[][], truncated: boolean, stats: Record<string, {min?: [number, number], max?: [number, number], first: unknown, last: unknown, mean?: number, still_since?: number, changes?: number}>, expect?: {cond: unknown, ok: boolean, fails: number, first?: {step: number, entity: string, actual: unknown}}[]};
  };
  "world.save": {
    args: {
      path?: string;
    };
    ret: {text?: string, digest: string, entities: number, lines: number};
  };
  "world.trace": {
    args: {
      on: boolean;
      views?: string[];
      view_args?: {};
    };
    ret: {on: boolean, watching: number};
  };
  "world.try": {
    args: {
      variants: {name?: string, commands: [string, {}?][]}[];
      steps?: number;
      dt?: number;
      entity?: string;
      select?: string[];
      views?: string[];
      view_args?: {};
      diff?: number;
    };
    ret: {base: string, rows: {name: string, digest: string, values: Record<string, unknown>, error?: {}, diff?: string[]}[]};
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
  figure: {
    base(args: LivwerkArgs<"figure.base">): LivwerkRet<"figure.base">;
    gate(args: LivwerkArgs<"figure.gate">): LivwerkRet<"figure.gate">;
    girth(args: LivwerkArgs<"figure.girth">): LivwerkRet<"figure.girth">;
    joint(args: LivwerkArgs<"figure.joint">): LivwerkRet<"figure.joint">;
    joint_check(args: LivwerkArgs<"figure.joint_check">): LivwerkRet<"figure.joint_check">;
    load(args: LivwerkArgs<"figure.load">): LivwerkRet<"figure.load">;
    local(args: LivwerkArgs<"figure.local">): LivwerkRet<"figure.local">;
    marks(args: LivwerkArgs<"figure.marks">): LivwerkRet<"figure.marks">;
    pose(args: LivwerkArgs<"figure.pose">): LivwerkRet<"figure.pose">;
    pose_check(args: LivwerkArgs<"figure.pose_check">): LivwerkRet<"figure.pose_check">;
    save(args: LivwerkArgs<"figure.save">): LivwerkRet<"figure.save">;
    selfhit(args: LivwerkArgs<"figure.selfhit">): LivwerkRet<"figure.selfhit">;
    shape(args: LivwerkArgs<"figure.shape">): LivwerkRet<"figure.shape">;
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
    check(args: LivwerkArgs<"file.check">): LivwerkRet<"file.check">;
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
  hair: {
    attach(args: LivwerkArgs<"hair.attach">): LivwerkRet<"hair.attach">;
    bake(args: LivwerkArgs<"hair.bake">): LivwerkRet<"hair.bake">;
    from_strands(args: LivwerkArgs<"hair.from_strands">): LivwerkRet<"hair.from_strands">;
  };
  head: {
    micro(args: LivwerkArgs<"head.micro">): LivwerkRet<"head.micro">;
    split_lip(args: LivwerkArgs<"head.split_lip">): LivwerkRet<"head.split_lip">;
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
    uv_stretch(args: LivwerkArgs<"mesh.uv_stretch">): LivwerkRet<"mesh.uv_stretch">;
    volume(args: LivwerkArgs<"mesh.volume">): LivwerkRet<"mesh.volume">;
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
  shape: {
    wrap(args: LivwerkArgs<"shape.wrap">): LivwerkRet<"shape.wrap">;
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
  align: {
    attach(args: LivwerkArgs<"align.attach">): LivwerkRet<"align.attach">;
    detach(args: LivwerkArgs<"align.detach">): LivwerkRet<"align.detach">;
    info(args: LivwerkArgs<"align.info">): LivwerkRet<"align.info">;
    set(args: LivwerkArgs<"align.set">): LivwerkRet<"align.set">;
  };
  asset: {
    info(args: LivwerkArgs<"asset.info">): LivwerkRet<"asset.info">;
    prepare(args: LivwerkArgs<"asset.prepare">): LivwerkRet<"asset.prepare">;
  };
  audio: {
    capture(args?: LivwerkArgs<"audio.capture">): LivwerkRet<"audio.capture">;
    door(args: LivwerkArgs<"audio.door">): LivwerkRet<"audio.door">;
    feed(args: LivwerkArgs<"audio.feed">): LivwerkRet<"audio.feed">;
    get(args?: LivwerkArgs<"audio.get">): LivwerkRet<"audio.get">;
    group(args: LivwerkArgs<"audio.group">): LivwerkRet<"audio.group">;
    listener(args?: LivwerkArgs<"audio.listener">): LivwerkRet<"audio.listener">;
    load(args: LivwerkArgs<"audio.load">): LivwerkRet<"audio.load">;
    play(args?: LivwerkArgs<"audio.play">): LivwerkRet<"audio.play">;
    render(args: LivwerkArgs<"audio.render">): LivwerkRet<"audio.render">;
    reverb(args?: LivwerkArgs<"audio.reverb">): LivwerkRet<"audio.reverb">;
    rooms(args?: LivwerkArgs<"audio.rooms">): LivwerkRet<"audio.rooms">;
    set(args: LivwerkArgs<"audio.set">): LivwerkRet<"audio.set">;
    stop(args?: LivwerkArgs<"audio.stop">): LivwerkRet<"audio.stop">;
    unload(args: LivwerkArgs<"audio.unload">): LivwerkRet<"audio.unload">;
    volume(args?: LivwerkArgs<"audio.volume">): LivwerkRet<"audio.volume">;
  };
  body: {
    export(args: LivwerkArgs<"body.export">): LivwerkRet<"body.export">;
    info(args: LivwerkArgs<"body.info">): LivwerkRet<"body.info">;
    set(args: LivwerkArgs<"body.set">): LivwerkRet<"body.set">;
  };
  camera: {
    follow(args?: LivwerkArgs<"camera.follow">): LivwerkRet<"camera.follow">;
    list(args?: LivwerkArgs<"camera.list">): LivwerkRet<"camera.list">;
    look(args?: LivwerkArgs<"camera.look">): LivwerkRet<"camera.look">;
    orbit(args?: LivwerkArgs<"camera.orbit">): LivwerkRet<"camera.orbit">;
    remove(args: LivwerkArgs<"camera.remove">): LivwerkRet<"camera.remove">;
    save(args: LivwerkArgs<"camera.save">): LivwerkRet<"camera.save">;
    use(args: LivwerkArgs<"camera.use">): LivwerkRet<"camera.use">;
  };
  canvas: {
    clear(args?: LivwerkArgs<"canvas.clear">): LivwerkRet<"canvas.clear">;
    info(args?: LivwerkArgs<"canvas.info">): LivwerkRet<"canvas.info">;
    load(args: LivwerkArgs<"canvas.load">): LivwerkRet<"canvas.load">;
    run(args: LivwerkArgs<"canvas.run">): LivwerkRet<"canvas.run">;
    save(args: LivwerkArgs<"canvas.save">): LivwerkRet<"canvas.save">;
    show(args?: LivwerkArgs<"canvas.show">): LivwerkRet<"canvas.show">;
  };
  chain: {
    attach(args: LivwerkArgs<"chain.attach">): LivwerkRet<"chain.attach">;
    detach(args: LivwerkArgs<"chain.detach">): LivwerkRet<"chain.detach">;
    info(args: LivwerkArgs<"chain.info">): LivwerkRet<"chain.info">;
    pull(args: LivwerkArgs<"chain.pull">): LivwerkRet<"chain.pull">;
    release(args: LivwerkArgs<"chain.release">): LivwerkRet<"chain.release">;
    rod(args?: LivwerkArgs<"chain.rod">): LivwerkRet<"chain.rod">;
    set(args: LivwerkArgs<"chain.set">): LivwerkRet<"chain.set">;
  };
  character: {
    has(args: LivwerkArgs<"character.has">): LivwerkRet<"character.has">;
    list(args?: LivwerkArgs<"character.list">): LivwerkRet<"character.list">;
    load(args?: LivwerkArgs<"character.load">): LivwerkRet<"character.load">;
    place(args: LivwerkArgs<"character.place">): LivwerkRet<"character.place">;
    unload(args: LivwerkArgs<"character.unload">): LivwerkRet<"character.unload">;
  };
  clips: {
    attach(args: LivwerkArgs<"clips.attach">): LivwerkRet<"clips.attach">;
    detach(args: LivwerkArgs<"clips.detach">): LivwerkRet<"clips.detach">;
    list(args: LivwerkArgs<"clips.list">): LivwerkRet<"clips.list">;
  };
  cloth: {
    cape(args: LivwerkArgs<"cloth.cape">): LivwerkRet<"cloth.cape">;
    grab(args: LivwerkArgs<"cloth.grab">): LivwerkRet<"cloth.grab">;
    info(args: LivwerkArgs<"cloth.info">): LivwerkRet<"cloth.info">;
    ready(args: LivwerkArgs<"cloth.ready">): LivwerkRet<"cloth.ready">;
    release(args: LivwerkArgs<"cloth.release">): LivwerkRet<"cloth.release">;
    remove(args: LivwerkArgs<"cloth.remove">): LivwerkRet<"cloth.remove">;
    reset(args: LivwerkArgs<"cloth.reset">): LivwerkRet<"cloth.reset">;
    set(args: LivwerkArgs<"cloth.set">): LivwerkRet<"cloth.set">;
    wear(args: LivwerkArgs<"cloth.wear">): LivwerkRet<"cloth.wear">;
    wind(args?: LivwerkArgs<"cloth.wind">): LivwerkRet<"cloth.wind">;
  };
  cloud: {
    set(args?: LivwerkArgs<"cloud.set">): LivwerkRet<"cloud.set">;
  };
  collide: {
    info(args?: LivwerkArgs<"collide.info">): LivwerkRet<"collide.info">;
    query(args: LivwerkArgs<"collide.query">): LivwerkRet<"collide.query">;
    set(args?: LivwerkArgs<"collide.set">): LivwerkRet<"collide.set">;
  };
  data: {
    env(args: LivwerkArgs<"data.env">): LivwerkRet<"data.env">;
    path(args: LivwerkArgs<"data.path">): LivwerkRet<"data.path">;
    put(args: LivwerkArgs<"data.put">): LivwerkRet<"data.put">;
    source_text(args: LivwerkArgs<"data.source_text">): LivwerkRet<"data.source_text">;
    stat(args: LivwerkArgs<"data.stat">): LivwerkRet<"data.stat">;
    text(args?: LivwerkArgs<"data.text">): LivwerkRet<"data.text">;
  };
  decal: {
    layer(args: LivwerkArgs<"decal.layer">): LivwerkRet<"decal.layer">;
    list(args: LivwerkArgs<"decal.list">): LivwerkRet<"decal.list">;
    remove(args: LivwerkArgs<"decal.remove">): LivwerkRet<"decal.remove">;
    set(args: LivwerkArgs<"decal.set">): LivwerkRet<"decal.set">;
  };
  engine: {
    audit(args?: LivwerkArgs<"engine.audit">): LivwerkRet<"engine.audit">;
    commands(args?: LivwerkArgs<"engine.commands">): LivwerkRet<"engine.commands">;
    schema(args?: LivwerkArgs<"engine.schema">): LivwerkRet<"engine.schema">;
    selfcheck(args?: LivwerkArgs<"engine.selfcheck">): LivwerkRet<"engine.selfcheck">;
    times(args?: LivwerkArgs<"engine.times">): LivwerkRet<"engine.times">;
  };
  eye: {
    box(args?: LivwerkArgs<"eye.box">): LivwerkRet<"eye.box">;
    capture(args: LivwerkArgs<"eye.capture">): LivwerkRet<"eye.capture">;
    look(args?: LivwerkArgs<"eye.look">): LivwerkRet<"eye.look">;
    mesh(args: LivwerkArgs<"eye.mesh">): LivwerkRet<"eye.mesh">;
    pick(args: LivwerkArgs<"eye.pick">): LivwerkRet<"eye.pick">;
    results(args?: LivwerkArgs<"eye.results">): LivwerkRet<"eye.results">;
    strip(args?: LivwerkArgs<"eye.strip">): LivwerkRet<"eye.strip">;
    why(args: LivwerkArgs<"eye.why">): LivwerkRet<"eye.why">;
  };
  eyes: {
    attach(args: LivwerkArgs<"eyes.attach">): LivwerkRet<"eyes.attach">;
    detach(args: LivwerkArgs<"eyes.detach">): LivwerkRet<"eyes.detach">;
    look(args: LivwerkArgs<"eyes.look">): LivwerkRet<"eyes.look">;
    set(args: LivwerkArgs<"eyes.set">): LivwerkRet<"eyes.set">;
  };
  field: {
    attach(args: LivwerkArgs<"field.attach">): LivwerkRet<"field.attach">;
    detach(args: LivwerkArgs<"field.detach">): LivwerkRet<"field.detach">;
    info(args: LivwerkArgs<"field.info">): LivwerkRet<"field.info">;
    path(args: LivwerkArgs<"field.path">): LivwerkRet<"field.path">;
    query(args: LivwerkArgs<"field.query">): LivwerkRet<"field.query">;
    slice(args: LivwerkArgs<"field.slice">): LivwerkRet<"field.slice">;
  };
  flesh: {
    attach(args: LivwerkArgs<"flesh.attach">): LivwerkRet<"flesh.attach">;
    detach(args: LivwerkArgs<"flesh.detach">): LivwerkRet<"flesh.detach">;
    info(args: LivwerkArgs<"flesh.info">): LivwerkRet<"flesh.info">;
    set(args: LivwerkArgs<"flesh.set">): LivwerkRet<"flesh.set">;
  };
  fog: {
    set(args?: LivwerkArgs<"fog.set">): LivwerkRet<"fog.set">;
    volume(args?: LivwerkArgs<"fog.volume">): LivwerkRet<"fog.volume">;
  };
  follow: {
    attach(args: LivwerkArgs<"follow.attach">): LivwerkRet<"follow.attach">;
    detach(args: LivwerkArgs<"follow.detach">): LivwerkRet<"follow.detach">;
    info(args: LivwerkArgs<"follow.info">): LivwerkRet<"follow.info">;
  };
  footing: {
    attach(args: LivwerkArgs<"footing.attach">): LivwerkRet<"footing.attach">;
    detach(args: LivwerkArgs<"footing.detach">): LivwerkRet<"footing.detach">;
    info(args: LivwerkArgs<"footing.info">): LivwerkRet<"footing.info">;
    set(args: LivwerkArgs<"footing.set">): LivwerkRet<"footing.set">;
  };
  game: {
    open(args: LivwerkArgs<"game.open">): LivwerkRet<"game.open">;
    passed(args?: LivwerkArgs<"game.passed">): LivwerkRet<"game.passed">;
  };
  grass: {
    set(args?: LivwerkArgs<"grass.set">): LivwerkRet<"grass.set">;
  };
  ground: {
    attach(args: LivwerkArgs<"ground.attach">): LivwerkRet<"ground.attach">;
    detach(args: LivwerkArgs<"ground.detach">): LivwerkRet<"ground.detach">;
    info(args: LivwerkArgs<"ground.info">): LivwerkRet<"ground.info">;
    set(args: LivwerkArgs<"ground.set">): LivwerkRet<"ground.set">;
  };
  gshead: {
    dump(args: LivwerkArgs<"gshead.dump">): LivwerkRet<"gshead.dump">;
    info(args: LivwerkArgs<"gshead.info">): LivwerkRet<"gshead.info">;
    set(args: LivwerkArgs<"gshead.set">): LivwerkRet<"gshead.set">;
    verts(args: LivwerkArgs<"gshead.verts">): LivwerkRet<"gshead.verts">;
  };
  helper: {
    attach(args: LivwerkArgs<"helper.attach">): LivwerkRet<"helper.attach">;
    detach(args: LivwerkArgs<"helper.detach">): LivwerkRet<"helper.detach">;
    info(args: LivwerkArgs<"helper.info">): LivwerkRet<"helper.info">;
    set(args: LivwerkArgs<"helper.set">): LivwerkRet<"helper.set">;
  };
  ik: {
    attach(args: LivwerkArgs<"ik.attach">): LivwerkRet<"ik.attach">;
    body(args: LivwerkArgs<"ik.body">): LivwerkRet<"ik.body">;
    detach(args: LivwerkArgs<"ik.detach">): LivwerkRet<"ik.detach">;
    info(args: LivwerkArgs<"ik.info">): LivwerkRet<"ik.info">;
    pair(args?: LivwerkArgs<"ik.pair">): LivwerkRet<"ik.pair">;
    reset(args?: LivwerkArgs<"ik.reset">): LivwerkRet<"ik.reset">;
    state(args: LivwerkArgs<"ik.state">): LivwerkRet<"ik.state">;
  };
  image: {
    brightest(args: LivwerkArgs<"image.brightest">): LivwerkRet<"image.brightest">;
    diff(args: LivwerkArgs<"image.diff">): LivwerkRet<"image.diff">;
  };
  input: {
    get(args?: LivwerkArgs<"input.get">): LivwerkRet<"input.get">;
    ime(args?: LivwerkArgs<"input.ime">): LivwerkRet<"input.ime">;
    rumble(args?: LivwerkArgs<"input.rumble">): LivwerkRet<"input.rumble">;
    send(args: LivwerkArgs<"input.send">): LivwerkRet<"input.send">;
  };
  jiggle: {
    attach(args: LivwerkArgs<"jiggle.attach">): LivwerkRet<"jiggle.attach">;
    detach(args: LivwerkArgs<"jiggle.detach">): LivwerkRet<"jiggle.detach">;
    info(args: LivwerkArgs<"jiggle.info">): LivwerkRet<"jiggle.info">;
    reset(args: LivwerkArgs<"jiggle.reset">): LivwerkRet<"jiggle.reset">;
    weight(args: LivwerkArgs<"jiggle.weight">): LivwerkRet<"jiggle.weight">;
  };
  jointfix: {
    attach(args: LivwerkArgs<"jointfix.attach">): LivwerkRet<"jointfix.attach">;
    detach(args: LivwerkArgs<"jointfix.detach">): LivwerkRet<"jointfix.detach">;
    info(args: LivwerkArgs<"jointfix.info">): LivwerkRet<"jointfix.info">;
    set(args: LivwerkArgs<"jointfix.set">): LivwerkRet<"jointfix.set">;
  };
  landmark: {
    list(args: LivwerkArgs<"landmark.list">): LivwerkRet<"landmark.list">;
    set(args: LivwerkArgs<"landmark.set">): LivwerkRet<"landmark.set">;
  };
  light: {
    ambient(args?: LivwerkArgs<"light.ambient">): LivwerkRet<"light.ambient">;
    asset(args: LivwerkArgs<"light.asset">): LivwerkRet<"light.asset">;
    beams(args?: LivwerkArgs<"light.beams">): LivwerkRet<"light.beams">;
    env(args?: LivwerkArgs<"light.env">): LivwerkRet<"light.env">;
    envmap(args?: LivwerkArgs<"light.envmap">): LivwerkRet<"light.envmap">;
    list(args?: LivwerkArgs<"light.list">): LivwerkRet<"light.list">;
    many(args?: LivwerkArgs<"light.many">): LivwerkRet<"light.many">;
    occluders(args: LivwerkArgs<"light.occluders">): LivwerkRet<"light.occluders">;
    probe(args?: LivwerkArgs<"light.probe">): LivwerkRet<"light.probe">;
    rig(args: LivwerkArgs<"light.rig">): LivwerkRet<"light.rig">;
    rtao(args?: LivwerkArgs<"light.rtao">): LivwerkRet<"light.rtao">;
    rtgi(args?: LivwerkArgs<"light.rtgi">): LivwerkRet<"light.rtgi">;
    rtprobe(args?: LivwerkArgs<"light.rtprobe">): LivwerkRet<"light.rtprobe">;
    rtrefl(args?: LivwerkArgs<"light.rtrefl">): LivwerkRet<"light.rtrefl">;
    rtshadow(args?: LivwerkArgs<"light.rtshadow">): LivwerkRet<"light.rtshadow">;
    set(args?: LivwerkArgs<"light.set">): LivwerkRet<"light.set">;
    solve(args?: LivwerkArgs<"light.solve">): LivwerkRet<"light.solve">;
    volume(args?: LivwerkArgs<"light.volume">): LivwerkRet<"light.volume">;
  };
  lipsync: {
    attach(args: LivwerkArgs<"lipsync.attach">): LivwerkRet<"lipsync.attach">;
    detach(args: LivwerkArgs<"lipsync.detach">): LivwerkRet<"lipsync.detach">;
    info(args: LivwerkArgs<"lipsync.info">): LivwerkRet<"lipsync.info">;
    say(args: LivwerkArgs<"lipsync.say">): LivwerkRet<"lipsync.say">;
    set(args: LivwerkArgs<"lipsync.set">): LivwerkRet<"lipsync.set">;
  };
  look: {
    load(args: LivwerkArgs<"look.load">): LivwerkRet<"look.load">;
    params(args?: LivwerkArgs<"look.params">): LivwerkRet<"look.params">;
    use(args: LivwerkArgs<"look.use">): LivwerkRet<"look.use">;
  };
  marks: {
    set(args?: LivwerkArgs<"marks.set">): LivwerkRet<"marks.set">;
    stamp(args: LivwerkArgs<"marks.stamp">): LivwerkRet<"marks.stamp">;
  };
  material: {
    get(args: LivwerkArgs<"material.get">): LivwerkRet<"material.get">;
    put(args: LivwerkArgs<"material.put">): LivwerkRet<"material.put">;
    set(args: LivwerkArgs<"material.set">): LivwerkRet<"material.set">;
    texture(args: LivwerkArgs<"material.texture">): LivwerkRet<"material.texture">;
  };
  mimic: {
    attach(args: LivwerkArgs<"mimic.attach">): LivwerkRet<"mimic.attach">;
    detach(args: LivwerkArgs<"mimic.detach">): LivwerkRet<"mimic.detach">;
    info(args: LivwerkArgs<"mimic.info">): LivwerkRet<"mimic.info">;
    set(args: LivwerkArgs<"mimic.set">): LivwerkRet<"mimic.set">;
  };
  mirror: {
    clear(args?: LivwerkArgs<"mirror.clear">): LivwerkRet<"mirror.clear">;
    list(args?: LivwerkArgs<"mirror.list">): LivwerkRet<"mirror.list">;
    set(args: LivwerkArgs<"mirror.set">): LivwerkRet<"mirror.set">;
  };
  model: {
    info(args: LivwerkArgs<"model.info">): LivwerkRet<"model.info">;
  };
  morph: {
    set(args: LivwerkArgs<"morph.set">): LivwerkRet<"morph.set">;
  };
  motion: {
    get(args: LivwerkArgs<"motion.get">): LivwerkRet<"motion.get">;
    pause(args: LivwerkArgs<"motion.pause">): LivwerkRet<"motion.pause">;
    play(args: LivwerkArgs<"motion.play">): LivwerkRet<"motion.play">;
    set(args: LivwerkArgs<"motion.set">): LivwerkRet<"motion.set">;
    stop(args: LivwerkArgs<"motion.stop">): LivwerkRet<"motion.stop">;
  };
  mover: {
    list(args?: LivwerkArgs<"mover.list">): LivwerkRet<"mover.list">;
    remove(args: LivwerkArgs<"mover.remove">): LivwerkRet<"mover.remove">;
    set(args: LivwerkArgs<"mover.set">): LivwerkRet<"mover.set">;
  };
  object: {
    digest(args?: LivwerkArgs<"object.digest">): LivwerkRet<"object.digest">;
    list(args?: LivwerkArgs<"object.list">): LivwerkRet<"object.list">;
    load(args?: LivwerkArgs<"object.load">): LivwerkRet<"object.load">;
    set(args: LivwerkArgs<"object.set">): LivwerkRet<"object.set">;
    unload(args: LivwerkArgs<"object.unload">): LivwerkRet<"object.unload">;
  };
  particle: {
    clear(args?: LivwerkArgs<"particle.clear">): LivwerkRet<"particle.clear">;
    emit(args?: LivwerkArgs<"particle.emit">): LivwerkRet<"particle.emit">;
    kind(args: LivwerkArgs<"particle.kind">): LivwerkRet<"particle.kind">;
  };
  plant: {
    attach(args: LivwerkArgs<"plant.attach">): LivwerkRet<"plant.attach">;
    detach(args: LivwerkArgs<"plant.detach">): LivwerkRet<"plant.detach">;
    info(args: LivwerkArgs<"plant.info">): LivwerkRet<"plant.info">;
    set(args: LivwerkArgs<"plant.set">): LivwerkRet<"plant.set">;
  };
  player: {
    attach(args: LivwerkArgs<"player.attach">): LivwerkRet<"player.attach">;
    detach(args: LivwerkArgs<"player.detach">): LivwerkRet<"player.detach">;
    info(args: LivwerkArgs<"player.info">): LivwerkRet<"player.info">;
    input(args: LivwerkArgs<"player.input">): LivwerkRet<"player.input">;
    set(args: LivwerkArgs<"player.set">): LivwerkRet<"player.set">;
  };
  port: {
    list(args: LivwerkArgs<"port.list">): LivwerkRet<"port.list">;
    set(args: LivwerkArgs<"port.set">): LivwerkRet<"port.set">;
  };
  pose: {
    bone(args: LivwerkArgs<"pose.bone">): LivwerkRet<"pose.bone">;
    clear(args: LivwerkArgs<"pose.clear">): LivwerkRet<"pose.clear">;
    export(args: LivwerkArgs<"pose.export">): LivwerkRet<"pose.export">;
    list(args: LivwerkArgs<"pose.list">): LivwerkRet<"pose.list">;
    load(args: LivwerkArgs<"pose.load">): LivwerkRet<"pose.load">;
    mix(args: LivwerkArgs<"pose.mix">): LivwerkRet<"pose.mix">;
    set(args: LivwerkArgs<"pose.set">): LivwerkRet<"pose.set">;
    unload(args: LivwerkArgs<"pose.unload">): LivwerkRet<"pose.unload">;
  };
  press: {
    at(args: LivwerkArgs<"press.at">): LivwerkRet<"press.at">;
    list(args?: LivwerkArgs<"press.list">): LivwerkRet<"press.list">;
    remove(args?: LivwerkArgs<"press.remove">): LivwerkRet<"press.remove">;
    set(args: LivwerkArgs<"press.set">): LivwerkRet<"press.set">;
  };
  reach: {
    attach(args: LivwerkArgs<"reach.attach">): LivwerkRet<"reach.attach">;
    detach(args: LivwerkArgs<"reach.detach">): LivwerkRet<"reach.detach">;
    info(args: LivwerkArgs<"reach.info">): LivwerkRet<"reach.info">;
    set(args: LivwerkArgs<"reach.set">): LivwerkRet<"reach.set">;
  };
  record: {
    bisect(args: LivwerkArgs<"record.bisect">): LivwerkRet<"record.bisect">;
    play(args?: LivwerkArgs<"record.play">): LivwerkRet<"record.play">;
    start(args?: LivwerkArgs<"record.start">): LivwerkRet<"record.start">;
    stop(args?: LivwerkArgs<"record.stop">): LivwerkRet<"record.stop">;
  };
  render: {
    bench(args?: LivwerkArgs<"render.bench">): LivwerkRet<"render.bench">;
    cut(args?: LivwerkArgs<"render.cut">): LivwerkRet<"render.cut">;
    finish(args?: LivwerkArgs<"render.finish">): LivwerkRet<"render.finish">;
    set(args?: LivwerkArgs<"render.set">): LivwerkRet<"render.set">;
    shot(args: LivwerkArgs<"render.shot">): LivwerkRet<"render.shot">;
    textures(args?: LivwerkArgs<"render.textures">): LivwerkRet<"render.textures">;
    trace(args: LivwerkArgs<"render.trace">): LivwerkRet<"render.trace">;
  };
  rigid: {
    attach(args: LivwerkArgs<"rigid.attach">): LivwerkRet<"rigid.attach">;
    detach(args: LivwerkArgs<"rigid.detach">): LivwerkRet<"rigid.detach">;
    info(args?: LivwerkArgs<"rigid.info">): LivwerkRet<"rigid.info">;
    push(args: LivwerkArgs<"rigid.push">): LivwerkRet<"rigid.push">;
    reset(args?: LivwerkArgs<"rigid.reset">): LivwerkRet<"rigid.reset">;
    set(args?: LivwerkArgs<"rigid.set">): LivwerkRet<"rigid.set">;
  };
  rigik: {
    attach(args: LivwerkArgs<"rigik.attach">): LivwerkRet<"rigik.attach">;
    detach(args: LivwerkArgs<"rigik.detach">): LivwerkRet<"rigik.detach">;
    info(args: LivwerkArgs<"rigik.info">): LivwerkRet<"rigik.info">;
    set(args: LivwerkArgs<"rigik.set">): LivwerkRet<"rigik.set">;
  };
  rope: {
    body(args: LivwerkArgs<"rope.body">): LivwerkRet<"rope.body">;
    cut(args?: LivwerkArgs<"rope.cut">): LivwerkRet<"rope.cut">;
    get(args?: LivwerkArgs<"rope.get">): LivwerkRet<"rope.get">;
    remove(args?: LivwerkArgs<"rope.remove">): LivwerkRet<"rope.remove">;
    set(args?: LivwerkArgs<"rope.set">): LivwerkRet<"rope.set">;
    tie(args: LivwerkArgs<"rope.tie">): LivwerkRet<"rope.tie">;
  };
  save: {
    delete(args: LivwerkArgs<"save.delete">): LivwerkRet<"save.delete">;
    dir(args?: LivwerkArgs<"save.dir">): LivwerkRet<"save.dir">;
    export(args?: LivwerkArgs<"save.export">): LivwerkRet<"save.export">;
    import(args: LivwerkArgs<"save.import">): LivwerkRet<"save.import">;
    list(args?: LivwerkArgs<"save.list">): LivwerkRet<"save.list">;
    read(args: LivwerkArgs<"save.read">): LivwerkRet<"save.read">;
    write(args: LivwerkArgs<"save.write">): LivwerkRet<"save.write">;
  };
  scenery: {
    blobs(args?: LivwerkArgs<"scenery.blobs">): LivwerkRet<"scenery.blobs">;
    digest(args?: LivwerkArgs<"scenery.digest">): LivwerkRet<"scenery.digest">;
    forget(args?: LivwerkArgs<"scenery.forget">): LivwerkRet<"scenery.forget">;
    lib(args?: LivwerkArgs<"scenery.lib">): LivwerkRet<"scenery.lib">;
    list(args?: LivwerkArgs<"scenery.list">): LivwerkRet<"scenery.list">;
    load(args?: LivwerkArgs<"scenery.load">): LivwerkRet<"scenery.load">;
    share(args?: LivwerkArgs<"scenery.share">): LivwerkRet<"scenery.share">;
    textures(args: LivwerkArgs<"scenery.textures">): LivwerkRet<"scenery.textures">;
    unload(args: LivwerkArgs<"scenery.unload">): LivwerkRet<"scenery.unload">;
  };
  script: {
    cost(args?: LivwerkArgs<"script.cost">): LivwerkRet<"script.cost">;
    errors(args?: LivwerkArgs<"script.errors">): LivwerkRet<"script.errors">;
    get(args: LivwerkArgs<"script.get">): LivwerkRet<"script.get">;
    set(args: LivwerkArgs<"script.set">): LivwerkRet<"script.set">;
  };
  sky: {
    set(args?: LivwerkArgs<"sky.set">): LivwerkRet<"sky.set">;
  };
  sliders: {
    attach(args: LivwerkArgs<"sliders.attach">): LivwerkRet<"sliders.attach">;
    detach(args: LivwerkArgs<"sliders.detach">): LivwerkRet<"sliders.detach">;
    format(args?: LivwerkArgs<"sliders.format">): LivwerkRet<"sliders.format">;
    info(args: LivwerkArgs<"sliders.info">): LivwerkRet<"sliders.info">;
    reset(args: LivwerkArgs<"sliders.reset">): LivwerkRet<"sliders.reset">;
    set(args: LivwerkArgs<"sliders.set">): LivwerkRet<"sliders.set">;
  };
  smoke: {
    kind(args: LivwerkArgs<"smoke.kind">): LivwerkRet<"smoke.kind">;
    set(args?: LivwerkArgs<"smoke.set">): LivwerkRet<"smoke.set">;
  };
  solid: {
    attach(args: LivwerkArgs<"solid.attach">): LivwerkRet<"solid.attach">;
    detach(args: LivwerkArgs<"solid.detach">): LivwerkRet<"solid.detach">;
    info(args: LivwerkArgs<"solid.info">): LivwerkRet<"solid.info">;
  };
  stats: {
    budget(args?: LivwerkArgs<"stats.budget">): LivwerkRet<"stats.budget">;
    check(args?: LivwerkArgs<"stats.check">): LivwerkRet<"stats.check">;
    get(args?: LivwerkArgs<"stats.get">): LivwerkRet<"stats.get">;
    reset(args?: LivwerkArgs<"stats.reset">): LivwerkRet<"stats.reset">;
    slow(args?: LivwerkArgs<"stats.slow">): LivwerkRet<"stats.slow">;
    stream(args?: LivwerkArgs<"stats.stream">): LivwerkRet<"stats.stream">;
  };
  style: {
    check(args?: LivwerkArgs<"style.check">): LivwerkRet<"style.check">;
    list(args?: LivwerkArgs<"style.list">): LivwerkRet<"style.list">;
    load(args: LivwerkArgs<"style.load">): LivwerkRet<"style.load">;
    reload(args: LivwerkArgs<"style.reload">): LivwerkRet<"style.reload">;
    set(args: LivwerkArgs<"style.set">): LivwerkRet<"style.set">;
  };
  text: {
    info(args?: LivwerkArgs<"text.info">): LivwerkRet<"text.info">;
    list(args?: LivwerkArgs<"text.list">): LivwerkRet<"text.list">;
    remove(args: LivwerkArgs<"text.remove">): LivwerkRet<"text.remove">;
    set(args: LivwerkArgs<"text.set">): LivwerkRet<"text.set">;
  };
  time: {
    fixed(args?: LivwerkArgs<"time.fixed">): LivwerkRet<"time.fixed">;
    step(args?: LivwerkArgs<"time.step">): LivwerkRet<"time.step">;
  };
  tissue: {
    attach(args: LivwerkArgs<"tissue.attach">): LivwerkRet<"tissue.attach">;
    detach(args: LivwerkArgs<"tissue.detach">): LivwerkRet<"tissue.detach">;
    info(args: LivwerkArgs<"tissue.info">): LivwerkRet<"tissue.info">;
    reset(args: LivwerkArgs<"tissue.reset">): LivwerkRet<"tissue.reset">;
    set(args: LivwerkArgs<"tissue.set">): LivwerkRet<"tissue.set">;
    threads(args?: LivwerkArgs<"tissue.threads">): LivwerkRet<"tissue.threads">;
  };
  twist: {
    attach(args: LivwerkArgs<"twist.attach">): LivwerkRet<"twist.attach">;
    detach(args: LivwerkArgs<"twist.detach">): LivwerkRet<"twist.detach">;
    info(args: LivwerkArgs<"twist.info">): LivwerkRet<"twist.info">;
    set(args: LivwerkArgs<"twist.set">): LivwerkRet<"twist.set">;
  };
  ui: {
    at(args: LivwerkArgs<"ui.at">): LivwerkRet<"ui.at">;
    click(args: LivwerkArgs<"ui.click">): LivwerkRet<"ui.click">;
    focus(args?: LivwerkArgs<"ui.focus">): LivwerkRet<"ui.focus">;
    font(args: LivwerkArgs<"ui.font">): LivwerkRet<"ui.font">;
    get(args?: LivwerkArgs<"ui.get">): LivwerkRet<"ui.get">;
    load(args: LivwerkArgs<"ui.load">): LivwerkRet<"ui.load">;
    remove(args: LivwerkArgs<"ui.remove">): LivwerkRet<"ui.remove">;
    set(args: LivwerkArgs<"ui.set">): LivwerkRet<"ui.set">;
    view(args?: LivwerkArgs<"ui.view">): LivwerkRet<"ui.view">;
  };
  walk: {
    attach(args: LivwerkArgs<"walk.attach">): LivwerkRet<"walk.attach">;
    detach(args: LivwerkArgs<"walk.detach">): LivwerkRet<"walk.detach">;
    info(args: LivwerkArgs<"walk.info">): LivwerkRet<"walk.info">;
    route(args: LivwerkArgs<"walk.route">): LivwerkRet<"walk.route">;
    stop(args: LivwerkArgs<"walk.stop">): LivwerkRet<"walk.stop">;
    to(args: LivwerkArgs<"walk.to">): LivwerkRet<"walk.to">;
  };
  water: {
    ripple(args?: LivwerkArgs<"water.ripple">): LivwerkRet<"water.ripple">;
    tide(args?: LivwerkArgs<"water.tide">): LivwerkRet<"water.tide">;
  };
  wind: {
    set(args?: LivwerkArgs<"wind.set">): LivwerkRet<"wind.set">;
  };
  window: {
    get(args?: LivwerkArgs<"window.get">): LivwerkRet<"window.get">;
    set(args?: LivwerkArgs<"window.set">): LivwerkRet<"window.set">;
  };
  worker: {
    poll(args: LivwerkArgs<"worker.poll">): LivwerkRet<"worker.poll">;
    send(args: LivwerkArgs<"worker.send">): LivwerkRet<"worker.send">;
    start(args: LivwerkArgs<"worker.start">): LivwerkRet<"worker.start">;
    stop(args: LivwerkArgs<"worker.stop">): LivwerkRet<"worker.stop">;
  };
  world: {
    blame(args?: LivwerkArgs<"world.blame">): LivwerkRet<"world.blame">;
    check(args?: LivwerkArgs<"world.check">): LivwerkRet<"world.check">;
    diff(args: LivwerkArgs<"world.diff">): LivwerkRet<"world.diff">;
    digest(args?: LivwerkArgs<"world.digest">): LivwerkRet<"world.digest">;
    drop(args: LivwerkArgs<"world.drop">): LivwerkRet<"world.drop">;
    expect(args: LivwerkArgs<"world.expect">): LivwerkRet<"world.expect">;
    fork(args: LivwerkArgs<"world.fork">): LivwerkRet<"world.fork">;
    get(args?: LivwerkArgs<"world.get">): LivwerkRet<"world.get">;
    guard(args?: LivwerkArgs<"world.guard">): LivwerkRet<"world.guard">;
    list(args?: LivwerkArgs<"world.list">): LivwerkRet<"world.list">;
    load(args?: LivwerkArgs<"world.load">): LivwerkRet<"world.load">;
    query(args?: LivwerkArgs<"world.query">): LivwerkRet<"world.query">;
    sample(args?: LivwerkArgs<"world.sample">): LivwerkRet<"world.sample">;
    save(args?: LivwerkArgs<"world.save">): LivwerkRet<"world.save">;
    trace(args: LivwerkArgs<"world.trace">): LivwerkRet<"world.trace">;
    try(args: LivwerkArgs<"world.try">): LivwerkRet<"world.try">;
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
interface SocketHow { at: Where; facing?: Side | V3; size?: number | [min: number, max: number]; depth?: number; turn?: [min: number, max: number]; gap?: number; by?: string; note?: string }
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
type Shape<O> = { (name: string, o: O): Piece; (o: O): Piece };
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
var box: Shape<{ size: number | V3 } & Make>;
var cyl: Shape<{ radius: number; height: number; top?: number } & Make>;
var cone: Shape<{ radius: number; height: number; top?: number } & Make>;
var rod: Shape<{ radius: number; height: number; top?: number } & Make>;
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
var limb: Shape<{ path: (V3 | Where)[]; radius?: number | number[] } & Long>;
var tube: Shape<{ path: (V3 | Where)[]; radius?: number | number[]; loop?: boolean; section?: Ring; scale?: number | (number | [number, number])[]; twist?: number; to?: Ring } & Long>;
interface Wave { count: number; radius?: number; height?: number; phase?: number; twist?: number }
var surface: Shape<{ fn: (u: number, v: number) => V3; u?: number; v?: number; closeU?: boolean; closeV?: boolean; cap?: boolean; thick?: number } & Make>;
type ProfileName = "ogee" | "bead" | "cove" | "chamfer" | "bullnose" | "ovolo" | "astragal" | "step" | "fillet" | "scotia";
function profile(name: ProfileName, size?: number | [width: number, height: number]): Dot[];
var sweep: Shape<{ path: (V3 | Where)[] | Contour3 | Rim3 | (() => Contour3); profile?: Dot[] | ProfileName; size?: number | [number, number]; loop?: boolean; up?: V3 } & Make>;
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
var ribbon: Shape<{ path: (V3 | Where)[]; width?: number | number[]; thick?: number; side?: V3 } & Long>;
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
  split(o: { along: Side } & (
    | { count: number; gap?: number; tracks?: never; item?: never }
    | { tracks: readonly RoomTrack[]; gap?: number; count?: never; item?: never }
    | { item: number; count: "auto"; gap?: number; tracks?: never }
    | { item: number; count: number; gap?: number | "auto"; tracks?: never }
  )): Room[] & { readonly gaps: Room[] };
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
var mat: { [k in "gold" | "silver" | "brass" | "copper" | "steel" | "chrome" | "satin" | "silk" | "velvet" | "glass" | "frostedGlass" | "ceramic" | "pearl" | "gem" | "emissive" | "plastic" | "rubber"]: (o?: MatHow) => Look };
interface MatHow { color?: Hex; finish?: "polished" | "satin" | "brushed" | "aged"; glaze?: number; rough?: number; temperature?: number; power?: number; alpha?: number; weave?: number }
var scene: {
  select(q: string | Choose): Selection;
  nearest(who: Who | V3, o?: { n?: number; within?: number }): Near[];
  above(who: Who, o?: { within?: number }): Near[]; below(who: Who, o?: { within?: number }): Near[];
  inside(who: Who): string[]; touching(who: Who, o?: { gap?: number }): Near[];
  facing(to: View | Who | V3, o?: { of?: Who; within?: number }): { who: string; off: number }[];
  freeSpace(on: Who, o?: FreeAsk): Free[]; emptySpace(on: Who, o?: FreeAsk): Free[];
  report(): any;
  describe(factory: PartFactory, filter?: { param?: string; slot?: string }): PieceDescription & { kind: "factory"; derived: boolean };
  describe(piece: Piece, filter?: { param?: string; slot?: string; source?: boolean; joints?: boolean }): PieceDescription;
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
interface WoodSpec { ring?: number; contrast?: number; color?: Hex; wave?: number; pore?: number; seed?: number; log?: number; vary?: number; streak?: number; red?: number }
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
function render(look: "studio" | "snownight" | "miniature" | "clay" | "isometric" | "cinematic" | "architecture" | "toon" | "blueprint", o?: View & { name?: string; size?: [number, number]; spp?: number; key?: Words; light?: number; glow?: number; fog?: number; snow?: number; back?: Hex; exposure?: number; sky?: () => void }): void;
function moss(on: Many<Piece | Crowd>, o?: { depth?: number; cover?: number; patch?: number; steep?: number; seed?: number; mat?: Look; name?: string }): Piece;
function snow(on: Many<Piece | Crowd>, o?: Snow): Piece;
type Snow = { depth?: number; cover?: number; patch?: number; melt?: number; press?: Many<Piece>; against?: Many<Piece>; bank?: number; lip?: number; lumps?: number; steep?: number; least?: number; cell?: number; seed?: number; mat?: Look; name?: string };
function film(o: { size?: [number, number]; fps?: number; spp?: number; shutter?: number; sound?: string | { path: string; from?: number; gain?: number }; hdr?: boolean }): void;
function shot(secs: number, o?: View & { to?: Many<View>; follow?: boolean; ease?: Ease; shake?: boolean | number; fade?: number; sky?: object | (() => void) }): { secs: number; start: number; end: number; at(k: number): number };
function go<T extends Many<Piece> | string>(who: T, o: { at?: number; for?: number; ease?: Ease; [what: string]: unknown }): T;
function settle(secs?: number): { calm: boolean };
function wind(o: Words, gust?: number): void;
function fire(where: Where, o?: { size?: number; at?: number; for?: number; smoke?: number; heat?: number; glow?: number; color?: string; seed?: number }): void;
function smoke(where: Where, o?: { size?: number; at?: number; for?: number; thick?: number; color?: string; seed?: number }): void;
type Loose = Many<Piece | string> | { of: Many<Piece | string>; at?: Where; name?: string };
function lowpoly(what: Many<Piece> | string, o?: { name?: string; tris?: number; size?: number; bake?: boolean; tol?: number; fill?: number; parts?: Record<string, number | { tris?: number; gain?: number; keep?: boolean }>; apart?: Loose | Loose[]; eye?: V3 | Where[]; mid?: number; far?: number; textures?: "bc7" | "ktx2" | "png"; format?: "fmesh" | "glb" }): void;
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
