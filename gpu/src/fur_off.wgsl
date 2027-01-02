const FUR_SPARE: u32 = 0u;

fn is_fur(who: u32) -> bool {
    return false;
}

fn fur_surf(t: u32, u: f32, v: f32, who: u32) -> Surf {
    return Surf();
}

fn fur_eval(l: vec3f) -> Eval {
    return Eval(vec3f(0.0), 0.0);
}

fn leave(lo: Lobes, p: vec3f, d: vec3f) -> vec3f {
    return select(p, lo.back, lo.thin > 0.0 && dot(d, lo.ng) < 0.0);
}

fn one_lamp(lo: Lobes) -> u32 {
    return 0xffffffffu;
}

fn fur_lobes(d: vec3f, tone: vec3f, env: f32, bounce: u32) -> Lobes {
    return Lobes();
}

fn fur_way() -> vec3f {
    return Y3;
}

fn fur_face() -> vec3f {
    return Y3;
}

fn fur_turn() -> vec3f {
    return Y3;
}
