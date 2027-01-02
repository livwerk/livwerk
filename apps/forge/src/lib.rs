mod air; mod air_cloud; mod cmd_air; mod land; mod cmd_land; mod cmd_fur; mod fur; mod fur_cast; mod fur_comb; mod fur_plan; mod fur_soak; mod fur_sway; mod reel_coat; mod ride;
mod args; mod ask; mod atlas; mod audit; mod audit_view; mod bake; mod bake2; mod bale; mod ballnrm; mod blend; mod blend_anim;
mod blend_assets; mod blend_attr; mod blend_bbone; mod blend_bbskin; mod blend_bones; mod blend_bpt; mod blend_check; mod blend_clips; mod blend_con;
mod blend_conact; mod blend_concurve; mod blend_coneval; mod blend_contrack; mod blend_curve; mod blend_drv; mod blend_drveval; mod blend_expr;
mod blend_fmod; mod blend_idprop; mod blend_ik; mod blend_ikjac; mod blend_ikm; mod blend_ikrun; mod blend_iksolve; mod blend_ikstep;
mod blend_iktree; mod blend_keys; mod blend_m4; mod blend_mat; mod blend_mesh; mod blend_mirror; mod blend_nurbs; mod blend_obj; mod blend_objcurve;
mod blend_out; mod blend_pose; mod blend_rig; mod blend_rigrep; mod blend_rot; mod blend_scene; mod blend_skin; mod blend_smesh; mod blend_soltar;
mod blend_solve; mod blend_space; mod blend_splineik; mod blend_tree; mod blend_unz; mod blend_view; mod blend_vis; mod book; mod budget; mod budget_draw; mod budget_join; mod budget_level; mod budget_say; mod budget_tex; mod budget_tris;


mod cam; mod clay; mod cli; mod cling; mod clip; mod cloth; mod cloth_line; mod cloth_make; mod cloth_net; mod cloth_patch; mod cloth_shirr; mod cloth_touch; mod cma; mod cmd_act; mod cmd_anim; mod cmd_anim2;
mod cmd_bake; mod cmd_blend; mod cmd_card; mod cmd_char; mod cmd_clean; mod cmd_clip; mod cmd_cloth; mod cmd_crowd; mod cmd_curvy; mod cmd_csg; mod cmd_edit; mod cmd_extra;
mod cmd_film; mod cmd_film_pass; mod cmd_folds; mod cmd_form; mod cmd_fuse; mod cmd_geo; mod cmd_geo2; mod cmd_grime; mod cmd_hand; mod cmd_garden;
mod cmd_heightfield; mod cmd_img; mod cmd_inst; mod cmd_io; mod cmd_layers; mod cmd_mesh; mod cmd_morph;
mod cmd_morph2; mod cmd_pbr; mod cmd_pose; mod cmd_probe; mod cmd_reel; mod cmd_ref; mod cmd_retopo; mod cmd_rig; mod cmd_rig2; mod cmd_scene;
mod cmd_sculpt; mod cmd_sel; mod cmd_sew; mod cmd_shade; mod cmd_shape; mod cmd_sim; mod cmd_time; mod cmd_smoke; mod cmd_solid; mod cmd_stock; mod cmd_stone; mod cmd_tex;
mod cmd_tree; mod cmd_uv; mod cmd_water; mod color; mod compare; mod course; mod crew; mod crowd; mod crowd_ban; mod crowd_land; mod curvy; mod datatex; mod context; mod imprint; mod closeup; mod changes; mod locks; mod more; mod hand_off; mod extract; mod defs; mod relate; mod room_free; mod quality; mod glb_same; mod describe; mod dim; mod draft; mod drawing; mod drift; mod drift_form; mod drip; mod env; mod exr; 
mod fbx; mod fbx_mesh; mod fbx_node; mod fbx_tex; mod feel; mod fence; mod file_out; mod fit; mod fit_grain; mod fit_img; mod fit_tex; mod flaw; mod flakes; mod fmesh_out; mod folds; mod garden; 
mod gather; mod glb_act; mod glb_bake; mod glb_chan; mod glb_gear; mod glb_in; mod glb_inst; mod glb_mat_ext; mod glb_out; mod glb_pack; mod glb_pic; mod glb_rig;
mod glb_scene; mod glb_uv; mod gltf_in; mod goals; 
mod hand; mod heaven; mod help; mod ik; mod imgfile;
mod import; mod ink; mod inspect; mod jslib; mod keep; mod kin; mod ktx; mod lantern; mod layer_mask; mod lit; mod live; mod lock; mod lodgen; mod low; mod mass; mod mate; mod mate_solve; mod mate_tell; mod mathop; mod measure; mod mip; mod mixer; mod model_in; mod morph; mod moss; mod motion; mod npz; mod obj; mod outro;
mod paint; mod panel; mod photo; mod pkg; mod pkgs; mod plume; mod pool; mod pose; mod pour; mod press; mod print; mod project; mod project_fill; mod quilt;
mod rain; mod rays; mod reel; mod reel_cast; mod reel_keep; mod reel_post; mod tune; mod reel_fast; mod reel_clean; mod reel_hit; mod reel_draw; mod reel_out; mod reel_skin; mod reel_watch; mod refcam;
mod relief; mod retarget; mod rewrite; mod rigfit; mod rise; mod route; mod route_room; 

