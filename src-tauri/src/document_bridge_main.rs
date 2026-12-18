//! Standalone document bridge root: identical authority and scene conversion to MAX.
mod editor_document;
mod render_scene_adapter;
#[path="bin/rw_kernel_document_bridge.rs"]
mod bridge;
fn main(){bridge::main()}
