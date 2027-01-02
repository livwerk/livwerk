use crate::stage::Tex;
use engine_api::ApiError;
use engine_core_mesh::v::V3;
#[cfg(not(target_arch = "wasm32"))]
use std::io::Write;
use std::path::{Path, PathBuf};
#[cfg(not(target_arch = "wasm32"))]
use std::process::Child;
use std::process::{Command, Stdio};

pub fn tool() -> PathBuf {
    crate::setting("FFMPEG").map(PathBuf::from).unwrap_or_else(|| "ffmpeg".into())
}

fn no_tool(e: std::io::Error) -> ApiError {
    ApiError::new("no_ffmpeg", format!("Films need ffmpeg, which does not start on this machine: {e}")).hint("Install ffmpeg or set LIVWERK_FFMPEG to its path")
}

pub fn ready() -> Result<(), ApiError> {
    Command::new(tool()).arg("-version").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().map(drop).map_err(no_tool)
}

#[cfg(target_arch = "wasm32")]
pub struct Enc {
    w: u32,
    h: u32,
    fps: f32,
}

#[cfg(target_arch = "wasm32")]
impl Enc {
    pub fn new(path: &Path, w: u32, h: u32, fps: f32, _: u32, hdr: bool) -> Result<Enc, ApiError> {
        if hdr {
            return Err(ApiError::bad_args("HDR video requires the desktop app"));
        }
        if let Some(d) = path.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        Ok(Enc { w, h, fps })
    }

    pub fn put(&mut self, px: &[u8]) -> Result<(), ApiError> {
        self.repeat(px, 1)
    }

    pub fn repeat(&self, px: &[u8], count: u32) -> Result<(), ApiError> {
        if engine_jshost::video_frame(px, self.w, self.h, self.fps, count) {
            Ok(())
        } else {
            Err(ApiError::bad_args("Video output is unavailable in this build"))
        }
    }

