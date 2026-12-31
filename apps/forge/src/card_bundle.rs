use super::{ApiError, Path, Read, SIZE, card_name, Value, bad, clean, describe_card, detail, io, open_limited, parse_card};
use crate::bale;

pub(crate) fn attachment(argv: &[String], extra: &[&dyn engine_api::Plugin]) -> Result<Option<Vec<u8>>, ApiError> {
    let args: Vec<_> = argv.iter().map(String::as_str).filter(|a| !matches!(*a, "--quiet" | "--json")).collect();
    if !args.contains(&"pack") || !args.iter().any(|a| *a == "--card" || a.starts_with("--card=")) { return Ok(None); }
    let usage = || ApiError::bad_args("livwerk pack <可信工厂.livwerk.js> --card <已有卡.livwerk.json> [--out 名.livwerk.zip]");
    let ["pack", src, "--card", file, rest @ ..] = args.as_slice() else { return Err(usage()) };
    if !clean(src) || src.starts_with("part:") || !crate::pkg::script_name(src) || !Path::new(src).is_file() || !card_name(file)
        || !(rest.is_empty() || matches!(rest, ["--out", out] if clean(out) && bale::is(out))) { return Err(usage()); }
    let card = detail::load(file)?;
    let (reg, ctx) = crate::boot_with(extra);
    let core = crate::script::Core::new(reg, ctx);
    let desc = crate::describe::read(core, &[(*src).to_owned(), "--describe".into()])?;
    let path = engine_jshost::tidy(&std::path::absolute(src).map_err(io)?);
    if describe_card(&path, &desc)? != card { return Err(ApiError::bad_args("作者附卡与当前工厂导出的能力卡不一致")); }
    let bytes = card.to_string().into_bytes();
    if bytes.len() > SIZE as usize { return Err(bad()); }
    Ok(Some(bytes))
}

pub(super) fn read(path: &Path) -> Result<Value, ApiError> {
    read_counted(path, &mut 0)
}

pub(super) fn read_counted(path: &Path, total: &mut usize) -> Result<Value, ApiError> {
    let mut data = Vec::new();
    open_limited(path, false, bale::LIMIT)?.take(bale::LIMIT + 1).read_to_end(&mut data).map_err(io)?;
    let bytes = bale::embedded(&data).ok_or_else(|| ApiError::bad_args("无作者附卡、包格式不明确或超限，不运行源码"))?;
    *total += bytes.len();
    parse_card(&bytes, true)
}
