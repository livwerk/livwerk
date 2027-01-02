use engine_api::{Command, Registry};
use std::collections::BTreeMap;

const SCRIPT: &[&str] = &[
    "declare var fm: { [name: string]: (...a: number[]) => number; sin(x: number): number; cos(x: number): number; tan(x: number): number; asin(x: number): number; acos(x: number): number; atan(x: number): number; atan2(y: number, x: number): number; exp(x: number): number; log(x: number): number; pow(x: number, y: number): number; sqrt(x: number): number };",
    "declare function sind(deg: number): number;",
    "declare function cosd(deg: number): number;",
    "declare function tand(deg: number): number;",
    "declare function asind(x: number): number;",
    "declare function acosd(x: number): number;",
    "declare function atand(x: number): number;",
    "declare function atan2d(y: number, x: number): number;",
    "declare function rand(n: number): number;",
    "declare function mod(a: number, b: number): number;",
    "declare function round(x: number): number;",
    "declare function clamp(x: number, lo: number, hi: number): number;",
    "declare function lerp(a: number, b: number, t: number): number;",
    "declare function show(x: number): string;",
    "declare function num(x: number): number;",
    "declare function flag(x: number): boolean;",
    "declare function text(x: unknown): string;",
    "",
];
use crate::defs::KIT;

fn key(name: &str) -> String {
    let ok = name.chars().next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_' || c == '$') && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$');
    if ok { name.to_string() } else { serde_json::to_string(name).unwrap_or_default() }
}

fn ty(s: &str) -> &str {
    if crate::types_ts::valid(s) { s } else { "any" }
}

fn required(c: &Command) -> bool {
    crate::studio::params(c).iter().any(|p| p.default.is_none())
}

fn entry(out: &mut Vec<String>, c: &Command) {
    out.push(format!("  {}: {{", serde_json::to_string(c.name).unwrap_or_default()));
    if c.params.is_empty() {
        out.push("    args: {};".into());
    } else {
        out.push("    args: {".into());
        for p in crate::studio::params(c) {
            out.push(format!("      {}{}: {};", key(p.name), if p.default.is_none() { "" } else { "?" }, ty(p.ty)));
        }
        out.push("    };".into());
    }
    out.push(format!("    ret: {};", if c.returns.is_empty() { "any" } else { ty(c.returns) }));
    out.push("  };".into());
}

