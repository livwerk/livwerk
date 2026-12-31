pub fn basis_nurb(t: f32, order: usize, pnts: usize, knots: &[f32], basis: &mut [f32]) -> (usize, usize) {
    let opp = order + pnts;
    let opp2 = opp - 1;
    let t = t.clamp(knots[0], knots[opp2]);
    let (mut i1, mut i2) = (0usize, 0usize);
    let mut i = 0;
    while i < opp2 {
        if knots[i] != knots[i + 1] && t >= knots[i] && t <= knots[i + 1] {
            basis[i] = 1.0;
            i1 = i.saturating_sub(order + 1);
            i2 = i;
            i += 1;
            while i < opp2 {
                basis[i] = 0.0;
                i += 1;
            }
            break;
        }
        basis[i] = 0.0;
        i += 1;
    }
    basis[i] = 0.0;
    for j in 2..=order {
        if i2 + j >= opp {
            i2 = opp2 - j;
        }
        for i in i1..=i2 {
            let d = if basis[i] != 0.0 { ((t - knots[i]) * basis[i]) / (knots[i + j - 1] - knots[i]) } else { 0.0 };
            let e = if basis[i + 1] != 0.0 { ((knots[i + j] - t) * basis[i + 1]) / (knots[i + j] - knots[i + 1]) } else { 0.0 };
            basis[i] = d + e;
        }
    }
    let (mut start, mut end) = (1000usize, 0usize);
    for i in i1..=i2 {
        if basis[i] > 0.0 {
            end = i;
            if start == 1000 {
                start = i;
            }
        }
    }
    (start, end)
}
