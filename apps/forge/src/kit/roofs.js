"use strict";
(() => {
  const { V, Fr, X, Y, Z } = K;
  const neg = (v) => V.mul(v, -1), m2 = (v) => +v.toFixed(2) + " m";
  const lie = (p, at = [0, 0, 0], m) => Object.assign(p, { how: (_, f) => ({ ...f, t: at, ...(m && { m }) }) });
  const WALL = { color: "#e6dfd2", rough: 0.85 }, TILE = { color: "#8c4634", rough: 0.8 }, ZINC = { color: "#8f979c", metal: 0.9, rough: 0.4 };
  const near = (a, b) => Math.abs(a - b) < 2e-3;

  const outline = (asm, r, box) => {
    const w = asm.world(), loops = r.ends.flatMap((p) => {
      const f = p.seen(asm), top = f.t[1] + f.s * p.sup(Fr.dirBack(f, Y)), low = f.t[1] - f.s * p.sup(Fr.dirBack(f, neg(Y)));
      return p.section({ axis: "y", at: Fr.point(w, [0, top - Math.min(0.02, (top - low) * 0.2), 0])[1] }).loops.map((l) => l.map(([x, z]) => { const q = Fr.pointBack(w, [x, 0, z]); return [q[0], q[2]]; }));
    }).filter((l) => l.length > 2);
    const flat = loops.every((l) => l.every((p, i) => { const q = l[(i + 1) % l.length], d = [Math.abs(p[0] - q[0]), Math.abs(p[1] - q[1])]; return Math.min(...d) < 2e-3 || Math.max(...d) < 0.03; }));
    const grid = [0, 1].map((k) => loops.flatMap((l) => l.map((p) => p[k])).sort((a, b) => a - b).filter((v, i, l) => !i || v - l[i - 1] > 2e-3)), n = grid.map((g) => g.length - 1);
    if (!flat || n.some((c) => c < 1 || c > 60)) return { odd: !flat, rects: [box] };
    const inside = (x, y) => loops.reduce((s, l) => s !== l.reduce((t, a, i) => { const b = l[(i + 1) % l.length]; return a[1] > y !== b[1] > y && x < a[0] + (y - a[1]) / (b[1] - a[1]) * (b[0] - a[0]) ? !t : t; }, false) , false);
    const wall = Array.from({ length: n[0] }, (_, i) => Array.from({ length: n[1] }, (_, j) => loops.some((l) => l.reduce((t, a, k) => { const b = l[(k + 1) % l.length], x = (grid[0][i] + grid[0][i + 1]) / 2, y = (grid[1][j] + grid[1][j + 1]) / 2; return a[1] > y !== b[1] > y && x < a[0] + (y - a[1]) / (b[1] - a[1]) * (b[0] - a[0]) ? !t : t; }, false)) && (r.ends.length > 1 || inside((grid[0][i] + grid[0][i + 1]) / 2, (grid[1][j] + grid[1][j + 1]) / 2))));
    const out = wall.map((c) => c.map(() => false)), todo = [];
    const visit = (i, j) => { if (i >= 0 && j >= 0 && i < n[0] && j < n[1] && !wall[i][j] && !out[i][j]) { out[i][j] = true; todo.push([i, j]); } };
    for (let i = 0; i < n[0]; i++) { visit(i, 0); visit(i, n[1] - 1); }
    for (let j = 0; j < n[1]; j++) { visit(0, j); visit(n[0] - 1, j); }
    while (todo.length) { const [i, j] = todo.pop(); [[i + 1, j], [i - 1, j], [i, j + 1], [i, j - 1]].forEach(([a, b]) => visit(a, b)); }
    const full = out.map((c) => c.map((v) => !v)), area = (i, j) => (grid[0][i + 1] - grid[0][i]) * (grid[1][j + 1] - grid[1][j]);
    let sum = 0, thin = 0;
    full.forEach((c, i) => c.forEach((v, j) => { if (v) { sum += area(i, j); thin += wall[i][j] ? area(i, j) : 0; } }));
    if (thin > sum * 0.98 && sum < (box[1] - box[0]) * (box[3] - box[2]) * 0.45) return { rects: [box] };
    const big = [];
    for (let i0 = 0; i0 < n[0]; i0++) for (let j0 = 0; j0 < n[1]; j0++) if (full[i0][j0]) {
      let j1 = n[1];
      for (let i1 = i0; i1 < n[0] && full[i1][j0]; i1++) {
        let j = j0;
        while (j < j1 && full[i1][j]) j++;
        j1 = j;
        big.push({ cells: [i0, i1 + 1, j0, j1], rect: [grid[0][i0], grid[0][i1 + 1], grid[1][j0], grid[1][j1]] });
      }
    }
    const size = ({ rect: [a, b, c, d] }) => (b - a) * (d - c), left = full.map((c) => [...c]), rects = [];
    const fresh = ({ cells: [a, b, c, d] }) => { let s = 0; for (let i = a; i < b; i++) for (let j = c; j < d; j++) s += left[i][j] ? area(i, j) : 0; return s; };
    while (rects.length < 8) {
      const best = big.map((q) => [fresh(q), q]).sort((p, q) => q[0] - p[0] || size(q[1]) - size(p[1]))[0];
      if (!best || best[0] < sum * 0.01) break;
      const own = big.filter((q) => fresh(q) >= best[0] - 1e-9).sort((p, q) => size(q) - size(p))[0], [a, b, c, d] = own.cells;
      rects.push(own.rect);
      for (let i = a; i < b; i++) for (let j = c; j < d; j++) left[i][j] = false;
    }
    return { rects };
  };

  const shed = ({ half, a, z, ends, eave, verge, k, tall, low, deep = 0, more = 0 }) => {
    const b = half + eave, zs = ends.map((g, i) => { const s = i ? 1 : -1; return z[i] + s * (g ? verge + more : eave); }), top = -eave * k + tall, peak = half * k + tall, rx = ends.map((g, i) => zs[i] + (g ? 0 : (i ? -1 : 1) * b));
    if (rx[0] > rx[1]) rx.fill(ends[0] === ends[1] ? (rx[0] + rx[1]) / 2 : ends[0] ? zs[0] : zs[1]);
    const rim = (y) => [[-b, y, zs[0]], [b, y, zs[0]], [b, y, zs[1]], [-b, y, zs[1]]], pos = [...rim(low - deep), ...rim(top), [0, peak, rx[0]], [0, peak, rx[1]]], quad = (p, q, r, s) => [p, q, r, p, r, s];
    const tris = [...quad(0, 1, 2, 3), ...quad(0, 4, 5, 1), ...quad(1, 5, 6, 2), ...quad(2, 6, 7, 3), ...quad(3, 7, 4, 0), 4, 8, 5, 6, 9, 7, ...quad(5, 8, 9, 6), ...quad(7, 9, 8, 4)];
    return lie(API.solid("坡", { pos, tris }), a.t, a.m);
  };
  const cups = (seg, { low, r, mat }) => {
    const long = V.len(V.sub(seg.b, seg.a)), z = V.norm(V.sub(seg.b, seg.a)), x = V.cross(Y, z), s = V.dot(x, seg.out) > 0 ? 1 : -1, mid = V.mul(V.add(seg.a, seg.b), 0.5);
    const arc = (q, from, to) => Array.from({ length: 13 }, (_, i) => { const a = from + (to - from) * i / 12; return [s * r + q * API.cosd(a), q * API.sind(a)]; });
    const parts = [lie(API.plate("槽" + "一二三四五六七八九十"[seg.nth % 10], [...arc(r, 180, 360), ...arc(r - 0.003, 360, 180)], { depth: long, round: 0 }).look(mat)), ...[1, -1].map((e) => lie(API.plate("堵头", arc(r, 180, 360), { depth: 0.003, round: 0 }).look(mat), [0, 0, e * (long / 2 + 0.0015)])), ...(long > 0.8 ? [1, -1] : [0]).map((e) => Object.assign(API.cyl("落水斗", { radius: r * 0.62, height: 0.07 }).look(mat).center([s * r, -r - 0.03, e * (long / 2 - 0.16)]), { mouth: true }))];
    return lie(API.group("檐沟", parts), [mid[0], low, mid[2]], [x, Y, z]);
  };
  const valley = ({ at, dir, long, y, k, mat }) => {
    const s = 0.09, lift = 0.004, row = (t) => [[t, 0, 0], [t + s, s, 0], [t, s, 1]].map(([u, more, side], i) => { const [a, b] = i === 1 ? [t + s, t] : i === 2 ? [t, t + s] : [t, t]; return [at[0] + dir[0] * a, y + k * (i ? t + s : t) + lift, at[1] + dir[1] * b]; });
    const [p, q] = [row(0), row(long)], up = [...p, ...q], pos = [...up.map((v) => V.sub(v, [0, 0.003, 0])), ...up], flip = dir[0] * dir[1] < 0, tris = [];
    const quad = (a, b, c, d) => tris.push(...(flip ? [a, c, b, a, d, c] : [a, b, c, a, c, d]));
    quad(6, 9, 10, 7); quad(6, 8, 11, 9); quad(0, 1, 4, 3); quad(0, 3, 5, 2); quad(1, 7, 10, 4); quad(2, 5, 11, 8);
    quad(0, 6, 7, 1); quad(0, 2, 8, 6); quad(3, 4, 10, 9); quad(3, 9, 11, 5);
    return lie(API.solid("斜沟", { pos, tris }).look(mat));
  };

  K.roofs = ({ name, rects, along, pitch, eave, verge, thick, shape, wall, gutter, mat = TILE, gable = WALL }) => {
    const k = API.tand(pitch), tall = thick / API.cosd(pitch), parts = [], hip = shape === "hip", low = hip ? 0 : -eave * k, soffit = hip ? thick - (-eave * k + tall) : 0, valleys = [];
    if (shape === "flat") {
      parts.push(...rects.map(([a, b, c, d]) => lie(API.box("屋面", [b - a + eave * 2, thick, d - c + eave * 2]), [(a + b) / 2, thick / 2, (c + d) / 2])));
      const all = parts.length > 1 ? API.union("屋面", parts.splice(0)) : parts.pop();
      return { piece: API.group(name, [all.look(mat)]), ridges: 0, valleys: 0, peak: thick };
    }
    const bars = rects.map((q) => { const [w, d] = [q[1] - q[0], q[3] - q[2]], x = rects.length > 1 || along === undefined ? w > d + 1e-6 || Math.abs(w - d) <= 1e-6 && along !== "front" && along !== "back" : hip ? w >= d : along === "left" || along === "right"; return { q, x, half: (x ? d : w) / 2, a: { m: x ? Fr.basis(Y, X) : Fr.ID.m, t: [(q[0] + q[1]) / 2, 0, (q[2] + q[3]) / 2] }, z: [-(x ? w : d) / 2, (x ? w : d) / 2] }; });
    const covers = (q, x, z) => x > q[0] + 1e-3 && x < q[1] - 1e-3 && z > q[2] + 1e-3 && z < q[3] - 1e-3;
    for (const b of bars) b.ends = [0, 1].map((i) => { const s = i ? 1 : -1, p = V.add(b.a.t, V.mul(b.a.m[2], b.z[i] - s * Math.min(0.3, b.half / 2))), side = V.mul(b.a.m[0], b.half * 0.98); return !hip && !bars.some((o) => o !== b && [1, 0, -1].some((e) => { const c = V.add(p, V.mul(side, e)); return covers(o.q, c[0], c[2]); })); });
    const how = { eave, verge, k, tall, low };
    const peel = (b, more) => shed({ ...b, ...how, ...more });
    if (hip) parts.push((bars.length > 1 ? API.union("屋面", bars.map((b) => peel(b, { tall: thick + eave * k }))) : peel(bars[0], { tall: thick + eave * k }).named("屋面")).look(mat));
    else {
      parts.push(API.subtract("屋面", bars.length > 1 ? API.union("外", bars.map((b) => peel(b))) : peel(bars[0]), bars.map((b) => peel(b, { tall: 0, deep: 1, more: 0.1 }))).look(mat));
      for (const b of bars) b.ends.forEach((g, i) => g && parts.push(lie(API.plate("山墙", [[-b.half, 0], [b.half, 0], [0, b.half * k]], { depth: wall, round: 0 }).look(gable), V.add(b.a.t, V.mul(b.a.m[2], b.z[i] - (i ? 1 : -1) * wall / 2)), b.a.m)));
    }
    const rise = hip ? thick : -eave * k + tall, lip = hip ? thick * 0.5 : -eave * k + tall * 0.35, xs = [...new Set(rects.flatMap((q) => [q[0], q[1]]))].sort((a, b) => a - b), zs = [...new Set(rects.flatMap((q) => [q[2], q[3]]))].sort((a, b) => a - b), solidAt = (x, z) => rects.some((q) => covers(q, x, z));
    const eps = 0.01, corner = (x, z) => [[1, 1], [1, -1], [-1, 1], [-1, -1]].filter(([i, j]) => solidAt(x + i * eps, z + j * eps));
    for (const x of xs) for (const z of zs) {
      const c = corner(x, z);
      if (c.length !== 3) continue;
      const gone = [[1, 1], [1, -1], [-1, 1], [-1, -1]].find((q) => !c.some((p) => p[0] === q[0] && p[1] === q[1])), dir = [-gone[0], -gone[1]], reach = Math.min(...bars.filter((b) => covers([b.q[0] - 1e-2, b.q[1] + 1e-2, b.q[2] - 1e-2, b.q[3] + 1e-2], x, z)).map((b) => b.half));
      valleys.push(valley({ at: [x + gone[0] * eave, z + gone[1] * eave], dir, long: eave + reach - 0.09, y: rise, k, mat: ZINC }));
    }
    parts.push(...valleys);
    if (gutter) {
      const segs = [], ended = (x, z, d) => !hip && bars.some((b) => b.ends.some((g, i) => { if (!g) return false; const c = V.add(b.a.t, V.mul(b.a.m[2], b.z[i])), n = V.mul(b.a.m[2], i ? 1 : -1); return V.dot(n, d) > 0.9 && near(V.dot([x, 0, z], n), V.dot(c, n)) && Math.abs(V.dot(V.sub([x, 0, z], c), b.a.m[0])) < b.half; }));
      const scan = (us, vs, put, d) => us.forEach((u) => { let from = null; for (let i = 0; i < vs.length; i++) { const mid = i < vs.length - 1 && (vs[i] + vs[i + 1]) / 2, p = mid !== false && put(u, mid), on = p && solidAt(p[0] - d[0] * eps, p[2] - d[2] * eps) && !solidAt(p[0] + d[0] * eps, p[2] + d[2] * eps) && !ended(p[0], p[2], d); if (on && from === null) from = vs[i]; if (!on && from !== null) { segs.push({ from: put(u, from), to: put(u, vs[i]), d }); from = null; } } });
      for (const s of [1, -1]) { scan(xs, zs, (u, v) => [u, 0, v], [s, 0, 0]); scan(zs, xs, (u, v) => [v, 0, u], [0, 0, s]); }
      for (const [nth, { from, to, d }] of segs.entries()) {
        const t = V.norm(V.sub(to, from)), grow = (p, o) => { const c = corner(p[0], p[2]).length, side = V.add(p, V.mul(d, -0.05)); return c === 3 ? -eave - gutter * 2 - 0.004 : ended(side[0], side[2], o) ? verge : eave; };
        const [a, b] = [V.add(from, V.mul(t, -grow(from, neg(t)))), V.add(to, V.mul(t, grow(to, t)))];
        if (V.dot(V.sub(b, a), t) > 0.3) parts.push(cups({ a: V.add(a, V.mul(d, eave)), b: V.add(b, V.mul(d, eave)), out: d, nth }, { low: lip, r: gutter, mat: ZINC }));
      }
    }
    const mouths = parts.filter((p) => p.name === "檐沟").flatMap((g) => g.kids.filter((c) => c.mouth));
    return { piece: API.group(name, parts, mouths.length ? { spots: Object.fromEntries(mouths.map((p, i) => ["落水口#" + (i + 1), p.bottom])) } : {}), ridges: bars.length, valleys: valleys.length, peak: Math.max(...bars.map((b) => b.half)) * k + (hip ? thick + eave * k : tall) };
  };

  K.roof = (asm, r) => {
    const bad = (t) => K.badRule(asm, r, t), num = (k, dflt, least) => K.numOf(asm, r, k, dflt, least), told = [];
    const size = [X, Y, Z].map((d) => [neg(d), d].map((e) => Math.max(...r.ends.map((p) => { const f = p.seen(asm); return V.dot(f.t, e) + f.s * p.sup(Fr.dirBack(f, e)); })))), box = [-size[0][0], size[0][1], -size[2][0], size[2][1]], top = size[1][1];
    if (r.along !== undefined && !["left", "right", "front", "back"].includes(r.along)) bad("along specifies the ridge direction: left, right, front or back");
    const shape = r.shape ?? "gable", pitch = shape === "flat" ? 0 : num("pitch", 32, 1), eave = num("eave", 0.4), thick = num("thick", 0.14, 0.001);
    if (!["gable", "hip", "flat"].includes(shape)) bad("shape must be gable, hip or flat");
    if (pitch > 75) bad("pitch cannot exceed 75 degrees");
    const { rects, odd } = outline(asm, r, box);
    if (odd) told.push("Only axis-aligned plans are supported. Using a single roof over the bounding rectangle");
    const s = { name: r.name ?? "屋顶", rects, along: r.along, pitch, eave, verge: num("verge", shape === "gable" ? 0.25 : eave), thick, shape, wall: num("wall", 0.2, 0.01), gutter: r.gutter, ...(r.mat && { mat: r.mat }), ...(r.gable && { gable: r.gable }) };
    const got = r.make ? { piece: r.make({ ...s, span: Math.min(box[1] - box[0], box[3] - box[2]), long: Math.max(box[1] - box[0], box[3] - box[2]) }) } : K.roofs(s), k = API.tand(pitch);
    return { piece: got.piece, frame: { ...Fr.ID, t: [0, top, 0] }, told, note: (rects.length > 1 ? rects.length + " ridges, " + (got.valleys ?? 0) + " valleys, " : "") + "eave height " + m2(top - (shape === "gable" ? eave * k : 0)) + (pitch && got.peak ? ", ridge height " + m2(top + got.peak) + ", pitch " + pitch + " degrees" : "") };
  };
})();
