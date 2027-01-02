struct U { lo: vec4i, dims: vec4u, many: vec4u, size: vec4f, out: vec4u, sink: vec4f }

@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var<storage, read> parts: array<vec4f>;
@group(0) @binding(2) var<storage, read> spot: array<u32>;
@group(0) @binding(3) var<storage, read> blocks: array<vec4i>;
@group(0) @binding(4) var<storage, read_write> field: array<atomic<i32>>;
@group(0) @binding(5) var<storage, read_write> far: array<f32>;
@group(0) @binding(6) var<storage, read_write> pace: array<vec2u>;
@group(0) @binding(7) var<storage, read_write> cells: array<u32>;
@group(0) @binding(8) var<storage, read_write> faces: array<u32>;
@group(0) @binding(9) var<storage, read_write> pos: array<vec4f>;
@group(0) @binding(10) var<storage, read_write> way: array<vec4f>;
@group(0) @binding(11) var<storage, read_write> nrm: array<vec4f>;
@group(0) @binding(12) var<storage, read_write> tris: array<u32>;
@group(0) @binding(13) var<storage, read_write> sums: array<atomic<i32>>;
@group(0) @binding(14) var<storage, read> total: array<u32>;
@group(0) @binding(15) var<storage, read_write> out_pos: array<vec4f>;
@group(0) @binding(16) var<storage, read_write> out_nrm: array<vec4f>;
@group(0) @binding(17) var<storage, read_write> out_way: array<vec4f>;

const ONE = 2097152.0;
const FINE = 1048576.0;
const B = 8;

fn block_at(at: vec3i) -> u32 {
    let q = at - u.lo.xyz;
    if any(q < vec3i(0)) || any(q >= vec3i(u.dims.xyz)) {
        return 0u;
    }
    return spot[(u32(q.x) * u.dims.y + u32(q.y)) * u.dims.z + u32(q.z)];
}

fn inner(o: vec3i) -> u32 {
    return u32((o.z * B + o.y) * B + o.x);
}

@compute @workgroup_size(64)
fn splat(@builtin(global_invocation_id) id: vec3u) {
    let i = id.x;
    if i >= u.many.x {
        return;
    }
    let p = parts[i * 2u];
    let v = parts[i * 2u + 1u].xyz;
    let reach = u.size.z;
    let cell = u.size.y;
    let lo = vec3i(ceil((p.xyz - reach) / cell));
    let hi = vec3i(floor((p.xyz + reach) / cell));
    for (var z = lo.z; z <= hi.z; z++) {
        for (var y = lo.y; y <= hi.y; y++) {
            for (var x = lo.x; x <= hi.x; x++) {
                let n = vec3i(x, y, z);
                let way = (p.xyz - vec3f(n) * cell) / reach;
                let s = dot(way, way);
                if s >= 1.0 {
                    continue;
                }
                let k = block_at(vec3i(x >> 3u, y >> 3u, z >> 3u));
                if k <= u.many.z || k > u.many.z + u.many.w {
                    continue;
                }
                let t = 1.0 - s;
                let g = t * t * t;
                let at = ((k - 1u - u.many.z) * 512u + inner(n & vec3i(7))) * 8u;
                atomicAdd(&field[at], i32(round(g * ONE)));
                atomicAdd(&field[at + 1u], i32(round(way.x * g * ONE)));
                atomicAdd(&field[at + 2u], i32(round(way.y * g * ONE)));
                atomicAdd(&field[at + 3u], i32(round(way.z * g * ONE)));
                atomicAdd(&field[at + 4u], i32(round(p.w / u.size.x * g * ONE)));
                if u.out.w != 0u {
                    atomicAdd(&field[at + 5u], i32(round(v.x / u.size.w * g * ONE)));
                    atomicAdd(&field[at + 6u], i32(round(v.y / u.size.w * g * ONE)));
                    atomicAdd(&field[at + 7u], i32(round(v.z / u.size.w * g * ONE)));
                }
            }
        }
    }
}

