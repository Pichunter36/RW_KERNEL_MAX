//! Render Viewer — single ownership boundary for VIEW windows, snapshots and capture.
//! No renderer instances, document state or global UI dependencies.
// Tauri #[command] expands companion __cmd__ macros at its definition site.
// Re-exporting functions does NOT re-export those macros: generate_handler!
// must use the original module-qualified paths. Expose modules only to crate.
pub(crate) mod window;
pub(crate) mod snapshots;
pub(crate) mod screenshot;
pub(crate) mod hdr_roi;
pub(crate) mod hdr_full;
mod exr;
mod hdr_preview;
pub use window::{VIEWER_LABEL,setup,handle_viewer_event,close_with_main};
pub use screenshot::ViewerCaptureState;
