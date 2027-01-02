use crate::args;
use engine_api::{ApiError, Value};
use std::f64::consts::TAU;
use std::path::Path;

const RATE: f64 = 48000.0;
pub const KINDS: &[&str] = &["bell", "pluck", "mallet", "pad", "bass", "pipe", "tick", "clunk", "clink", "splash", "drip", "whoosh", "rustle", "flap", "boing", "thud", "chirp", "ring", "lamp", "hum"];

struct Note {
    kind: String,
    at: f64,
    long: f64,
    hz: f64,
    gain: f64,
    pan: f64,
    seed: u32,
}

struct Noise(u32);

impl Noise {
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as f64 / u32::MAX as f64 * 2.0 - 1.0
    }
}

#[derive(Default)]
struct Band {
    low: f64,
    band: f64,
}

impl Band {
    fn pass(&mut self, x: f64, hz: f64, q: f64) -> f64 {
        let f = 2.0 * (std::f64::consts::PI * (hz / RATE).min(0.16)).sin();
        for _ in 0..2 {
            self.low += f * self.band * 0.5;
            let high = x - self.low - self.band / q;
            self.band += f * high * 0.5;
        }
        self.band
    }
}

fn decay(t: f64, half: f64) -> f64 {
    (-t * std::f64::consts::LN_2 / half).exp()
}

fn rise(t: f64, over: f64) -> f64 {
    (t / over).clamp(0.0, 1.0)
}

fn partials(t: f64, hz: f64, l: &[(f64, f64, f64)]) -> f64 {
    l.iter().filter(|p| p.0 * hz < RATE * 0.45).map(|(k, a, half)| a * decay(t, *half) * (TAU * hz * k * t).sin()).sum()
}

fn plucked(n: &Note, count: usize) -> Vec<f64> {
    let size = RATE / n.hz - 0.5;
    let whole = (size.floor() as usize).max(2);
    let part = size - whole as f64;
    let mut noise = Noise(n.seed | 1);
    let mut line: Vec<f64> = (0..whole + 1).map(|_| noise.next()).collect();
    for _ in 0..3 {
        for i in 1..line.len() {
            line[i] = (line[i] + line[i - 1]) * 0.5;
        }
    }
    let keep = (-3.2 / (n.hz * n.long.max(0.08))).exp();
    let (mut k, mut old) = (0, 0.0);
    (0..count).map(|_| {
        let (a, b) = (line[k], line[(k + 1) % line.len()]);
        let x = a * (1.0 - part) + b * part;
        line[k] = (x + old) * 0.5 * keep;
        old = x;
        k = (k + 1) % line.len();
        x * 1.6
    }).collect()
}