fn lin(id: vec3u, n: vec3u) -> u32 {
    return id.x + id.y * n.x * 64u;
}

@compute @workgroup_size(64)
fn resolve(@builtin(global_invocation_id) id: vec3u, @builtin(num_workgroups) n: vec3u) {
    let i = lin(id, n);
    if i >= u.many.w * 512u {
        return;
    }
    let at = i * 8u;
    let w = f32(atomicLoad(&field[at])) / ONE;
    let to = u.many.z * 512u + i;
    var f = u.size.x * 2.0;
    var v = vec3f(0.0);
    if w > 1e-6 {
        let c = vec3f(f32(atomicLoad(&field[at + 1u])), f32(atomicLoad(&field[at + 2u])), f32(atomicLoad(&field[at + 3u]))) / ONE;
        f = length(c) / w * u.size.z - f32(atomicLoad(&field[at + 4u])) / ONE / w * u.size.x;
        v = vec3f(f32(atomicLoad(&field[at + 5u])), f32(atomicLoad(&field[at + 6u])), f32(atomicLoad(&field[at + 7u]))) / (ONE * w) * u.size.w;
    }
    far[to] = f;
    if u.out.w != 0u {
        pace[to] = vec2u(pack2x16float(v.xy), pack2x16float(vec2f(v.z, 0.0)));
    }
}

fn node(b: u32, o: vec3i) -> u32 {
    if all(o < vec3i(B)) && all(o >= vec3i(0)) {
        return b * 512u + inner(o) + 1u;
    }
    let k = block_at(blocks[b].xyz + vec3i(o.x >> 3u, o.y >> 3u, o.z >> 3u));
    if k == 0u {
        return 0u;
    }
    return (k - 1u) * 512u + inner(o & vec3i(7)) + 1u;
}

fn level(b: u32, o: vec3i) -> f32 {
    let k = node(b, o);
    if k == 0u {
        return u.size.x * 2.0;
    }
    return far[k - 1u];
}

fn place(i: u32) -> vec3i {
    let k = i % 512u;
    return vec3i(i32(k % 8u), i32(k / 8u % 8u), i32(k / 64u));
}

fn step_of(a: u32) -> vec3i {
    return vec3i(i32(a == 0u), i32(a == 1u), i32(a == 2u));
}

fn corner(i: u32) -> vec3i {
    return vec3i(i32(i & 1u), i32((i >> 1u) & 1u), i32(i >> 2u));
}

@compute @workgroup_size(64)
fn count(@builtin(global_invocation_id) id: vec3u, @builtin(num_workgroups) n: vec3u) {
    let i = lin(id, n);
    if i >= u.many.y * 512u {
        return;
    }
    let b = i / 512u;
    let o = place(i);
    var inside = 0u;
    for (var k = 0u; k < 8u; k++) {
        inside += u32(level(b, o + corner(k)) < 0.0);
    }
    cells[i] = u32(inside > 0u && inside < 8u);
    var many = 0u;
    let here = far[i] < 0.0;
    for (var a = 0u; a < 3u; a++) {
        if here == (level(b, o + step_of(a)) < 0.0) {
            continue;
        }
        let c = step_of((a + 1u) % 3u);
        let d = step_of((a + 2u) % 3u);
        if node(b, o - c) != 0u && node(b, o - c - d) != 0u && node(b, o - d) != 0u {
            many += 2u;
        }
    }
    faces[i] = many;
}