pub fn dts(reg: &Registry) -> String {
    let rank = |c: &Command| match c.plugin { "forge" => 0usize, "core" => 2, _ => 1 };
    let mut cmds: Vec<&Command> = crate::studio::commands(reg).filter(|c| !c.inner).collect();
    cmds.sort_by_key(|c| rank(c));
    let mut out = Vec::new();
    for s in cmds.chunk_by(|a, b| rank(a) == rank(b)) {
        out.push("interface LivwerkCommands {".to_string());
        s.iter().for_each(|c| entry(&mut out, c));
        out.push("}".into());
        out.push(String::new());
    }
    out.extend(
        [
            "type LivwerkName = keyof LivwerkCommands;",
            "type LivwerkArgs<K extends LivwerkName> = LivwerkCommands[K][\"args\"];",
            "type LivwerkRet<K extends LivwerkName> = LivwerkCommands[K][\"ret\"];",
            "interface LivwerkCheckFailed { failed: true; code: string; msg: string; ctx?: Record<string, unknown>; hint?: string }",
            "type LivwerkVars = Record<string, any>;",
            "",
            "interface Livwerk {",
            "  call<K extends LivwerkName>(name: K, ...args: {} extends LivwerkArgs<K> ? [args?: LivwerkArgs<K>] : [args: LivwerkArgs<K>]): LivwerkRet<K>;",
            "  call(name: string, args?: unknown): any;",
            "  var<T extends number | string>(name: string, dflt: T): number | string;",
            "  var(name: string): number | string | undefined;",
            "  echo(text: unknown): void;",
            "  vars(o?: Record<string, number | string>, base?: Record<string, string>): LivwerkVars;",
            "  def(vars: LivwerkVars, name: string, value: number): void;",
            "  repeat(vars: LivwerkVars, name: string, n: number, body: () => void): void;",
        ]
        .map(String::from),
    );
    let mut groups: BTreeMap<&str, Vec<(usize, &Command)>> = BTreeMap::new();
    for c in &cmds {
        if let Some((g, rest)) = c.name.split_once('.')
            && !rest.contains('.')
        {
            groups.entry(g).or_default().push((rank(c), *c));
        }
    }
    let mut order: Vec<(usize, &str)> = groups.iter().map(|(g, list)| (list.iter().map(|x| x.0).min().unwrap_or(0), *g)).collect();
    order.sort();
    for (_, g) in order {
        let mut list = groups[g].clone();
        list.sort_by_key(|x| (x.0, x.1.name));
        out.push(format!("  {}: {{", key(g)));
        for (_, c) in list {
            let n = serde_json::to_string(c.name).unwrap_or_default();
            out.push(format!("    {}(args{}: LivwerkArgs<{n}>): LivwerkRet<{n}>;", key(c.name.split_once('.').map_or(c.name, |x| x.1)), if required(c) { "" } else { "?" }));
        }
        out.push("  };".into());
    }
    out.push("}".into());
    out.push("declare var livwerk: Livwerk;".into());
    out.push("declare var forge: Livwerk;".into());
    for suffix in ["", "Commands", "Name", "Vars", "CheckFailed"] {
        out.push(format!("type Forge{suffix} = Livwerk{suffix};"));
    }
    out.push("type ForgeArgs<K extends LivwerkName> = LivwerkArgs<K>;".into());
    out.push("type ForgeRet<K extends LivwerkName> = LivwerkRet<K>;".into());
    out.push(String::new());
    out.extend(SCRIPT.iter().copied().map(String::from));
    out.push(KIT.trim_end().into());
    let body = out.join("\n").lines().map(|line| line.strip_prefix("declare ").unwrap_or(line)).collect::<Vec<_>>().join("\n");
    format!("declare module \"livwerk\" {{\n{body}\n}}\ndeclare module \"forge\" {{ export * from \"livwerk\"; }}\n{}", include_str!("kit/modules.d.ts"))
}

fn exported(line: &str) -> Option<&str> {
    line.strip_prefix("declare function ").or_else(|| line.strip_prefix("declare var "))
}

fn symbol(s: &str) -> &str {
    s.split(|c: char| !c.is_ascii_alphanumeric() && c != '_' && c != '$').next().unwrap_or_default()
}

fn declarations() -> Vec<String> {
    let mut out = Vec::<String>::new();
    for line in SCRIPT.iter().copied().chain(KIT.lines()) {
        if line.starts_with([' ', '}']) {
            if let Some(last) = out.last_mut() {
                last.push(' ');
                last.push_str(line.trim());
            }
        } else {
            let row = exported(line).or_else(|| ["declare const ", "type ", "interface "].iter().find_map(|p| line.strip_prefix(*p)));
            out.push(row.unwrap_or_default().to_owned());
        }
    }
    out.retain(|s| !symbol(s).is_empty());
    out
}

fn parts(s: &str, sep: char) -> impl Iterator<Item = &str> {
    let (mut depth, mut quote, mut escaped, mut equals) = (0usize, None, false, false);
    s.split(move |c| {
        if let Some(q) = quote {
            if !escaped && c == q {
                quote = None;
            }
            escaped = !escaped && c == '\\';
            return false;
        }
        match c {
            '\'' | '"' | '`' => quote = Some(c),
            '(' | '{' | '[' | '<' => depth += 1,
            '>' if equals => {}
            ')' | '}' | ']' | '>' => depth = depth.saturating_sub(1),
            _ => {}
        }
        equals = c == '=';
        depth == 0 && c == sep
    }).map(str::trim).filter(|part| !part.is_empty())
}

