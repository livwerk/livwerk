use super::{ApiError, Command, InStep, Registry};
use crate::{Ctx, Phase, Value, check_args};
use std::collections::BTreeMap;

pub(super) fn call_in(commands: &BTreeMap<&'static str, Command>, ctx: &mut Ctx, name: &str, args: &Value) -> Result<Value, ApiError> {
    let c = commands.get(name).ok_or_else(|| {
        let module = name.split('.').next().unwrap_or(name);
        let near: Vec<&str> = commands.keys().copied().filter(|k| k.starts_with(module) || name.split('.').nth(1).is_some_and(|a| k.ends_with(a))).take(8).collect();
        ApiError::not_found(format!("Unknown command {name}")).with("similar", near).hint("engine.commands lists all commands and arguments")
    })?;
    check_args(c, args)?;
    if c.script {
        return Err(ApiError::new("script_command", format!("{name} 是脚本登记的命令:Rust 这边调不到(脚本系统里用 step.call 调,脚本自己会认出来;别处经装配层的命令入口)")));
    }
    (c.handler)(ctx, args)
}

impl Registry {
    pub fn run_phase(&mut self, ctx: &mut Ctx, phase: Phase, dt: f64) {
        if !self.sorted {
            self.systems.sort_by_key(|s| (s.phase, s.order));
            self.sorted = true;
        }
        let (clock, hook) = (self.clock, self.after_system);
        let Registry { systems, states, views, commands, script_host, bulks, hooks, .. } = self;
        let clock = clock.filter(|_| dt != 0.0);
        let mut t0 = clock.map(|c| c());
        for s in systems.iter_mut().filter(|s| s.phase == phase && !s.off) {
            if !s.script {
                (s.run)(ctx, dt);
            } else if let Some(host) = script_host.as_mut() {
                if super::hooks::gated(hooks, ctx, s.name, dt) {
                    continue;
                }
                host.run(&mut InStep { ctx: &mut *ctx, commands: &*commands, states: &*states, bulks: &*bulks }, s.name, dt);
            }
            if let (Some(start), Some(c)) = (t0, clock) {
                let now = c();
                let (ms, t) = (now - start, &mut s.time);
                t.avg = if t.calls == 0 { ms } else { t.avg * 0.95 + ms * 0.05 };
                (t.last, t.max, t.calls, t.sum) = (ms, t.max.max(ms), t.calls + 1, t.sum + ms);
                t0 = Some(now);
            }
            if let Some(h) = hook {
                h(ctx, states, views, phase.name(), s.name);
                t0 = clock.map(|c| c());
            }
        }
    }

    pub fn schedule_sorted(&self) -> Vec<(Phase, i32, &'static str)> {
        let mut v: Vec<_> = self.systems.iter().filter(|s| !s.off).map(|s| (s.phase, s.order, s.name)).collect();
        v.sort_by_key(|(p, o, _)| (*p, *o));
        v
    }

    pub fn schedule(&mut self) -> Vec<(Phase, i32, &'static str)> {
        self.systems.sort_by_key(|s| (s.phase, s.order));
        self.sorted = true;
        self.systems.iter().filter(|s| !s.off).map(|s| (s.phase, s.order, s.name)).collect()
    }
}
