use crate::blend::View;
use engine_api::ApiError;

pub struct Sock<'a> {
    pub addr: u64,
    pub name: String,
    pub ident: String,
    pub v: View<'a>,
}

pub struct Node<'a> {
    pub addr: u64,
    pub idname: String,
    pub v: View<'a>,
    pub ins: Vec<Sock<'a>>,
}

impl<'a> Node<'a> {
    pub fn input(&self, name: &str) -> Option<&Sock<'a>> {
        self.ins.iter().find(|s| s.name == name).or_else(|| self.ins.iter().find(|s| s.ident == name))
    }
    pub fn any(&self, names: &[&str]) -> Option<&Sock<'a>> {
        names.iter().find_map(|n| self.input(n))
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Chan {
    R,
    G,
    B,
    A,
    Luma,
}

pub type Mask = (u64, Chan, bool);

pub struct Leaf<'t, 'a> {
    pub node: &'t Node<'a>,
    pub weight: f32,
    pub blend: Option<Mask>,
    pub alpha_w: f32,
    pub alpha: Option<Mask>,
    pub unknown: bool,
}

pub struct Tree<'a> {
    pub nodes: Vec<Node<'a>>,
    links: Vec<(u64, String, u64, u64)>,
}

impl<'a> Tree<'a> {
    pub fn read(nt: &View<'a>) -> Result<Tree<'a>, ApiError> {
        let b = nt.b;
        let mut nodes = Vec::new();
        for n in nt.list("nodes", "bNode", 100_000)? {
            if n.int("flag")? & (1 << 9) != 0 {
                continue;
            }
            let ins = n.list("inputs", "bNodeSocket", 10_000)?.into_iter().map(|s| Ok(Sock { addr: b.addr_at(s.at), name: s.text("name")?, ident: if s.has("identifier") { s.text("identifier")? } else { String::new() }, v: s })).collect::<Result<_, ApiError>>()?;
            nodes.push(Node { addr: b.addr_at(n.at), idname: n.text("idname")?, v: n, ins });
        }
        let mut links = Vec::new();
        for l in nt.list("links", "bNodeLink", 1_000_000)? {
            let from = b.view_as(l.ptr("fromsock")?, "bNodeSocket")?.map(|s| s.text("name")).transpose()?.unwrap_or_default();
            links.push((l.ptr("fromnode")?, from, l.ptr("tonode")?, l.ptr("tosock")?));
        }
        Ok(Tree { nodes, links })
    }
    pub fn src(&self, n: &Node<'a>, s: &Sock<'a>) -> Option<(&Node<'a>, &str)> {
        let l = self.links.iter().find(|l| l.2 == n.addr && l.3 == s.addr)?;
        Some((self.nodes.iter().find(|x| x.addr == l.0)?, l.1.as_str()))
    }
    pub fn linked(&self, n: &Node<'a>, name: &str) -> bool {
        n.input(name).is_some_and(|s| self.src(n, s).is_some())
    }
    fn image_of(n: &Node<'a>) -> Option<u64> {
        (n.idname == "ShaderNodeTexImage").then(|| n.v.ptr("id").ok()).flatten().filter(|p| *p != 0)
    }
    pub fn by_uv(&self, tex: &Node<'a>) -> bool {
        let (mut n, mut left) = (tex, 8);
        loop {
            let Some((f, out)) = n.input("Vector").and_then(|s| self.src(n, s)) else { return true };
            match f.idname.as_str() {
                "ShaderNodeTexCoord" => return out == "UV",
                "ShaderNodeUVMap" => return true,
                "ShaderNodeMapping" | "NodeReroute" if left > 0 => (n, left) = (f, left - 1),
                _ => return false,
            }
        }
    }
    fn mix_sides<'t>(&'t self, f: &'t Node<'a>) -> Option<(Option<f32>, [&'t Sock<'a>; 2])> {
        let (fac, a, b) = match f.idname.as_str() {
            "ShaderNodeMixRGB" => ("Fac", "Color1", "Color2"),
            "ShaderNodeMix" => ("Factor_Float", "A_Color", "B_Color"),
            _ => return None,
        };
        Some((f.input(fac).and_then(|s| self.float(f, s)), [f.input(a)?, f.input(b)?]))
    }
    fn mix_order<'t>(fac: Option<f32>, s: [&'t Sock<'a>; 2]) -> Vec<&'t Sock<'a>> {
        match fac {
            Some(f) if f >= 0.999 => vec![s[1]],
            Some(f) if f <= 0.001 => vec![s[0]],
            Some(f) if f >= 0.5 => vec![s[1], s[0]],
            _ => vec![s[0], s[1]],
        }
    }
    fn mix_type(&self, f: &Node<'a>) -> i64 {
        if f.idname == "ShaderNodeMix" {
            return f.v.ptr("storage").ok().and_then(|p| f.v.b.view_as(p, "NodeShaderMix").ok().flatten()).and_then(|s| s.int("blend_type").ok()).unwrap_or(0);
        }
        f.v.int("custom1").unwrap_or(0)
    }
    pub fn bright_pattern(&self, n: &Node<'a>, s: &Sock<'a>) -> Option<(u64, Chan)> {
        let (f, _) = self.src(n, s)?;
        let (_, sides) = self.mix_sides(f)?;
        if !matches!(self.mix_type(f), 1 | 4 | 8 | 10) {
            return sides.iter().find_map(|s2| self.bright_pattern(f, s2));
        }
        sides.iter().find_map(|s2| self.channel(f, s2, 3))
    }
    pub fn color_image(&self, n: &Node<'a>, s: &Sock<'a>, depth: usize) -> Option<u64> {
        let (f, _) = self.src(n, s)?;
        if f.idname == "ShaderNodeTexImage" {
            return Self::image_of(f).filter(|_| self.by_uv(f));
        }
        if depth == 0 {
            return None;
        }
        if let Some((fac, sides)) = self.mix_sides(f) {
            for (k, s2) in Self::mix_order(fac, sides).into_iter().enumerate() {
                if self.src(f, s2).is_none() {
                    if fac.is_some() && k == 0 {
                        return None;
                    }
                    continue;
                }
                if let Some(im) = self.color_image(f, s2, depth - 1) {
                    return Some(im);
                }
            }
            return None;
        }
        let through = match f.idname.as_str() {
            "ShaderNodeHueSaturation" | "ShaderNodeRGBCurve" | "ShaderNodeBrightContrast" | "ShaderNodeGamma" => "Color",
            "NodeReroute" => "Input",
            _ => return None,
        };
        self.color_image(f, f.input(through)?, depth - 1)
    }
    pub fn color_const(&self, n: &Node<'a>, s: &Sock<'a>, depth: usize) -> Option<[f32; 4]> {
        let Some((f, _)) = self.src(n, s) else { return self.rgba(s) };
        if depth == 0 {
            return None;
        }
        if let Some((fac, sides)) = self.mix_sides(f) {
            return Self::mix_order(fac, sides).into_iter().find_map(|s2| self.color_const(f, s2, depth - 1));
        }
        match f.idname.as_str() {
            "ShaderNodeHueSaturation" | "ShaderNodeRGBCurve" | "ShaderNodeBrightContrast" | "ShaderNodeGamma" => self.color_const(f, f.input("Color")?, depth - 1),
            _ => None,
        }
    }
    pub fn channel(&self, n: &Node<'a>, s: &Sock<'a>, depth: usize) -> Option<(u64, Chan)> {
        let (f, out) = self.src(n, s)?;
        match f.idname.as_str() {
            "ShaderNodeTexImage" => Some((Self::image_of(f).filter(|_| self.by_uv(f))?, if out == "Alpha" { Chan::A } else { Chan::Luma })),
            "ShaderNodeSeparateRGB" | "ShaderNodeSeparateColor" | "ShaderNodeSeparateXYZ" => {
                let c = match out.chars().next()? {
                    'R' | 'X' => Chan::R,
                    'G' | 'Y' => Chan::G,
                    'B' | 'Z' => Chan::B,
                    _ => return None,
                };
                let (g, o2) = self.src(f, f.any(&["Image", "Color", "Vector"])?)?;
                Some((Self::image_of(g).filter(|_| o2 != "Alpha" && self.by_uv(g))?, c))
            }
            "ShaderNodeValToRGB" | "ShaderNodeMath" | "ShaderNodeMapRange" | "ShaderNodeClamp" | "NodeReroute" if depth > 0 => f.ins.iter().find_map(|s2| self.channel(f, s2, depth - 1)),
            _ => None,
        }
    }
    pub fn any_image(&self, n: &Node<'a>, s: &Sock<'a>, prefer: &[&str], depth: usize) -> Option<u64> {
        let (f, _) = self.src(n, s)?;
        if f.idname == "ShaderNodeTexImage" {
            return Self::image_of(f);
        }
        if depth == 0 {
            return None;
        }
        let first = f.ins.iter().filter(|i| prefer.contains(&i.name.as_str()));
        let rest = f.ins.iter().filter(|i| !prefer.contains(&i.name.as_str()) && i.name != "Fac" && i.name != "Factor");
        first.chain(rest).find_map(|i| self.any_image(f, i, prefer, depth - 1))
    }
    pub fn rgba(&self, s: &Sock<'a>) -> Option<[f32; 4]> {
        let v = s.v.b.view_as(s.v.ptr("default_value").ok()?, "bNodeSocketValueRGBA").ok()??.f32n("value", 4).ok()?;
        Some([v[0], v[1], v[2], v[3]])
    }
    pub fn float(&self, n: &Node<'a>, s: &Sock<'a>) -> Option<f32> {
        if self.src(n, s).is_some() {
            return None;
        }
        s.v.b.view_as(s.v.ptr("default_value").ok()?, "bNodeSocketValueFloat").ok()??.f32("value").ok()
    }
    fn outputs(&self) -> Vec<&Node<'a>> {
        self.nodes.iter().filter(|n| n.idname == "ShaderNodeOutputMaterial").collect()
    }
    pub fn volume_only(&self) -> bool {
        let outs = self.outputs();
        !outs.is_empty() && outs.iter().all(|o| !self.linked(o, "Surface")) && outs.iter().any(|o| self.linked(o, "Volume"))
    }
    pub fn volume(&self) -> Option<&Node<'a>> {
        self.outputs().into_iter().find_map(|o| Some(self.src(o, o.input("Volume")?)?.0))
    }
    pub fn leaves(&self) -> Vec<Leaf<'_, 'a>> {
        let mut out = Vec::new();
        let mut todo: Vec<Leaf<'_, 'a>> = self.outputs().into_iter().filter_map(|o| Some(Leaf { node: self.src(o, o.input("Surface")?)?.0, weight: 1.0, blend: None, alpha_w: 1.0, alpha: None, unknown: false })).collect();
        let mut steps = 0;
        while let Some(l) = todo.pop() {
            steps += 1;
            if steps > 512 {
                break;
            }
            let n = l.node;
            let shaders: Vec<&Sock<'a>> = n.ins.iter().filter(|s| s.name == "Shader").collect();
            match n.idname.as_str() {
                "ShaderNodeMixShader" if shaders.len() == 2 => {
                    let fac = n.any(&["Fac", "Factor"]);
                    let konst = fac.and_then(|f| self.float(n, f));
                    let mask = fac.filter(|_| konst.is_none()).and_then(|f| self.channel(n, f, 4));
                    for k in 0..2 {
                        let Some((child, _)) = self.src(n, shaders[k]) else { continue };
                        let other = self.src(n, shaders[1 - k]).map(|x| x.0.idname.as_str());
                        let is_alpha = matches!(other, None | Some("ShaderNodeBsdfTransparent"));
                        let mut c = Leaf { node: child, weight: l.weight, blend: l.blend, alpha_w: l.alpha_w, alpha: l.alpha, unknown: l.unknown };
                        match (konst, mask) {
                            (Some(f), _) => {
                                let w = if k == 0 { 1.0 - f } else { f }.clamp(0.0, 1.0);
                                if is_alpha { c.alpha_w *= w } else { c.weight *= w }
                            }
                            (None, Some((im, ch))) => {
                                if is_alpha { c.alpha = Some((im, ch, k == 0)) } else { c.blend = Some((im, ch, k == 0)) }
                            }
                            (None, None) => c.unknown = true,
                        }
                        todo.push(c);
                    }
                }
                "ShaderNodeAddShader" => {
                    for s in shaders {
                        if let Some((child, _)) = self.src(n, s) {
                            todo.push(Leaf { node: child, weight: l.weight, blend: l.blend, alpha_w: l.alpha_w, alpha: l.alpha, unknown: l.unknown });
                        }
                    }
                }
                _ => out.push(l),
            }
        }
        out
    }
}