const COMMON: &[&str] = &["V3", "Piece", "Many", "Hex", "MM", "Make", "Where", "Look", "Spot", "Flank", "Side", "Partial", "Record", "Span"];

fn shaped(row: &str) -> Option<String> {
    let (name, ty) = row.split_once(": Shape<")?;
    let (main, other) = ty.trim_end_matches(';').rsplit_once('>')?;
    let mut body = main.to_string();
    for (from, to) in [(" & Make", "; ...common"), (" & Long", "; ...Long")] {
        if let Some(b) = body.strip_suffix(from) {
            body = b.trim_end().strip_suffix('}').map_or(b.to_string(), |b| format!("{}{to} }}", b.trim_end()));
            break;
        }
    }
    Some(format!("{name}(name?, {body}){}", other.replace(" & ", " | ")))
}

fn words(s: &str) -> impl Iterator<Item = &str> {
    s.split(|c: char| !c.is_ascii_alphanumeric() && c != '_').filter(|w| w.starts_with(|c: char| c.is_ascii_uppercase()))
}

fn explained(lines: &[String], defs: &[String], room: u32) -> Vec<String> {
    let mut out = Vec::new();
    let mut used: u32 = lines.iter().map(|l| crate::context::tokens(l)).sum();
    let mut text = lines.join("\n");
    if text.contains("...common") {
        out.push("  common: mat round segs noise crease grain key tags float through".to_string());
    }
    let mut seen = std::collections::BTreeSet::<String>::new();
    let mut skipped = Vec::new();
    for _ in 0..3 {
    let round = std::mem::take(&mut text);
    for w in words(&round).filter(|w| !COMMON.contains(w)) {
        if !seen.insert(w.to_string()) || lines.iter().any(|l| symbol(l) == w) {
            continue;
        }
        for row in defs.iter().filter(|r| symbol(r) == w && !r.contains("=> Piece")).take(1) {
            let plain = row.trim_end_matches(';').replacen("<T>", "", 1);
            let row = if plain.contains(" = ") { plain } else { plain.replacen(" extends Make {", " = { ...common; ", 1).replacen(" {", " = {", if row.contains(" extends ") { 0 } else { 1 }) };
            let cost = crate::context::tokens(&row);
            if cost <= 300 && used + cost <= room {
                used += cost;
                text.push_str(&row);
                out.push(format!("  {row}"));
            } else {
                skipped.push(w.to_string());
            }
        }
    }
    }
    if !skipped.is_empty() {
        out.push(format!("  Not shown: help {}", skipped.join(" ")));
    }
    out
}

fn asked(row: &str, defs: &[String]) -> Option<String> {
    shaped(row).or_else(|| factory(row, defs))
}

fn factory(row: &str, defs: &[String]) -> Option<String> {
    let (name, ty) = row.split_once(": ")?;
    let (kind, args) = ty.strip_suffix('>')?.split_once('<')?;
    let def = defs.iter().find(|s| symbol(s) == kind)?;
    let (params, body) = def.strip_prefix(kind)?.strip_prefix('<')?.split_once("> = {")?;
    let mut forms = parts(body.trim_end().strip_suffix('}')?, ';');
    let first = forms.next()?.strip_prefix('(')?;
    let rest = forms.next()?.strip_prefix('(')?;
    let leading = first.strip_suffix(rest)?.trim_end().strip_suffix(',')?;
    if parts(leading, ',').count() != 1 || forms.next().is_some() {
        return None;
    }
    let args: Vec<_> = parts(args, ',').collect();
    let params: Vec<_> = parts(params, ',').collect();
    if args.len() != params.len() {
        return None;
    }
    let mut call = format!("{name}([{leading},] ");
    for part in rest.split_inclusive(|c: char| !c.is_ascii_alphanumeric()) {
        let word = symbol(part);
        if let Some(i) = params.iter().position(|p| *p == word) {
            call.push_str(args[i]);
            call.push_str(&part[word.len()..]);
        } else {
            call.push_str(part);
        }
    }
    Some(call)
}

