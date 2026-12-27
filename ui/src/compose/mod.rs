//! The frame: cells through the palette, the chrome, the slots' text (ui/spec.html, How it is
//! built and held: the code's shape). It never calls the engine and never asks the time: the app
//! hands it a scene and the session's frame.

pub mod chrome;
pub mod circuit;
pub mod cover;
pub mod dial;
pub mod dust;
pub mod gate;
pub mod gpu;
pub mod halo;
pub mod hand;
pub mod join;
pub mod kit;
pub mod lattice;
pub mod overlay;
pub mod post;
pub mod reticle;
pub mod textures;
pub mod vis;

/// The kit's tokens and faces, its lines of words, its icons: the controls' crate has them (`ui/controls`), and what is drawn beside the
/// controls here takes them from it.
pub use controls::{icons, line, theme};