mod runout; mod scene; mod script; mod seen; mod sel; mod selcolor; mod serve; 
mod sha256; mod shade_memo; mod shelf; mod sight; mod sim; mod sim_fill; mod sim_flow; mod sim_hits; mod sim_keep; mod sim_make; mod sim_rope; mod sim_soft; mod sim_step; mod sim_watch; 
mod slice; mod smoke; mod space; mod splash; mod splat_ply; mod spray; mod stage; mod steps; mod still; mod stock_bake; mod stock_bark; mod stock_bed; mod stock_cast; mod stock_cut; mod stock_metal; mod stock_rock; mod stock_slab; mod stock_stone; mod stock_trowel; mod stock_wood; mod stow; mod stroke; mod studio;
mod surface; mod swe; mod sweep; mod talk; mod thaw; mod toon; mod tide; mod sea;
mod types; mod types_ts; mod unit; mod usda; mod vary; mod version; mod view; mod voice; mod way; mod wear; mod wear_size; mod zone;
mod disk; mod team; mod world;
mod style; mod support; mod surface_more;
mod digest;
pub mod kit;
use forge_mesh::{bite, bool_class, boolean, carry, charts, csg, decim, decim_wide, dent, drape, facet_uv, fair, fastuv, fill, fillet, flex, flip, frac, fuse, gap, grid, grow, hem, kd, laid, loft, lscm, manifold, par, patch, q, qstats, quad, ray, remesh, retopo, rig, rim, rims, rmesh, sdf, selfhit, sew, sew_panel, sheet, shell, simplify, simplify_uv, sm, solid, stone, text3d, thin, thread, tnoise, touch, tree, tree_age, tree_light, tree_mesh, trim, ttf, turned, unwrap, visible, vox, warp, weights, wtransfer};
#[cfg(any(target_arch = "wasm32", feature = "node"))]
extern crate engine_jsweb as engine_jshost;
#[cfg(target_arch = "wasm32")]
pub mod web;

use engine_api::{Ctx, Plugin, Registry};

pub fn fnv(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ *b as u64).wrapping_mul(0x0000_0100_0000_01b3))
}

pub struct ForgePlugin;

impl Plugin for ForgePlugin {
    fn name(&self) -> &'static str {
        "forge"
    }
    fn register(&self, reg: &mut Registry, _ctx: &mut Ctx) {
        reg.init(|ctx| {
            ctx.insert(stage::Stage::default());
        });
        cmd_mesh::register(reg);
        cmd_heightfield::register(reg);
        cmd_edit::register(reg);
        ballnrm::register(reg);
        cmd_shape::register(reg);
        cmd_csg::register(reg);
        cmd_io::register(reg);
        cmd_blend::register(reg);
        cmd_clean::register(reg);
        low::register(reg);
        cmd_tex::register(reg);
        cmd_bake::register(reg);
        cmd_card::register(reg);
        cmd_tree::register(reg);
        cmd_uv::register(reg);
        cmd_rig::register(reg);
        cmd_rig2::register(reg);
        cmd_char::register(reg);
        cmd_morph::register(reg);
        cmd_clip::register(reg);
        cmd_anim::register(reg);
        cmd_act::register(reg);
        cmd_time::register(reg);
        clay::register(reg);
        cmd_film::register(reg);
        cmd_reel::register(reg);
        still::register(reg);
        cmd_curvy::register(reg);
        cmd_sim::register(reg);
        cmd_fur::register(reg);
        cmd_air::register(reg);
        cmd_land::register(reg);
        sea::register(reg);
        cmd_smoke::register(reg);
        cmd_water::register(reg);
        cmd_geo::register(reg);
        cmd_sew::register(reg);
        cmd_cloth::register(reg);
        cmd_retopo::register(reg);
        cmd_img::register(reg);
        cmd_sel::register(reg);
        cmd_pose::register(reg);
        cmd_solid::register(reg);
        cmd_inst::register(reg);
        cmd_extra::register(reg);
        cmd_form::register(reg);
        cmd_probe::register(reg);
        cmd_shade::register(reg);
        cmd_sculpt::register(reg);
        cmd_fuse::register(reg);
        cmd_pbr::register(reg);
        cmd_layers::register(reg);
        surface::register(reg);
        wear::register(reg);
        cmd_stock::register(reg);
        press::register(reg);
        paint::register(reg);
        cmd_stone::register(reg);
        cmd_ref::register(reg);
        cmd_scene::register(reg);
        cmd_grime::register(reg);
        cmd_hand::register(reg);
        cmd_folds::register(reg);
    }
}

pub(crate) fn pid() -> u32 {
    if cfg!(target_arch = "wasm32") { 1 } else { std::process::id() }
}

pub(crate) fn temp() -> std::path::PathBuf {
    if cfg!(target_arch = "wasm32") { "/tmp".into() } else { std::env::temp_dir() }
}


pub fn boot() -> (Registry, Ctx) {
    boot_with(&[])
}

mod gpu;
mod runtime;
mod material;
mod light;
mod light_local;

pub fn boot_with(extra: &[&dyn Plugin]) -> (Registry, Ctx) {
    let (mut reg, mut ctx) = (Registry::new(), Ctx::new());
    reg.add_plugin(&runtime::Runtime, &mut ctx);
    reg.add_plugin(&ForgePlugin, &mut ctx);
    for plugin in extra { reg.add_plugin(*plugin, &mut ctx); }
    (reg, ctx)
}

fn setting(key: &str) -> Option<std::ffi::OsString> {
    std::env::var_os(format!("LIVWERK_{key}")).or_else(|| std::env::var_os(format!("FORGE_{key}")))
}