@compute @workgroup_size(64)
fn points(@builtin(global_invocation_id) id: vec3u, @builtin(num_workgroups) n: vec3u) {
    let i = lin(id, n);
    if i >= u.many.y * 512u {
        return;
    }
    let b = i / 512u;
    let o = place(i);
    var c: array<f32, 8>;
    var inside = 0u;
    for (var k = 0u; k < 8u; k++) {
        c[k] = level(b, o + corner(k));
        inside += u32(c[k] < 0.0);
    }
    if inside == 0u || inside == 8u || cells[i] >= u.out.z {
        return;
    }
    var ends = array<vec2u, 12>(vec2u(0u, 1u), vec2u(2u, 3u), vec2u(4u, 5u), vec2u(6u, 7u), vec2u(0u, 2u), vec2u(1u, 3u), vec2u(4u, 6u), vec2u(5u, 7u), vec2u(0u, 4u), vec2u(1u, 5u), vec2u(2u, 6u), vec2u(3u, 7u));
    var p = vec3f(0.0);
    var m = 0.0;
    for (var e = 0u; e < 12u; e++) {
        let x = c[ends[e].x];
        let y = c[ends[e].y];
        if (x < 0.0) != (y < 0.0) {
            p += mix(vec3f(corner(ends[e].x)), vec3f(corner(ends[e].y)), x / (x - y));
            m += 1.0;
        }
    }
    p /= m;
    pos[cells[i]] = vec4f((vec3f(blocks[b].xyz * B + o) + p) * u.size.y, 0.0);
    if u.out.w != 0u {
        var v = vec4f(0.0);
        for (var k = 0u; k < 8u; k++) {
            let q = node(b, o + corner(k));
            if q != 0u && far[q - 1u] < u.size.x * 1.9 {
                let w = mix(1.0 - p, p, vec3f(corner(k)));
                v += vec4f(unpack2x16float(pace[q - 1u].x), unpack2x16float(pace[q - 1u].y).x, 1.0) * (w.x * w.y * w.z + 1e-5);
            }
        }
        way[cells[i]] = vec4f(v.xyz / max(v.w, 1e-6), 0.0);
    }
}

@compute @workgroup_size(64)
fn weave(@builtin(global_invocation_id) id: vec3u, @builtin(num_workgroups) n: vec3u) {
    let i = lin(id, n);
    if i >= u.many.y * 512u {
        return;
    }
    let b = i / 512u;
    let o = place(i);
    var at = faces[i];
    let here = far[i] < 0.0;
    for (var a = 0u; a < 3u; a++) {
        if here == (level(b, o + step_of(a)) < 0.0) {
            continue;
        }
        let c = step_of((a + 1u) % 3u);
        let d = step_of((a + 2u) % 3u);
        let q = vec3u(node(b, o - c), node(b, o - c - d), node(b, o - d));
        if any(q == vec3u(0u)) {
            continue;
        }
        let p = cells[i];
        let v = vec3u(cells[q.x - 1u], cells[q.y - 1u], cells[q.z - 1u]);
        if at + 1u < u.out.z {
            let w = select(vec3u(v.z, v.y, v.x), v, here);
            tris[at * 3u] = p;
            tris[at * 3u + 1u] = w.x;
            tris[at * 3u + 2u] = w.y;
            tris[at * 3u + 3u] = p;
            tris[at * 3u + 4u] = w.y;
            tris[at * 3u + 5u] = w.z;
        }
        at += 2u;
    }
}

fn lay(i: u32, v: vec3f, w: f32) {
    atomicAdd(&sums[i * 4u], i32(round(v.x * FINE)));
    atomicAdd(&sums[i * 4u + 1u], i32(round(v.y * FINE)));
    atomicAdd(&sums[i * 4u + 2u], i32(round(v.z * FINE)));
    atomicAdd(&sums[i * 4u + 3u], i32(w));
}

fn gathered(i: u32) -> vec4f {
    return vec4f(vec3f(f32(atomicExchange(&sums[i * 4u], 0)), f32(atomicExchange(&sums[i * 4u + 1u], 0)), f32(atomicExchange(&sums[i * 4u + 2u], 0))) / FINE, f32(atomicExchange(&sums[i * 4u + 3u], 0)));
}

fn norm_or(v: vec3f, d: vec3f) -> vec3f {
    let l = length(v);
    if l > 1e-20 {
        return v / l;
    }
    return d;
}