    pub fn end(self) -> Result<(), ApiError> {
        Ok(())
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub struct Enc {
    child: Child,
    size: usize,
}

const HDR: [&str; 14] = ["-c:v", "libx265", "-pix_fmt", "yuv420p10le", "-color_primaries", "bt2020", "-color_trc", "smpte2084", "-colorspace", "bt2020nc", "-tag:v", "hvc1", "-x265-params", "log-level=error:hdr-opt=1:repeat-headers=1:colorprim=bt2020:transfer=smpte2084:colormatrix=bt2020nc:max-cll=1000,200:master-display=G(13250,34500)B(7500,3000)R(34000,16000)WP(15635,16450)L(10000000,1)"];

#[cfg(not(target_arch = "wasm32"))]
impl Enc {
    pub fn new(path: &Path, w: u32, h: u32, fps: f32, crf: u32, hdr: bool) -> Result<Enc, ApiError> {
        if let Some(d) = path.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        let mut c = Command::new(tool());
        c.args(["-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", if hdr { "rgb48le" } else { "rgb24" }, "-s", &format!("{w}x{h}"), "-r", &fps.to_string(), "-i", "-", "-an"]);
        if hdr {
            c.args(["-vf", "scale=out_color_matrix=bt2020:out_range=tv"]).args(HDR);
        } else {
            c.args(["-c:v", "libx264", "-pix_fmt", "yuv420p"]);
        }
        let child = c.args(["-preset", "medium", "-crf", &crf.to_string(), "-g", &((fps * 2.0) as u32).max(1).to_string(), "-video_track_timescale", "90000"])
            .arg(path)
            .stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::piped())
            .spawn().map_err(no_tool)?;
        Ok(Enc { child, size: (w * h * if hdr { 6 } else { 3 }) as usize })
    }

    pub fn put(&mut self, px: &[u8]) -> Result<(), ApiError> {
        debug_assert_eq!(px.len(), self.size);
        let ok = self.child.stdin.as_mut().map(|s| s.write_all(px));
        if let Some(Err(e)) = ok {
            let mut why = String::new();
            if let Some(mut s) = self.child.stderr.take() {
                let _ = std::io::Read::read_to_string(&mut s, &mut why);
            }
            return Err(ApiError::new("io", format!("ffmpeg stopped accepting frames: {e}; {}", why.trim())));
        }
        Ok(())
    }

    pub fn end(mut self) -> Result<(), ApiError> {
        drop(self.child.stdin.take());
        let o = self.child.wait_with_output().map_err(|e| ApiError::new("io", e.to_string()))?;
        if o.status.success() { Ok(()) } else { Err(ApiError::new("io", format!("ffmpeg failed to encode: {}", String::from_utf8_lossy(&o.stderr).chars().take(400).collect::<String>()))) }
    }
}

#[derive(Clone)]
pub struct Bit {
    pub path: String,
    pub secs: f32,
    pub fade: f32,
    pub from: Option<f32>,
}

pub fn join(l: &[Bit], out: &Path, fps: f32, sound: Option<(&str, f32, f32)>, hdr: bool, post: &crate::reel_post::Post) -> Result<(), ApiError> {
    let total: f32 = l.iter().map(|b| b.secs).sum::<f32>() - l.iter().skip(1).map(|b| b.fade).sum::<f32>();
    let full = |p: &str| std::path::absolute(p).map_or_else(|_| p.to_string(), |p| p.display().to_string());
    let mut c = Command::new(tool());
    c.current_dir(out.parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or(Path::new(".")));
    c.args(["-y", "-loglevel", "error"]);
    for b in l {
        c.args(["-i", &full(&b.path)]);
    }
    let mut many = l.len();
    let first = many;
    for t in &post.titles {
        c.args(["-loop", "1", "-t", &(t.secs + 1.0).to_string(), "-i", &t.path]);
        many += 1;
    }
    let mut heard = Vec::new();
    if let Some((s, from, gain)) = sound {
        c.args(["-ss", &from.to_string(), "-i", &full(s)]);
        heard.push((many, gain));
        many += 1;
    }
    if let Some(s) = &post.score {
        c.args(["-i", s]);
        heard.push((many, 1.0));
    }
    let deep = if hdr { "yuv420p10le" } else { "yuv420p" };
    let (mut g, mut last) = if l.len() == 1 && l[0].from.is_none() && !post.paints() { (String::new(), "0:v".to_string()) } else { (String::new(), "c0".to_string()) };
    let plain = last == "0:v";
    let scale = post.size.map_or(String::new(), |(w, h)| format!("scale={w}:{h}:flags=lanczos,setsar=1,"));
    for (i, b) in l.iter().enumerate().filter(|_| !plain) {
        let from = (b.from.unwrap_or(0.0) * fps).round();
        g += &format!("[{i}:v]fps={fps},trim=start_frame={from}:end_frame={},{scale}setpts=N/({fps}*TB),settb=AVTB,format={deep}[c{i}];", from + (b.secs * fps).round());
    }
    let mut t = l[0].secs;
    for (i, b) in l.iter().enumerate().skip(1) {
        if b.fade > 0.0 {
            g += &format!("[{last}]fps={fps}[a{i}];[c{i}]fps={fps}[b{i}];[a{i}][b{i}]xfade=transition=fade:duration={}:offset={:.4}[v{i}];", b.fade, t - b.fade);
        } else {
            g += &format!("[{last}][c{i}]concat=n=2:v=1:a=0,setpts=N/({fps}*TB)[v{i}];");
        }
        t += b.secs - b.fade;
        last = format!("v{i}");
    }
    if post.paints() && !hdr {
        let (more, name) = post.chain(&last, first, total, fps);
        g += &more;
        last = name;
    }
    if !heard.is_empty() {
        let names: String = heard.iter().map(|(k, gain)| { g += &format!("[{k}:a]volume={gain},aresample=48000[a{k}];"); format!("[a{k}]") }).collect();
        g += &format!("{names}amix=inputs={}:normalize=0:duration=longest,apad,atrim=duration={total:.3},afade=t=in:d=0.02,afade=t=out:st={:.3}:d=0.9[snd];", heard.len(), (total - 0.9).max(0.0));
    }
    if !g.is_empty() {
        c.args(["-filter_complex", g.trim_end_matches(';')]);
    }
    c.args(["-map", &if plain { last } else { format!("[{last}]") }]);
    if !heard.is_empty() {
        c.args(["-map", "[snd]", "-c:a", "aac", "-b:a", "256k", "-t", &format!("{total:.3}")]);
    }
    if hdr {
        c.args(HDR);
    } else {
        c.args(["-c:v", "libx264", "-pix_fmt", "yuv420p"]);
    }
    let o = c.args(["-preset", "medium", "-crf", "17", "-movflags", "+faststart"]).arg(full(&out.display().to_string())).stdin(Stdio::null()).output().map_err(no_tool)?;
    if o.status.success() { Ok(()) } else { Err(ApiError::new("io", format!("ffmpeg failed to join the clips: {}", String::from_utf8_lossy(&o.stderr).chars().take(600).collect::<String>()))) }
}

#[derive(Clone, Copy)]
pub struct Shape {
    pub secs: f32,
    pub size: (u32, u32),
}

pub fn measure(path: &str) -> Result<Shape, ApiError> {
    let bad = |why: &str| ApiError::new("bad_file", format!("Cannot use {path} as a clip: {why}"));
    let o = Command::new(tool()).args(["-hide_banner", "-i", path]).stdin(Stdio::null()).output().map_err(no_tool)?;
    let s = String::from_utf8_lossy(&o.stderr).to_string();
    let time = s.split("Duration: ").nth(1).and_then(|x| x.split(',').next()).ok_or_else(|| bad("it is missing or not a video"))?;
    let secs = time.split(':').filter_map(|x| x.trim().parse::<f32>().ok()).fold(0.0, |a, b| a * 60.0 + b);
    let size = s.lines().find(|l| l.contains("Video:")).and_then(|l| l.split([' ', ',']).find_map(|x| { let (w, h) = x.split_once('x')?; Some((w.parse().ok().filter(|w| *w > 15)?, h.parse().ok()?)) })).ok_or_else(|| bad("it has no pictures"))?;
    Ok(Shape { secs, size })
}

pub fn peek(path: &str, at: f32, size: (u32, u32)) -> Result<Tex, ApiError> {
    let (w, h) = size;
    let o = Command::new(tool()).args(["-loglevel", "error", "-ss", &at.to_string(), "-i", path, "-frames:v", "1", "-vf", &format!("scale={w}:{h}"), "-f", "rawvideo", "-pix_fmt", "rgba", "-"]).stdin(Stdio::null()).output().map_err(no_tool)?;
    let mut t = Tex::new(w, h, true);
    if o.stdout.len() == t.px.len() {
        t.px = o.stdout;
    }
    Ok(t)
}

pub fn bytes(px: &[V3], w: u32) -> Vec<u8> {
    let rows = engine_core_trace::par::rows(px.len() as u32 / w, 0, &|y| {
        (0..w).flat_map(|x| {
            let h = engine_core_mesh::noise::hash3(x as i32, y as i32, 77, 5);
            let n = ((h & 255) as f32 + (h >> 8 & 255) as f32) / 255.0 - 1.0;
            px[(y * w + x) as usize].map(|c| (crate::color::to_srgb(c.clamp(0.0, 1.0)) * 255.0 + 0.5 + n * 0.9).clamp(0.0, 255.0) as u8)
        }).collect::<Vec<u8>>()
    });
    rows.into_iter().flatten().collect()
}

pub fn bright(px: &[V3], w: u32, gain: f32) -> Vec<u8> {
    let pq = |nits: f32| {
        let y = (nits / 10_000.0).clamp(0.0, 1.0).powf(0.159_301_76);
        ((0.835_937_5 + 18.851_563 * y) / (1.0 + 18.6875 * y)).powf(78.84375)
    };
    let soft = |x: f32| if x <= 1.0 { x } else { 1.0 + 3.9 * (1.0 - (-(x - 1.0) / 3.9).exp()) };
    let rows = engine_core_trace::par::rows(px.len() as u32 / w, 0, &|y| (0..w).flat_map(|x| {
        let c = px[(y * w + x) as usize].map(|v| (v * gain).max(0.0));
        let top = c[0].max(c[1]).max(c[2]).max(1e-6);
        let c = c.map(|v| v * soft(top) / top * 203.0);
        let wide = [0.6274 * c[0] + 0.3293 * c[1] + 0.0433 * c[2], 0.0691 * c[0] + 0.9195 * c[1] + 0.0114 * c[2], 0.0164 * c[0] + 0.088 * c[1] + 0.8956 * c[2]];
        wide.map(|v| (pq(v) * 65535.0 + 0.5) as u16).into_iter().flat_map(u16::to_le_bytes).collect::<Vec<u8>>()
    }).collect::<Vec<u8>>());
    rows.into_iter().flatten().collect()
}

pub fn thumb(px: &[u8], w: u32, h: u32, tw: u32) -> Tex {
    let (tw, th) = (tw.min(w), (h * tw.min(w) / w).max(1));
    let mut t = Tex::new(tw, th, true);
    for y in 0..th {
        for x in 0..tw {
            let (x0, x1, y0, y1) = (x * w / tw, ((x + 1) * w / tw).max(x * w / tw + 1), y * h / th, ((y + 1) * h / th).max(y * h / th + 1));
            let mut s = [0u32; 3];
            for yy in y0..y1 {
                for xx in x0..x1 {
                    (0..3).for_each(|k| s[k] += px[((yy * w + xx) * 3) as usize + k] as u32);
                }
            }
            let n = (x1 - x0) * (y1 - y0);
            t.put(x, y, [(s[0] / n) as u8, (s[1] / n) as u8, (s[2] / n) as u8, 255]);
        }
    }
    t
}

pub fn paste(to: &mut Tex, t: &Tex, ox: u32, oy: u32) {
    for y in 0..t.h.min(to.h.saturating_sub(oy)) {
        for x in 0..t.w.min(to.w.saturating_sub(ox)) {
            let i = ((y * t.w + x) * 4) as usize;
            to.put(ox + x, oy + y, [t.px[i], t.px[i + 1], t.px[i + 2], 255]);
        }
    }
}
