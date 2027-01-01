"use strict";
(() => {
  const { V, Y, Piece } = K;
  const size = (l) => Math.max(...l) - Math.min(...l);
  const volume = (pos, tris) => tris.reduce((s, [a, b, c]) => s + V.dot(pos[a], V.cross(pos[b], pos[c])), 0) / 6;
  const outward = (pos, tris) => (volume(pos, tris) < 0 ? tris.map(([a, b, c]) => [a, c, b]) : tris);
  const welded = (pos, tris, near) => {
    const at = new Map(), out = [], map = pos.map((p) => {
      const k = p.map((x) => Math.round(x / near)).join(",");
      if (!at.has(k)) at.set(k, out.push(p) - 1);
      return at.get(k);
    });
    return { pos: out, tris: tris.map((t) => t.map((i) => map[i])).filter(([a, b, c]) => a !== b && b !== c && a !== c) };
  };
  const spun = API.lathe;
  const waved = (name, p, w, o) => {
    if (!(Number.isInteger(w.count) && w.count > 0)) throw new Error("lathe “" + name + "” wave.count must be a positive integer (waves per revolution)");
    const whole = p.spec.profile, profile = K.rings.run(p, whole).map((i) => whole[i]), most = Math.max(...profile.map((q) => q[0])), tall = size(profile.map((q) => q[1])) || 1, low = Math.min(...profile.map((q) => q[1])), step = most / 14;
    const rows = profile.flatMap((q, i) => {
      const n = profile[i + 1];
      if (!n) return [q];
      const k = Math.max(1, Math.min(24, Math.ceil(Math.hypot(n[0] - q[0], n[1] - q[1]) / step)));
      return Array.from({ length: k }, (_, j) => [API.lerp(q[0], n[0], j / k), API.lerp(q[1], n[1], j / k)]);
    });
    const n = Math.max(48, w.count * (K.detail > 1 ? 8 : 12)), pos = [], tris = [], ids = rows.map(([r, h]) => {
      if (r < 1e-9) return [pos.push([0, h, 0]) - 1];
      const k = (r / most) ** 2;
      return Array.from({ length: n }, (_, i) => {
        const a = 360 * i / n, c = API.cosd(w.count * (a - (w.phase ?? 0) - (w.twist ?? 0) * (h - low) / tall)), d = r + (w.radius ?? 0) * c * k;
        return pos.push([d * API.sind(a), h - (w.height ?? 0) * c * k, d * API.cosd(a)]) - 1;
      });
    });
    ids.slice(1).forEach((b, j) => {
      const a = ids[j];
      for (let i = 0; i < n; i++) {
        const k = (i + 1) % n;
        if (a.length > 1) tris.push([a[i], a[k], b[b.length > 1 ? i : 0]]);
        if (b.length > 1) tris.push([b[i], a[a.length > 1 ? k : 0], b[k]]);
      }
    });
    const { wave, curve, segs, ...more } = o, q = API.solid(name, { pos, tris: outward(pos, tris) }, more);
    q.born = p.born;
    q.born.args = [q.born.args[0], { ...q.born.args[1], wave }];
    return q;
  };
  API.lathe = (name, profile, o = {}) => {
    const { wave, smooth, ...rest } = o;
    if (smooth !== undefined) {
      if (rest.curve !== undefined && rest.curve !== smooth) throw new Error("lathe smooth and curve are aliases. Specify only one");
      rest.curve = smooth;
      o = { ...rest, wave };
    }
    const p = spun(name, profile, rest);
    if (!wave) return p;
    K.all.splice(K.all.indexOf(p), 1);
    return waved(name, p, wave, o);
  };

  const DOTS = 5000;
  API.surface = (...args) => {
    const name = typeof args[0] === "string" ? args.shift() : "surface", { fn, u = 48, v = 24, closeU = false, closeV = false, cap = false, thick, ...more } = args[0] ?? {}, who = "surface “" + name + "”";
    if (typeof fn !== "function") throw new Error(who + " requires fn: (u, v) => [x, y, z] with u and v from 0 to 1");
    if (![u, v].every((x) => Number.isInteger(x) && x >= 2) || u * v > DOTS * 40) throw new Error(who + " u and v must be integer grid counts of at least 2, with product at most 200000");
    const cols = closeU ? u : u + 1, rows = closeV ? v : v + 1, pos = [];
    for (let j = 0; j < rows; j++) for (let i = 0; i < cols; i++) {
      const p = fn(i / u, j / v);
      if (!Array.isArray(p) || p.length !== 3 || !p.every(Number.isFinite)) throw new Error(who + " fn(" + (i / u).toFixed(3) + ", " + (j / v).toFixed(3) + ") must return [x, y, z], got " + K.lit(p));
      pos.push(p);
    }
    const at = (i, j) => (j % rows) * cols + i % cols, tris = [];
    for (let j = 0; j < v; j++) for (let i = 0; i < u; i++) tris.push([at(i, j), at(i + 1, j), at(i, j + 1)], [at(i, j + 1), at(i + 1, j), at(i + 1, j + 1)]);
    if (cap) {
      if (!closeU) throw new Error(who + " cap closes the two v ends. Set closeU: true to form a loop first");
      for (const [j, turn] of [[0, 1], [v, 0]]) {
        const ring = Array.from({ length: u }, (_, i) => at(i, j)), c = V.mul(ring.reduce((s, i) => V.add(s, pos[i]), [0, 0, 0]), 1 / u), k = pos.push(c) - 1;
        ring.forEach((a, i) => { const b = ring[(i + 1) % u]; tris.push(turn ? [k, b, a] : [k, a, b]); });
      }
    }
    const far = Math.max(...[0, 1, 2].map((k) => pos.reduce((m, p) => Math.max(m, p[k]), -Infinity) - pos.reduce((m, p) => Math.min(m, p[k]), Infinity)));
    let mesh = welded(pos, tris, Math.max(far * 1e-7, 1e-9));
    const shut = cap || closeU && closeV, wide = thick !== undefined && !shut;
    if (wide) mesh = shelled(mesh, thick, who);
    if (shut || wide) mesh.tris = outward(mesh.pos, mesh.tris);
    const p = API.solid(name, mesh, { crease: 40, ...more });
    if (!shut && !wide) p.redo = [...p.redo.slice(0, 2), true];
    return p;
  };
  const shelled = ({ pos, tris }, thick, who) => {
    if (!(thick > 0)) throw new Error(who + " thick must be positive (meters)");
    const nrm = pos.map(() => [0, 0, 0]), edges = new Map(), n = pos.length;
    for (const t of tris) {
      const k = V.cross(V.sub(pos[t[1]], pos[t[0]]), V.sub(pos[t[2]], pos[t[0]]));
      t.forEach((i, j) => { nrm[i] = V.add(nrm[i], k); edges.set(i + "," + t[(j + 1) % 3], [i, t[(j + 1) % 3]]); });
    }
    const rim = [...edges.values()].filter(([a, b]) => !edges.has(b + "," + a));
    return { pos: [...pos, ...pos.map((p, i) => V.sub(p, V.mul(V.norm(nrm[i]), thick)))], tris: [...tris, ...tris.map(([a, b, c]) => [a + n, c + n, b + n]), ...rim.flatMap(([a, b]) => [[a, a + n, b], [b, a + n, b + n]])] };
  };

  const arc = (cx, cy, r, from, to, n = 10) => Array.from({ length: n + 1 }, (_, i) => { const a = from + (to - from) * i / n; return [cx + r * API.cosd(a), cy + r * API.sind(a)]; });
  const FORMS = {
    chamfer: () => [[0, 0], [1, 0], [1, 0.45], [0.45, 1], [0, 1]],
    step: () => [[0, 0], [1, 0], [1, 0.34], [0.66, 0.34], [0.66, 0.67], [0.33, 0.67], [0.33, 1], [0, 1]],
    ovolo: () => [[0, 0], [1, 0], [1, 0.12], ...arc(0.12, 0.12, 0.76, 0, 90), [0.12, 1], [0, 1]],
    cove: () => [[0, 0], [1, 0], [1, 0.14], ...arc(1, 1, 0.86, 270, 180), [0.14, 1], [0, 1]],
    fillet: () => [[0, 0], [1, 0], ...arc(1, 1, 1, 270, 180), [0, 1]],
    bullnose: () => [[0, 0], ...arc(0.5, 0.5, 0.5, -90, 90, 16), [0, 1]],
    bead: () => [[0, 0], [1, 0], [1, 0.2], ...arc(0.55, 0.55, 0.35, -90, 180, 18), [0.2, 1], [0, 1]],
    astragal: () => [[0, 0], [0.62, 0], [0.62, 0.16], ...arc(0.62, 0.5, 0.34, -90, 90, 14), [0.62, 1], [0, 1]],
    scotia: () => [[0, 0], [1, 0], [1, 0.12], ...arc(1, 0.52, 0.4, 270, 180, 8), ...arc(0.9, 0.52, 0.3, 180, 100, 6), [0.6, 0.9], [0.6, 1], [0, 1]],
    ogee: () => [[0, 0], [1, 0], [1, 0.1], ...arc(0.55, 0.1, 0.4, 0, 90, 9), ...arc(0.55, 0.9, 0.4, 270, 180, 9), [0.15, 1], [0, 1]],
  };
  const clean = (l) => l.filter((p, i) => { const q = l[(i + 1) % l.length]; return Math.hypot(p[0] - q[0], p[1] - q[1]) > 1e-6; });
  API.profile = (form, s = 1) => {
    if (!FORMS[form]) throw new Error("Unknown profile " + form + ". Options: " + Object.keys(FORMS).join(", "));
    const [w, h] = Array.isArray(s) ? s : [s, s];
    if (!(w > 0 && h > 0)) throw new Error("profile size must be an edge length in meters or [width, height]");
    return clean(FORMS[form]()).map(([x, y]) => [x * w, y * h]);
  };
  API.sweep = (...args) => {
    const name = typeof args[0] === "string" ? args.shift() : "sweep", o = args.length > 1 ? { path: args[0], ...args[1] } : args[0] ?? {}, { path: way, profile: form = "ogee", size: s, loop, ...more } = o, who = "sweep “" + name + "”", path = typeof way === "function" ? way() : way;
    const ring = K.isContour(path), l = Array.isArray(path) ? path : path?.points;
    if (!Array.isArray(l) || l.length < 2) throw new Error(who + " path requires points, door.outline(\"front\") or .edge(\"front\")");
    const pts = l.map((p) => (p instanceof K.Spot || p instanceof K.Point ? K.glance(() => p.find(null).p) : p?.point ?? p)), same = pts.length > 3 && V.len(V.sub(pts[0], pts.at(-1))) < 1e-6;
    let section = typeof form === "string" ? API.profile(form, s ?? 0.02) : form;
    if (typeof form !== "string" && s !== undefined) {
      const flat = form.map((d) => (Array.isArray(d) ? d : d.at)), [w, h] = [0, 1].map((k) => size(flat.map((d) => d[k]))), k = Array.isArray(s) ? [s[0] / w, s[1] / h] : [s / Math.max(w, h), s / Math.max(w, h)];
      section = form.map((d) => (Array.isArray(d) ? [d[0] * k[0], d[1] * k[1]] : { ...d, at: [d.at[0] * k[0], d.at[1] * k[1]], round: d.round && d.round * Math.min(...k) }));
    }
    return API.tube(name, same ? pts.slice(0, -1) : pts, { ...more, section, loop: loop ?? (ring || same) });
  };
  const plainRim = (p, side) => {
    const q = K.core(p), d = K.WORDS[side], k = d.findIndex(Boolean), s = d[k];
    if (q !== p && (q.how || p.spec.steps?.length) || p.stretch.some((x) => x !== 1)) return null;
    if (q.kind === "box") {
      const h = q.spec.size.map((x) => x / 2), [u, v] = K.tangent(d), at = (a, b) => [0, 1, 2].map((i) => (i === k ? s * h[i] : (u[i] * a + v[i] * b) * h[i]));
      return [at(1, -1), at(1, 1), at(-1, 1), at(-1, -1)];
    }
    if (q.kind === "extrude" && k === 2) return q.spec.outline.map(([x, y]) => [x, y, s * q.spec.depth / 2]);
    if (q.kind === "cylinder" && k === 1) { const r = s > 0 ? q.spec.r_top : q.spec.r; return r > 0 ? Array.from({ length: 64 }, (_, i) => [r * API.sind(i * 5.625), s * q.spec.h / 2, r * API.cosd(i * 5.625)]) : null; }
    return null;
  };
  const rimOf = (p, side = "front") => {
    if (!K.WORDS[side]) throw new Error(K.say(p) + " outline requires a face: front, back, left, right, top or bottom");
    const l = plainRim(p, side);
    if (!l) return p.edge(side).offset(0);
    const f = K.glance(() => p.world()), pts = l.map((p) => K.Fr.point(f, p)), n = V.norm(K.Fr.dir(f, K.WORDS[side]));
    const area = pts.reduce((a, p, i) => V.add(a, V.cross(p, pts[(i + 1) % pts.length])), [0, 0, 0]);
    return K.contour(V.dot(area, n) < 0 ? pts.reverse() : pts);
  };
  Object.defineProperty(Piece.prototype, "outline", { get() { return (side) => rimOf(this, side); } });

  const stitch = (a, b) => {
    const out = [], n = a.length, m = b.length;
    let i = 0, j = 0;
    while (i < n || j < m) {
      if (j >= m || i < n && (i + 1) / n <= (j + 1) / m) out.push([a[i % n], a[(i + 1) % n], b[j % m]]), i++;
      else out.push([a[i % n], b[(j + 1) % m], b[j % m]]), j++;
    }
    return out;
  };
  const circle = (n, r, y, turn = 0) => Array.from({ length: n }, (_, i) => [r * API.sind((i + turn) * 360 / n), y, r * API.cosd((i + turn) * 360 / n)]);
  const block = (x, z, c, y) => [[x - c, z], [x, z - c], [x, -z + c], [x - c, -z], [-x + c, -z], [-x, -z + c], [-x, z - c], [-x + c, z]].map(([a, b]) => [a, y, b]);
  const CUTS = {
    brilliant: () => [[[0, 0.33, 0]], circle(8, 0.55, 0.33), circle(8, 0.8, 0.2, 0.5), circle(16, 1, 0.03), circle(16, 1, -0.03), circle(8, 0.52, -0.46, 0.5), [[0, -0.86, 0]]],
    rose: () => [[[0, 0.62, 0]], circle(6, 0.5, 0.45), circle(12, 0.86, 0.2), circle(12, 1, 0), [[0, 0, 0]]],
    emerald: () => [[[0, 0.28, 0]], block(0.52, 0.8, 0.14, 0.28), block(0.62, 0.92, 0.17, 0.17), block(0.7, 1, 0.2, 0.03), block(0.7, 1, 0.2, -0.03), block(0.5, 0.78, 0.15, -0.28), block(0.2, 0.5, 0.06, -0.52), [[0, -0.6, 0]]],
    princess: () => [[[0, 0.26, 0]], block(0.6, 0.6, 0.02, 0.26), block(0.92, 0.92, 0.02, 0.04), block(0.92, 0.92, 0.02, -0.04), block(0.45, 0.45, 0.02, -0.5), [[0, -0.92, 0]]],
  };
  API.gem = (...args) => {
    const name = typeof args[0] === "string" ? args.shift() : "gem", { radius, cut = "brilliant", color, ...more } = args[0] ?? {};
    if (!CUTS[cut]) throw new Error("gem cut must be one of " + Object.keys(CUTS).join(", "));
    if (!(radius > 0)) throw new Error("gem “" + name + "” requires radius at the girdle (meters)");
    const pos = [], rings = CUTS[cut]().map((l) => l.map((p) => pos.push(V.mul(p, radius)) - 1)), tris = [];
    rings.slice(1).forEach((b, i) => {
      const a = rings[i];
      if (a.length === 1) b.forEach((x, j) => tris.push([a[0], x, b[(j + 1) % b.length]]));
      else if (b.length === 1) a.forEach((x, j) => tris.push([x, b[0], a[(j + 1) % a.length]]));
      else tris.push(...stitch(b, a));
    });
    return API.solid(name, { pos, tris: facing(pos, tris) }, { crease: 1, mat: API.mat.gem({ ...(color ? { color } : {}) }), ...more });
  };
  const facing = (pos, tris) => tris.map(([a, b, c]) => { const n = V.cross(V.sub(pos[b], pos[a]), V.sub(pos[c], pos[a])), m = V.mul(V.add(V.add(pos[a], pos[b]), pos[c]), 1 / 3); return V.dot(n, m) < 0 ? [a, c, b] : [a, b, c]; });
  K.weld = welded;
  K.outward = outward;
  K.upright = Y;
})();
