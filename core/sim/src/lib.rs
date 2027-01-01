pub mod body;
pub mod cloth;
pub mod cloth_feel;
pub mod grid;
pub mod jelly;
pub mod lattice;
pub mod wall;

pub const SOURCE: [&str; 7] = [include_str!("body.rs"), include_str!("cloth.rs"), include_str!("cloth_feel.rs"), include_str!("grid.rs"), include_str!("jelly.rs"), include_str!("lattice.rs"), include_str!("wall.rs")];
