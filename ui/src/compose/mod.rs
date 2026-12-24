//! The frame: cells through the palette, the chrome, the slots' text (ui/spec.html, How it is
//! built and held: the code's shape). It never calls the engine and never asks the time: the app
//! hands it a scene and the session's frame.

pub mod chrome;
pub mod circuit;
pub mod cover;
pub mod dial;
pub mod gate;
pub mod gpu;
pub mod halo;
pub mod icons;
pub mod join;
pub mod kit;
pub mod lattice;
pub mod line;
pub mod overlay;
pub mod post;
pub mod reticle;
pub mod textures;
pub mod theme;
pub mod vis;