fn members(row: &str) -> impl Iterator<Item = &str> {
    let row = row.trim_end_matches(';');
    let body = parts(row, '&').filter_map(|part| {
        let (head, body) = part.split_once('{')?;
        if head.contains('(') || parts(head, '|').count() > 1 || head.trim_end().ends_with('|') {
            return None;
        }
        body.strip_suffix('}')
    }).next().unwrap_or("");
    parts(body, ';').map(|m| m.strip_prefix("readonly ").unwrap_or(m))
}

const SAME: &[(&str, &str)] = &[("sphere", "ball"), ("cylinder", "cyl"), ("extrude", "plate"), ("revolve", "lathe"), ("pipe", "tube"), ("mesh", "solid")];

fn signatures(defs: &[String], key: &str) -> Vec<String> {
    let key = SAME.iter().find(|x| x.0 == key).map_or(key, |x| x.1);
    let mut out = Vec::new();
    if let Some((owner, field)) = key.split_once('.') {
        let wildcard = field == "*";
        let field = field.strip_suffix('?').unwrap_or(field);
        if field.is_empty() || (wildcard && owner.is_empty()) {
            return out;
        }
        for row in defs {
            let name = symbol(row);
            if name != owner && (!owner.is_empty() || !name.starts_with(|c: char| c.is_ascii_uppercase())) {
                continue;
            }
            for m in members(row).filter(|m| wildcard || symbol(m) == field) {
                let field = symbol(m);
                if owner.is_empty() && name != "Piece" && !m[field.len()..].trim_start_matches('?').starts_with(['(', '<']) {
                    continue;
                }
                let m = if m.contains(": Piece[\"") {
                    defs.iter().find(|s| symbol(s) == "Piece").and_then(|s| members(s).find(|p| symbol(p) == field)).unwrap_or(m)
                } else { m };
                let dot = if field.is_empty() { "" } else { "." };
                out.push(format!("{name}{dot}{m}"));
            }
        }
    } else {
        for row in defs.iter().filter(|s| symbol(s) == key) {
            if matches!(key, "Piece" | "scene") {
                let mut list: Vec<_> = members(row).map(symbol).collect();
                list.dedup();
                out.push(format!("{key}: {}", list.join(" ")));
            } else {
                let row = row.trim_end_matches(';');
                out.push(asked(row, defs).unwrap_or_else(|| row.to_owned()));
            }
        }
    }
    out
}

