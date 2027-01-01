pub mod body;
pub mod cloth;
pub mod cloth_feel;
pub mod cord;
pub mod grid;
pub mod jelly;
pub mod lattice;
pub mod rope;
pub mod wall;

pub const SOURCE: [&str; 9] = [include_str!("body.rs"), include_str!("cloth.rs"), include_str!("cloth_feel.rs"), include_str!("cord.rs"), include_str!("grid.rs"), include_str!("jelly.rs"), include_str!("lattice.rs"), include_str!("rope.rs"), include_str!("wall.rs")];
