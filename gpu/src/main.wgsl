@group(0) @binding(17) var<uniform> band: vec4u;

@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3u) {
    let size = P.dims.xy;
    let gid = vec2u(id.x, id.y + band.x);
    if gid.x >= size.x || gid.y >= size.y || id.y >= band.y {
        return;
    }
    let at = vec2i(gid);
    let k = i32(P.misc.z);
    let seed = P.dims.z;
    rng_seed(U64(hash3(k, at.x, at.y, seed ^ 0x9e3779b9u), hash3(at.x, at.y, k, seed)));
    qmc_on = P.misc.w != 0u;
    qmc_key = hash3(at.x, at.y, 0x50b0, seed);
    qmc_index = u32(k);
    qmc_dim = 0u;
    let eye = (vec2f(gid) + vec2f(rnd(), rnd())) / vec2f(size) * 2.0 - 1.0;
    let s = shoot(eye.x, -eye.y);
    let i = gid.y * size.x + gid.x;
    if k == 0 {
        acc_rgb[i] = vec4f(s.rgb, s.alpha);
        acc_alb[i] = vec4f(s.albedo, 0.0);
        acc_nrm[i] = vec4f(s.normal, 1.0);
        acc_dep[i] = vec4u(bitcast<u32>(s.depth), s.id, spot);
    } else {
        acc_rgb[i] += vec4f(s.rgb, s.alpha);
        acc_alb[i] += vec4f(s.albedo, 0.0);
        acc_nrm[i] += vec4f(s.normal, select(0.0, 1.0, s.id == acc_dep[i].y));
    }
}
