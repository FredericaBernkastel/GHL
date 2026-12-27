//! The interface's tests, a file of this folder a module: one program, so that the library, wgpu and egui are linked once
//! and what the files share (`common`) is compiled once (ui/spec.html, How it is built and held). A test is run by its
//! name, a file's tests by the file's:
//!
//!     cargo test --offline --test all -- the_name_of_a_test
//!     cargo test --offline --test all -- frame::
//!
//! What times the machine or opens a window has a program of its own, `alone.rs`.

mod common;

mod controls;

mod dial;
mod drawn;
mod e2e;
mod edit;
mod files;
mod frame;
mod instruments;
mod keys;
mod layout;
mod light;
mod limits;
mod lint;
mod panel_pointer;
mod panels;
mod rate;
mod readback;
mod rest;
mod results;
mod reticle;
mod rules;
mod scale;
mod screen;
mod settings;
mod spec;
mod start;
mod terms;
mod transport;
mod viewport;
mod vis_catalogue;
mod vis_detail;
mod vis_eng;
mod vis_gate;
mod vis_large;
mod vis_lock;
mod vis_marks;
mod vis_memo;
mod vis_middle;
mod vis_nodata;
mod vis_open;
mod vis_paper;
mod vis_race;
mod vis_results;
mod vis_rules;
mod vis_settings;
mod vis_show;
mod vis_still;
mod vis_table;
mod vis_window;
mod visuals;
mod walkthrough;
