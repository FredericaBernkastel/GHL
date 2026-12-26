//! The tests that have the machine to themselves: they time it, or open a window on the display, or draw pictures for a
//! person to look at. A program apart from `all.rs`, so that none of its tests runs beside them, and so that the ones run by
//! hand on the release build have only this one to compile.

mod common;

mod frame_light;
mod frame_parts;
mod gallery;
mod vis_pace;
mod window;
