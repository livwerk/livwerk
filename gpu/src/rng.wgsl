struct U64 { lo: u32, hi: u32 }

fn mul32(a: u32, b: u32) -> U64 {
    let a0 = a & 0xffffu;
    let a1 = a >> 16u;
    let b0 = b & 0xffffu;
    let b1 = b >> 16u;
    let p00 = a0 * b0;
    let p01 = a0 * b1;
    let p10 = a1 * b0;
    let p11 = a1 * b1;
    let mid = (p00 >> 16u) + (p01 & 0xffffu) + (p10 & 0xffffu);
    return U64((p00 & 0xffffu) | (mid << 16u), p11 + (p01 >> 16u) + (p10 >> 16u) + (mid >> 16u));
}

fn mul64(a: U64, b: U64) -> U64 {
    let p = mul32(a.lo, b.lo);
    return U64(p.lo, p.hi + a.lo * b.hi + a.hi * b.lo);
}

fn add64(a: U64, b: U64) -> U64 {
    let lo = a.lo + b.lo;
    return U64(lo, a.hi + b.hi + select(0u, 1u, lo < a.lo));
}

fn shr64(a: U64, s: u32) -> U64 {
    if s >= 32u {
        return U64(a.hi >> (s - 32u), 0u);
    }
    return U64((a.lo >> s) | (a.hi << (32u - s)), a.hi >> s);
}

var<private> rng: U64;

fn rng_u32() -> u32 {
    let old = rng;
    rng = add64(mul64(old, U64(0x4c957f2du, 0x5851f42du)), U64(0xf767814fu, 0x14057b7eu));
    let t = shr64(old, 18u);
    let x = shr64(U64(t.lo ^ old.lo, t.hi ^ old.hi), 27u).lo;
    let rot = old.hi >> 27u;
    return (x >> rot) | (x << ((32u - rot) & 31u));
}

fn rng_seed(seed: U64) {
    rng = add64(mul64(seed, U64(0x7f4a7c15u, 0x9e3779b9u)), U64(0xf767814fu, 0x14057b7eu));
    _ = rng_u32();
}

fn rnd_pcg() -> f32 {
    return f32(rng_u32() >> 8u) * (1.0 / 16777216.0);
}

var<private> qmc_on: bool;
var<private> qmc_key: u32;
var<private> qmc_index: u32;
var<private> qmc_dim: u32;
var<private> qmc_pair: vec2f;

fn lk(x0: u32, seed: u32) -> u32 {
    var x = x0 + seed;
    x ^= x * 0x6c50b47cu;
    x ^= x * 0xb82f1e52u;
    x ^= x * 0xc7afe638u;
    x ^= x * 0x8d22f6e6u;
    return x;
}

fn owen(x: u32, seed: u32) -> u32 {
    return reverseBits(lk(reverseBits(x), seed));
}

fn sobol1(back: u32) -> u32 {
    var x = back;
    x ^= x << 16u;
    x ^= (x & 0x00ff00ffu) << 8u;
    x ^= (x & 0x0f0f0f0fu) << 4u;
    x ^= (x & 0x33333333u) << 2u;
    return x ^ ((x & 0x55555555u) << 1u);
}

fn hash2(a: u32, b: u32) -> u32 {
    return hash3(bitcast<i32>(a), bitcast<i32>(b), 0x51ed, 0x2545f491u);
}

fn qmc_point(key: u32, index: u32, pair: u32) -> vec2f {
    let seed = hash2(key, pair);
    let i = lk(reverseBits(index), seed);
    let x = owen(i, hash2(seed, 1u));
    let y = owen(sobol1(i), hash2(seed, 2u));
    return vec2f(f32(x >> 8u), f32(y >> 8u)) * (1.0 / 16777216.0);
}

fn rnd() -> f32 {
    if !qmc_on {
        return rnd_pcg();
    }
    let k = qmc_dim & 1u;
    if k == 0u {
        qmc_pair = qmc_point(qmc_key, qmc_index, qmc_dim >> 1u);
    }
    qmc_dim += 1u;
    return select(qmc_pair.y, qmc_pair.x, k == 0u);
}

fn rnd_range(a: f32, b: f32) -> f32 {
    return a + (b - a) * rnd_pcg();
}

fn rnd_dir() -> vec3f {
    for (var i = 0u; i < upto(64u); i++) {
        let x = rnd_range(-1.0, 1.0);
        let y = rnd_range(-1.0, 1.0);
        let z = rnd_range(-1.0, 1.0);
        let v = vec3f(x, y, z);
        let l = dot(v, v);
        if l > 1e-4 && l <= 1.0 {
            return v * (1.0 / sqrt(l));
        }
    }
    return vec3f(0.0, 1.0, 0.0);
}

fn hash3(x: i32, y: i32, z: i32, seed: u32) -> u32 {
    var h = (bitcast<u32>(x) * 0x8da6b343u) ^ (bitcast<u32>(y) * 0xd8163841u) ^ (bitcast<u32>(z) * 0xcb1ab31fu) ^ (seed * 0x9e3779b9u);
    h ^= h >> 16u;
    h *= 0x7feb352du;
    h ^= h >> 15u;
    h *= 0x846ca68bu;
    return h ^ (h >> 16u);
}
