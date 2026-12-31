pub const FALLBACK: &[u8] = include_bytes!("../../fonts/latin.ttf");
const MISSING: char = '□';

pub struct Fonts {
    fonts: Vec<fontdue::Font>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    pub font: u16,
    pub glyph: u16,
    pub x: f32,
    pub y: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Laid {
    pub glyphs: Vec<Placed>,
    pub size: [f32; 2],
    pub lines: usize,
    pub missing: Vec<char>,
}

pub struct Bitmap {
    pub width: usize,
    pub height: usize,
    pub left: i32,
    pub top: i32,
    pub data: Vec<u8>,
}

fn wide(c: char) -> bool {
    matches!(c as u32, 0x2E80..=0x9FFF | 0xAC00..=0xD7AF | 0xF900..=0xFAFF | 0xFF00..=0xFFEF | 0x20000..=0x3FFFF)
}

fn clings(c: char) -> bool {
    ",.!?;:)]}%,。!?;:、)》」』】〉”’…".contains(c)
}

impl Fonts {
    pub fn new(extra: &[&[u8]]) -> Result<Fonts, String> {
        let load = |bytes: &[u8]| fontdue::Font::from_bytes(bytes, fontdue::FontSettings::default());
        let mut fonts = Vec::with_capacity(extra.len() + 1);
        for (k, bytes) in extra.iter().enumerate() {
            fonts.push(load(bytes).map_err(|e| format!("第 {} 款字体读不了:{e}(要 TTF / OTF 文件)", k + 1))?);
        }
        fonts.push(load(FALLBACK).map_err(|e| format!("内置的兜底字体读不了:{e}"))?);
        Ok(Fonts { fonts })
    }

    pub fn count(&self) -> usize {
        self.fonts.len()
    }

    pub fn find(&self, c: char) -> (u16, u16, bool) {
        for (k, f) in self.fonts.iter().enumerate() {
            let g = f.lookup_glyph_index(c);
            if g != 0 {
                return (k as u16, g, true);
            }
        }
        let last = self.fonts.len() - 1;
        (last as u16, self.fonts[last].lookup_glyph_index(MISSING), false)
    }

    pub fn line(&self, px: f32) -> (f32, f32, f32) {
        let (mut up, mut down, mut gap) = (0.0f32, 0.0f32, 0.0f32);
        for m in self.fonts.iter().filter_map(|f| f.horizontal_line_metrics(px)) {
            (up, down, gap) = (up.max(m.ascent), down.max(-m.descent), gap.max(m.line_gap));
        }
        (up, down, up + down + gap)
    }

    pub fn layout(&self, text: &str, px: f32, width: Option<f32>, align: f32) -> Laid {
        let (up, _, height) = self.line(px);
        let mut out = Laid::default();
        let mut lines: Vec<(Vec<(u16, u16, f32, char)>, f32)> = vec![(Vec::new(), 0.0)];
        for c in text.chars() {
            if c == '\n' {
                lines.push((Vec::new(), 0.0));
                continue;
            }
            if c.is_control() {
                continue;
            }
            let (font, glyph, found) = self.find(c);
            if !found && !out.missing.contains(&c) {
                out.missing.push(c);
            }
            let advance = self.fonts[font as usize].metrics_indexed(glyph, px).advance_width;
            let (line, used) = lines.last_mut().unwrap();
            if width.is_some_and(|w| *used + advance > w) && !line.is_empty() && !c.is_whitespace() && !clings(c) {
                let prev = line.last().unwrap().3;
                let word = if wide(c) || wide(prev) || prev.is_whitespace() { line.len() } else { line.iter().rposition(|g| g.3.is_whitespace() || wide(g.3)).map_or(0, |k| k + 1) };
                let tail = if word > 0 { line.split_off(word) } else { Vec::new() };
                let shift = tail.first().map_or(0.0, |g| g.2);
                let moved: Vec<_> = tail.into_iter().map(|g| (g.0, g.1, g.2 - shift, g.3)).collect();
                let carried = if moved.is_empty() { 0.0 } else { *used - shift };
                *used -= carried;
                lines.push((moved, carried));
            }
            let (line, used) = lines.last_mut().unwrap();
            line.push((font, glyph, *used, c));
            *used += advance;
        }
        let widest = lines.iter().map(|l| l.1).fold(0.0f32, f32::max);
        let block = width.map_or(widest, |w| w.max(widest));
        for (k, (line, used)) in lines.iter().enumerate() {
            let left = (block - used) * align.clamp(0.0, 1.0);
            out.glyphs.extend(line.iter().map(|g| Placed { font: g.0, glyph: g.1, x: left + g.2, y: k as f32 * height + up }));
        }
        (out.size, out.lines) = ([block, lines.len() as f32 * height], lines.len());
        out
    }

    pub fn bounds(&self, font: u16, glyph: u16, px: f32) -> (i32, i32, usize, usize) {
        let m = self.fonts[font as usize].metrics_indexed(glyph, px);
        (m.xmin, -(m.ymin + m.height as i32), m.width, m.height)
    }

    pub fn raster(&self, font: u16, glyph: u16, px: f32) -> Bitmap {
        let (m, data) = self.fonts[font as usize].rasterize_indexed(glyph, px);
        Bitmap { width: m.width, height: m.height, left: m.xmin, top: -(m.ymin + m.height as i32), data }
    }
}