pub fn signatures_for(reg: &Registry, names: &[&str]) -> Result<String, engine_api::ApiError> {
    let defs = declarations();
    let names: Vec<&str> = names.iter().map(|n| SAME.iter().find(|x| x.0 == *n).map_or(*n, |x| x.1)).collect();
    let mut out = Vec::new();
    let mut missing = Vec::new();
    let mut remaining = 8192usize;
    let mut omitted = false;
    for &name in &names {
        let mut found = signatures(&defs, name);
        if found.is_empty() && let Some(c) = crate::studio::info(reg, name.strip_prefix("livwerk.").or_else(|| name.strip_prefix("forge.")).unwrap_or(name)).filter(|c| !c.inner) {
            let args = crate::studio::params(c).into_iter().map(|p| {
                if p.default.is_some() { format!("{}?", p.name) } else { format!("{}: {}", p.name, ty(p.ty)) }
            }).collect::<Vec<_>>();
            found.push(format!("livwerk.{}({{ {} }})", c.name, args.join(", ")));
        }
        if found.is_empty() && !missing.contains(&name) {
            missing.push(name);
        }
        for line in found {
            if !out.contains(&line) {
                if name.ends_with(".*") {
                    let size = line.len() + 1;
                    if size > remaining {
                        omitted = true;
                        break;
                    }
                    remaining -= size;
                }
                out.push(line);
            }
        }
    }
    if !missing.is_empty() {
        let msg = format!("Unknown names: {}. Look each one up with help <name> to see the closest match", missing.join(", "));
        if out.is_empty() && !omitted {
            return Err(engine_api::ApiError::not_found(msg));
        }
        out.push(msg);
    }
    let more = explained(&out, &defs, (crate::help::API - 60) * names.len().clamp(1, 3) as u32);
    let mut seen = std::collections::BTreeSet::new();
    let pages: Vec<String> = names.iter().filter_map(|n| crate::help::page_for(n)).filter(|p| seen.insert(p.clone())).collect();
    let shown: Vec<&&str> = names.iter().filter(|n| crate::help::has_example(n)).collect();
    if let [one] = shown[..] {
        out.push(format!("Example: help {one} example"));
    }
    let at = out.len() - shown.len().min(1).min((shown.len() == 1) as usize);
    out.splice(at..at, more);
    if omitted {
        out.push("More members were left out. Ask for them by name".into());
    }
    if !pages.is_empty() {
        out.push(format!("Guide: {}", pages.iter().take(3).map(|p| format!("help {p}")).collect::<Vec<_>>().join(", ")));
    }
    Ok(out.join("\n"))
}

pub fn heaviest(reg: &Registry) -> (u32, String) {
    let defs = declarations();
    let own = defs.iter().filter(|r| r.contains(": Shape<") || r.contains('(')).map(|r| symbol(r).to_string());
    let piece = defs.iter().find(|r| symbol(r) == "Piece").into_iter().flat_map(|r| members(r)).map(|m| format!(".{}", symbol(m)));
    own.chain(piece).filter(|n| n.len() > 1 && !n.starts_with(|c: char| c.is_ascii_uppercase())).filter_map(|n| Some((crate::context::tokens(&signatures_for(reg, &[&n]).ok()?), n))).max().unwrap_or_default()
}

pub fn closest(name: &str, more: impl Iterator<Item = String>) -> Vec<String> {
    let defs = declarations();
    let bare = name.trim_start_matches('.').to_lowercase();
    let far = |b: &str| {
        let (a, b): (Vec<char>, Vec<char>) = (bare.chars().collect(), b.to_lowercase().chars().collect());
        let mut row: Vec<usize> = (0..=b.len()).collect();
        for i in 1..=a.len() {
            let mut next = vec![i];
            for j in 1..=b.len() {
                next.push((next[j - 1] + 1).min(row[j] + 1).min(row[j - 1] + (a[i - 1] != b[j - 1]) as usize));
            }
            row = next;
        }
        if a.len() == b.len() && a.iter().all(|c| b.contains(c)) && a.iter().zip(&b).filter(|(x, y)| x != y).count() < 3 { row[b.len()].min(1) } else { row[b.len()] }
    };
    let piece = defs.iter().find(|r| symbol(r) == "Piece").into_iter().flat_map(|r| members(r)).map(|m| format!(".{}", symbol(m)));
    let tail = |n: &str| if bare.contains('.') { n.len() } else { n.rfind('.').map_or(0, |i| i + 1) };
    let mut all: Vec<(usize, String)> = defs.iter().filter(|r| !symbol(r).starts_with(|c: char| c.is_ascii_uppercase())).map(|r| symbol(r).to_string()).chain(piece).chain(more).map(|n| {
        let last = &n[tail(&n).min(n.len())..];
        let whole = far(n.trim_start_matches('.'));
        (if last.is_empty() { whole } else { whole.min(far(last)) }, n)
    }).filter(|x| x.0 <= (bare.chars().count() / 3).max(1)).collect();
    all.sort();
    all.dedup();
    all.into_iter().take(4).map(|x| x.1).collect()
}
