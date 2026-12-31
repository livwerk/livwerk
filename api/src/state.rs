use crate::migrate::{MigrateFn, Migration};
use crate::{ApiError, Ctx, Doc, Value};

pub type SaveFn = fn(&Ctx, &mut Doc);
pub type LoadFn = fn(&mut Ctx, &Doc) -> Result<(), ApiError>;
pub type CheckFn = fn(&Ctx, &mut Vec<String>);

#[derive(Clone, Copy, Debug)]
pub struct Field {
    pub path: &'static str,
    pub ty: &'static str,
    pub doc: &'static str,
    pub example: &'static str,
}

pub struct StateDef {
    pub name: &'static str,
    pub doc: &'static str,
    pub covers: &'static [&'static str],
    pub exact: bool,
    pub save: SaveFn,
    pub load: LoadFn,
    pub check: Option<CheckFn>,
    pub fields: Vec<Field>,
    pub version: u32,
    pub migrations: Vec<Migration>,
    pub script: bool,
    pub taken: bool,
}

impl StateDef {
    pub fn new(name: &'static str, doc: &'static str, save: SaveFn, load: LoadFn) -> StateDef {
        StateDef { name, doc, covers: &[], exact: true, save, load, check: None, fields: Vec::new(), version: 1, migrations: Vec::new(), script: false, taken: false }
    }
    pub fn save_to(&self, ctx: &Ctx, doc: &mut Doc) {
        if self.script { crate::registry::script_save(ctx, doc, self.name) } else { (self.save)(ctx, doc) }
    }
    pub fn load_from(&self, ctx: &mut Ctx, doc: &Doc) -> Result<(), ApiError> {
        if self.script { crate::registry::script_load(ctx, doc, self.name) } else { (self.load)(ctx, doc) }
    }
    pub fn version(mut self, v: u32) -> StateDef {
        self.version = v;
        self
    }
    pub fn migrate(mut self, from: u32, run: MigrateFn, sample: &'static str, digest: &'static str) -> StateDef {
        self.migrations.push(Migration { from, run, sample, digest });
        self
    }
    pub fn field(mut self, path: &'static str, ty: &'static str, doc: &'static str, example: &'static str) -> StateDef {
        self.fields.push(Field { path, ty, doc, example });
        self
    }
    pub fn covers(mut self, modules: &'static [&'static str]) -> StateDef {
        self.covers = modules;
        self
    }
    pub fn inexact(mut self) -> StateDef {
        self.exact = false;
        self
    }
    pub fn check(mut self, f: CheckFn) -> StateDef {
        self.check = Some(f);
        self
    }
}

pub struct ViewDef {
    pub name: &'static str,
    pub doc: &'static str,
    pub build: fn(&Ctx, &Value, &mut Doc),
}

pub type AfterSystem = fn(&mut Ctx, &[StateDef], &[ViewDef], &'static str, &'static str);
