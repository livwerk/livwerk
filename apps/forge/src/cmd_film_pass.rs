use crate::args;
use crate::stage::Tex;
use engine_api::{ApiError, Registry, Value, json};
use engine_core_trace::Frame;

pub fn passes(a: &Value, fr: &Frame) -> Result<Vec<(&'static str, Tex)>, ApiError> {
    let (w, h) = (fr.w, fr.h);
    let to_byte = crate::color::to_byte;
    let near_far = fr.depth.iter().zip(&fr.id).filter(|(_, id)| **id > 0).fold((f32::INFINITY, 0f32), |(lo, hi), (d, _)| (lo.min(*d), hi.max(*d)));
    let mut extra = Vec::new();
    for name in args::strs(a, "passes") {
        let mut t = Tex::new(w, h, name == "albedo");
        for i in 0..(w * h) as usize {
            let px = match name.as_str() {
                "albedo" => [to_byte(fr.albedo[i][0]), to_byte(fr.albedo[i][1]), to_byte(fr.albedo[i][2]), 255],
                "normal" => [(fr.normal[i][0] * 127.5 + 128.0) as u8, (fr.normal[i][1] * 127.5 + 128.0) as u8, (fr.normal[i][2] * 127.5 + 128.0) as u8, 255],
                "depth" => {
                    let k = if fr.id[i] > 0 { 1.0 - (fr.depth[i] - near_far.0) / (near_far.1 - near_far.0).max(1e-6) } else { 0.0 };
                    let b = (k.clamp(0.0, 1.0) * 255.0) as u8;
                    [b, b, b, 255]
                }
                "id" => {
                    let hsh = if fr.id[i] > 0 { engine_core_mesh::noise::hash3(fr.id[i] as i32, 3, 7, 1) | 0x40_4040 } else { 0 };
                    [(hsh & 255) as u8, ((hsh >> 8) & 255) as u8, ((hsh >> 16) & 255) as u8, 255]
                }
                _ => return Err(args::bad("passes", "accepts only albedo, normal, depth, id", &a["passes"])),
            };
            t.px[i * 4..i * 4 + 4].copy_from_slice(&px);
        }
        extra.push((
            match name.as_str() {
                "albedo" => "albedo",
                "normal" => "normal",
                "depth" => "depth",
                _ => "id",
            },
            t,
        ));
    }
    Ok(extra)
}

pub fn register_video(reg: &mut Registry) {
    reg.command("film.video", "把 <dir>/f_0001.png … 合成视频(H.264 的 mp4)。要机器上装了 ffmpeg(不装别的东西:没有就报错)", |_, a| {
        let (dir, path, fps) = (args::path(a, "dir")?, args::path(a, "path")?, args::f(a, "fps", 24.0));
        let res = std::process::Command::new("ffmpeg")
            .args(["-y", "-loglevel", "error", "-framerate", &fps.to_string(), "-i"])
            .arg(dir.join("f_%04d.png"))
            .args(["-c:v", "libx264", "-pix_fmt", "yuv420p", "-crf", "18"])
            .arg(&path)
            .output();
        match res {
            Ok(o) if o.status.success() => Ok(json!({"path": path.display().to_string(), "bytes": std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0)})),
            Ok(o) => Err(ApiError::new("io", format!("ffmpeg could not join the frames: {}", String::from_utf8_lossy(&o.stderr).chars().take(400).collect::<String>()))),
            Err(e) => Err(ApiError::new("io", format!("Cannot start ffmpeg: {e}")).hint("ffmpeg is not installed here. Take the frame directory to a machine that has it (ffmpeg -framerate 24 -i f_%04d.png -c:v libx264 -pix_fmt yuv420p out.mp4)")),
        }
    })
    .arg("dir", "string", "帧所在的目录")
    .arg("path", "string", "视频存到哪(.mp4)")
    .opt("fps", "number", "24", "每秒几帧")
    .ret("{path: string, bytes: number}")
    .aside()
    .example(r#"{"dir": "frames", "path": "trot.mp4", "fps": 12}"#);
}