@compute @workgroup_size(64)
fn lean(@builtin(global_invocation_id) id: vec3u, @builtin(num_workgroups) n: vec3u) {
    let t = lin(id, n);
    if t >= min(total[1], u.out.z) {
        return;
    }
    for (var k = 0u; k < 3u; k++) {
        let a = tris[t * 3u + k];
        let b = tris[t * 3u + (k + 1u) % 3u];
        let d = (pos[b].xyz - pos[a].xyz) / u.size.y;
        lay(a, d, 1.0);
        lay(b, -d, 1.0);
    }
}

@compute @workgroup_size(64)
fn ease(@builtin(global_invocation_id) id: vec3u, @builtin(num_workgroups) n: vec3u) {
    let i = lin(id, n);
    if i >= min(total[0], u.out.z) {
        return;
    }
    let s = gathered(i);
    if s.w > 0.0 {
        pos[i] = vec4f(pos[i].xyz + s.xyz / s.w * u.size.y * u.sink.w, 0.0);
    }
}

@compute @workgroup_size(64)
fn facing(@builtin(global_invocation_id) id: vec3u, @builtin(num_workgroups) n: vec3u) {
    let t = lin(id, n);
    if t >= min(total[1], u.out.z) {
        return;
    }
    let v = vec3u(tris[t * 3u], tris[t * 3u + 1u], tris[t * 3u + 2u]);
    var s: vec3f;
    if u.sink.w < 0.5 {
        s = cross((pos[v.y].xyz - pos[v.x].xyz) / u.size.y, (pos[v.z].xyz - pos[v.x].xyz) / u.size.y);
    } else {
        s = norm_or(nrm[v.x].xyz, vec3f(0.0, 1.0, 0.0)) + norm_or(nrm[v.y].xyz, vec3f(0.0, 1.0, 0.0)) + norm_or(nrm[v.z].xyz, vec3f(0.0, 1.0, 0.0));
    }
    lay(v.x, s, 1.0);
    lay(v.y, s, 1.0);
    lay(v.z, s, 1.0);
}

@compute @workgroup_size(64)
fn even(@builtin(global_invocation_id) id: vec3u, @builtin(num_workgroups) n: vec3u) {
    let i = lin(id, n);
    if i >= min(total[0], u.out.z) {
        return;
    }
    let s = gathered(i).xyz;
    if u.sink.w < 0.5 {
        nrm[i] = vec4f(s, 0.0);
    } else {
        nrm[i] = vec4f(nrm[i].xyz + s * (length(nrm[i].xyz) * 0.12), 0.0);
    }
}

@compute @workgroup_size(64)
fn emit(@builtin(global_invocation_id) id: vec3u, @builtin(num_workgroups) n: vec3u) {
    let k = lin(id, n);
    if k >= u.out.y {
        return;
    }
    let at = (u.out.x + k) * 3u;
    let on = k < min(total[1], u.out.z);
    for (var c = 0u; c < 3u; c++) {
        if on {
            let v = tris[k * 3u + c];
            out_pos[at + c] = vec4f(pos[v].xyz, 0.0);
            out_nrm[at + c] = vec4f(norm_or(nrm[v].xyz, vec3f(0.0, 1.0, 0.0)), 0.0);
        } else {
            out_pos[at + c] = vec4f(u.sink.xyz, 0.0);
            out_nrm[at + c] = vec4f(0.0, 1.0, 0.0, 0.0);
        }
    }
}

@compute @workgroup_size(64)
fn drift(@builtin(global_invocation_id) id: vec3u, @builtin(num_workgroups) n: vec3u) {
    let k = lin(id, n);
    if k >= u.out.y {
        return;
    }
    let at = (u.out.x + k) * 3u;
    let on = k < min(total[1], u.out.z);
    for (var c = 0u; c < 3u; c++) {
        out_way[at + c] = vec4f(0.0);
        if on {
            out_way[at + c] = way[tris[k * 3u + c]];
        }
    }
}