fn voice(n: &Note) -> Vec<f64> {
    let tail = match n.kind.as_str() { "bell" | "ring" | "clink" => 2.2, "pad" | "hum" | "lamp" => 1.2, "pluck" | "mallet" | "bass" => 0.5, _ => 0.25 };
    let count = ((n.long + tail) * RATE) as usize;
    if n.kind == "pluck" {
        return plucked(n, count);
    }
    let mut noise = Noise(n.seed.wrapping_mul(2_654_435_761) | 1);
    let (mut a, mut b) = (Band::default(), Band::default());
    let (mut phase, mut last) = (0.0f64, 0.0f64);
    let (long, hz) = (n.long, n.hz);
    let drops: Vec<(f64, f64, f64)> = (0..28).map(|i| { let u = (noise.next() + 1.0) * 0.5; (u * u * long, 500.0 + 1700.0 * (noise.next() + 1.0) * 0.5, 0.25 + 0.75 * ((i * 7) % 5) as f64 / 4.0) }).collect();
    (0..count).map(|i| {
        let t = i as f64 / RATE;
        let u = (t / long).min(1.0);
        let end = 1.0 - rise(t - long, tail);
        match n.kind.as_str() {
            "bell" => rise(t, 0.002) * partials(t, hz, &[(1.0, 0.7, 0.55), (2.0, 0.16, 0.4), (3.01, 0.22, 0.22), (5.43, 0.1, 0.1), (8.9, 0.05, 0.04)]),
            "mallet" => rise(t, 0.002) * partials(t, hz, &[(1.0, 0.9, 0.12), (3.93, 0.25, 0.035), (9.2, 0.1, 0.015)]),
            "bass" => { let e = rise(t, 0.006) * decay(t, long * 0.5) * end; e * ((TAU * hz * t).sin() + 0.35 * (TAU * hz * 2.0 * t).sin() + 0.12 * (TAU * hz * 3.0 * t).sin()) * 0.8 }
            "pipe" => { phase += hz * (1.0 + 0.004 * rise(t - 0.18, 0.3) * (TAU * 5.4 * t).sin()) / RATE; let e = rise(t, 0.05) * end; e * (0.62 * (TAU * phase).sin() + 0.1 * (TAU * phase * 2.0).sin() + 0.06 * a.pass(noise.next(), hz * 2.0, 2.0)) }
            "pad" => { let e = rise(t, (long * 0.35).min(0.9)) * end; let s: f64 = [0.994, 1.0, 1.0065].iter().map(|d| { let f = (hz * d * t).fract(); (1..7).map(|k| (TAU * f * k as f64).sin() / (k * k) as f64).sum::<f64>() }).sum(); e * s * 0.24 }
            "hum" => rise(t, 0.3) * end * ((TAU * 100.0 * t).sin() * 0.3 + (TAU * 200.0 * t).sin() * 0.12),
            "tick" => decay(t, 0.006) * a.pass(noise.next(), hz * 3.2, 6.0) * 1.6 + partials(t, hz * 2.1, &[(1.0, 0.35, 0.008), (2.7, 0.2, 0.004)]),
            "clunk" => partials(t, hz, &[(1.0, 0.8, 0.03), (2.3, 0.5, 0.022), (4.1, 0.35, 0.05), (6.7, 0.2, 0.07)]) + decay(t, 0.008) * b.pass(noise.next(), 1800.0, 1.4),
            "clink" => rise(t, 0.0005) * partials(t, hz, &[(1.0, 0.5, 0.32), (2.32, 0.34, 0.2), (4.25, 0.24, 0.11), (6.63, 0.12, 0.06)]),
            "ring" => rise(t, 0.0005) * partials(t, hz, &[(1.0, 0.4, 0.3), (1.51, 0.3, 0.26), (2.74, 0.28, 0.16), (4.07, 0.16, 0.1)]) * (1.0 + 0.3 * (TAU * 11.0 * t).sin()),
            "splash" => { let body = decay((t - 0.02).max(0.0), long * 0.22) * rise(t, 0.012); let wash = a.pass(noise.next(), 2400.0 - 1500.0 * u, 0.8) * body * 1.1 + b.pass(noise.next(), 480.0, 0.9) * body * 0.9; wash + drops.iter().filter(|d| t > d.0).map(|(at, f, g)| { let s = t - at; g * 0.16 * decay(s, 0.018) * (TAU * (f + 2600.0 * s) * s).sin() }).sum::<f64>() }
            "drip" => decay(t, 0.03) * rise(t, 0.002) * (TAU * (hz + hz * 6.0 * t) * t).sin(),
            "whoosh" => { let e = (std::f64::consts::PI * u).sin().max(0.0).powf(1.6); e * a.pass(noise.next(), hz * (0.6 + 1.8 * (std::f64::consts::PI * u).sin()), 1.3) * 1.3 }
            "rustle" => { let e = (std::f64::consts::PI * u).sin().max(0.0).sqrt(); let beat = 0.35 + 0.65 * (std::f64::consts::PI * t * hz).sin().abs().powf(2.0); e * beat * a.pass(noise.next(), 3600.0, 0.7) * 0.8 }
            "flap" => { let e = decay((t - 0.03).max(0.0), 0.035) * rise(t, 0.03); e * (a.pass(noise.next(), hz, 0.9) * 1.5 + b.pass(noise.next(), hz * 5.0, 0.8) * 0.3) }
            "boing" => { let f = hz * (1.0 + 0.55 * decay(t, long * 0.35) * (TAU * 9.0 * t).sin() + 0.5 * u); phase += f / RATE; decay(t, long * 0.4) * rise(t, 0.003) * ((TAU * phase).sin() + 0.4 * (TAU * phase * 2.0).sin()) * 0.7 }
            "thud" => { phase += hz * (1.0 + 2.2 * decay(t, 0.02)) / RATE; decay(t, 0.07) * (TAU * phase).sin() + decay(t, 0.012) * a.pass(noise.next(), 900.0, 0.8) * 0.6 }
            "chirp" => { let bend = if u < 0.35 { u / 0.35 } else { 1.0 - 0.45 * (u - 0.35) / 0.65 }; phase += hz * (0.72 + 0.62 * bend + 0.03 * (TAU * 38.0 * t).sin()) / RATE; rise(t, 0.008) * (1.0 - u).powf(0.6) * ((TAU * phase).sin() * 0.6 + 0.16 * (TAU * phase * 2.0).sin()) }
            _ => { let on = decay(t, 0.012) * b.pass(noise.next(), 2600.0, 2.0); let glow = rise(t, 0.25) * end * ((TAU * hz * t).sin() * 0.14 + (TAU * hz * 1.5 * t).sin() * 0.08); last += (glow - last) * 0.2; on * 0.8 + last }
        }
    }).collect()
}

