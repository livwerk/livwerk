use crate::{ApiError, Ctx, Param, Value, check_args};
use std::collections::BTreeMap;

pub type Handler = fn(&mut Ctx, &Value) -> Result<Value, ApiError>;

pub struct Command {
    pub name: &'static str,
    pub doc: &'static str,
    pub handler: Handler,
    pub params: Vec<Param>,
    pub returns: &'static str,
    pub readonly: bool,
    pub open: bool,
    pub strict: bool,
    pub aside: bool,
    pub example: &'static str,
    pub inner: bool,
    pub plugin: &'static str,
}

impl Command {
    pub fn arg(&mut self, name: &'static str, ty: &'static str, doc: &'static str) -> &mut Command {
        self.params.push(Param { name, ty, default: None, doc });
        self
    }
    pub fn opt(&mut self, name: &'static str, ty: &'static str, default: &'static str, doc: &'static str) -> &mut Command {
        self.params.push(Param { name, ty, default: Some(default), doc });
        self
    }
    pub fn ret(&mut self, ty: &'static str) -> &mut Command {
        self.returns = ty;
        self
    }
    pub fn example(&mut self, args_json: &'static str) -> &mut Command {
        self.example = args_json;
        self
    }
    pub fn readonly(&mut self) -> &mut Command {
        self.readonly = true;
        self
    }
    pub fn aside(&mut self) -> &mut Command {
        (self.readonly, self.aside) = (true, true);
        self
    }
    pub fn open(&mut self) -> &mut Command {
        self.open = true;
        self
    }
    pub fn inner(&mut self) -> &mut Command {
        self.inner = true;
        self
    }
    pub fn no_args(&mut self) -> &mut Command {
        self.strict = true;
        self
    }
}

pub trait Plugin {
    fn name(&self) -> &'static str;
    fn register(&self, reg: &mut Registry, ctx: &mut Ctx);
}

#[derive(Default)]
pub struct Registry {
    commands: BTreeMap<&'static str, Command>,
    registering: &'static str,
    inits: Vec<fn(&mut Ctx)>,
}

impl Registry {
    pub fn new() -> Registry {
        Registry::default()
    }

    pub fn add_plugin(&mut self, p: &dyn Plugin, ctx: &mut Ctx) {
        let n = self.inits.len();
        self.registering = p.name();
        p.register(self, ctx);
        self.registering = "";
        for f in &self.inits[n..] {
            f(ctx);
        }
    }

    pub fn init(&mut self, f: fn(&mut Ctx)) {
        self.inits.push(f);
    }

    pub fn command(&mut self, name: &'static str, doc: &'static str, handler: Handler) -> &mut Command {
        assert!(!self.commands.contains_key(name), "command {name} is registered twice");
        self.commands.entry(name).or_insert(Command { name, doc, handler, params: Vec::new(), returns: "", readonly: false, open: false, strict: false, aside: false, example: "", inner: false, plugin: self.registering })
    }

    pub fn command_info(&self, name: &str) -> Option<&Command> {
        self.commands.get(name)
    }

    pub fn commands(&self) -> impl Iterator<Item = &Command> {
        self.commands.values()
    }

    pub fn call(&self, ctx: &mut Ctx, name: &str, args: &Value) -> Result<Value, ApiError> {
        let c = self.commands.get(name).ok_or_else(|| {
            let module = name.split('.').next().unwrap_or(name);
            let near: Vec<&str> = self.commands.keys().copied().filter(|k| k.starts_with(module) || name.split('.').nth(1).is_some_and(|a| k.ends_with(a))).take(8).collect();
            ApiError::not_found(format!("Unknown command {name}")).with("similar", near).hint("engine.commands lists all commands and arguments")
        })?;
        check_args(c, args)?;
        (c.handler)(ctx, args)
    }
}
