pub mod body;
pub mod cloth;
pub mod cloth_feel;
pub mod cord;
pub mod grid;
pub mod jelly;
pub mod jet;
pub mod lattice;
pub mod fill;
pub mod liquid;
pub mod liquid_feel;
pub mod near;
pub mod rope;
pub mod skin;
pub mod spout;
pub mod wall;

pub const SOURCE: [&str; 17] = [include_str!("body.rs"), include_str!("cloth.rs"), include_str!("cloth_feel.rs"), include_str!("cord.rs"), include_str!("grid.rs"), include_str!("jelly.rs"), include_str!("jelly_push.rs"), include_str!("jet.rs"), include_str!("lattice.rs"), include_str!("fill.rs"), include_str!("liquid.rs"), include_str!("liquid_feel.rs"), include_str!("near.rs"), include_str!("rope.rs"), include_str!("skin.rs"), include_str!("spout.rs"), include_str!("wall.rs")];