fn hall(dry: &[[f64; 2]]) -> Vec<[f64; 2]> {
    const COMBS: [usize; 6] = [1687, 1931, 2053, 2251, 2399, 2617];
    const PASS: [usize; 2] = [556, 225];
    let mut out = vec![[0.0; 2]; dry.len()];
    for side in 0..2 {
        let mut sum = vec![0.0; dry.len()];
        for (k, c) in COMBS.iter().enumerate() {
            let (mut line, mut soft) = (vec![0.0; c + side * 37 + k], 0.0);
            let size = line.len();
            for (i, d) in dry.iter().enumerate() {
                let x = line[i % size];
                soft += (x - soft) * 0.55;
                line[i % size] = (d[0] + d[1]) * 0.5 + soft * 0.82;
                sum[i] += x / 6.0;
            }
        }
        for p in PASS {
            let mut line = vec![0.0; p + side * 11];
            let size = line.len();
            for (i, s) in sum.iter_mut().enumerate() {
                let old = line[i % size];
                let y = old - 0.5 * *s;
                line[i % size] = *s + 0.5 * y;
                *s = y;
            }
        }
        out.iter_mut().zip(sum).for_each(|(o, s)| o[side] = s);
    }
    out
}

pub fn mix(score: &Value, secs: f64) -> Result<Vec<[f64; 2]>, ApiError> {
    let notes = score.as_array().into_iter().flatten().enumerate().map(|(i, x)| {
        let kind = args::s(x, "play", "").to_string();
        if !KINDS.contains(&kind.as_str()) {
            return Err(ApiError::bad_args(format!("No sound called {kind}. Sounds: {}", KINDS.join(", "))));
        }
        Ok(Note { at: args::f(x, "at", 0.0) as f64, long: (args::f(x, "for", 0.3) as f64).clamp(0.01, 60.0), hz: (args::f(x, "hz", 440.0) as f64).clamp(20.0, 12000.0), gain: args::f(x, "gain", 1.0) as f64, pan: (args::f(x, "pan", 0.0) as f64).clamp(-1.0, 1.0), seed: i as u32 * 7919 + 17, kind })
    }).collect::<Result<Vec<_>, ApiError>>()?;
    let waves = crate::par::rows(notes.len() as u32, &|i| voice(&notes[i as usize]));
    let mut dry = vec![[0.0f64; 2]; (secs * RATE) as usize];
    for (n, w) in notes.iter().zip(waves) {
        let angle = (n.pan + 1.0) * std::f64::consts::FRAC_PI_4;
        let (l, r) = (angle.cos() * n.gain * 0.5, angle.sin() * n.gain * 0.5);
        let from = (n.at * RATE).round() as i64;
        let size = w.len();
        for (i, x) in w.into_iter().enumerate() {
            let fade = ((size - i) as f64 / 480.0).min(1.0);
            if let Some(d) = usize::try_from(from + i as i64).ok().and_then(|k| dry.get_mut(k)) {
                d[0] += x * l * fade;
                d[1] += x * r * fade;
            }
        }
    }
    let wet = hall(&dry);
    Ok(dry.iter().zip(wet).map(|(d, w)| [0, 1].map(|k| ((d[k] + w[k] * 0.55) * 0.9).tanh() * 0.94)).collect())
}

pub fn save(score: &Value, secs: f64, path: &Path) -> Result<(), ApiError> {
    let l = mix(score, secs)?;
    let size = l.len() as u32 * 4;
    let mut b = Vec::with_capacity(size as usize + 44);
    b.extend(b"RIFF");
    b.extend((36 + size).to_le_bytes());
    b.extend(b"WAVEfmt ");
    b.extend(16u32.to_le_bytes());
    b.extend([1u8, 0, 2, 0]);
    b.extend((RATE as u32).to_le_bytes());
    b.extend((RATE as u32 * 4).to_le_bytes());
    b.extend([4u8, 0, 16, 0]);
    b.extend(b"data");
    b.extend(size.to_le_bytes());
    l.iter().flatten().for_each(|x| b.extend(((x * 32767.0).round() as i16).to_le_bytes()));
    std::fs::write(path, b).map_err(|e| crate::cmd_io::io_err("write sound", path, e))
}
