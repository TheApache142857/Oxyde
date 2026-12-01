//! Software renderer for the Oxyde viewport.
//!
//! Draws a display [`Mesh`](oxyde_kernel::Mesh) — shaded faces and their edges — into an
//! RGBA image with a depth buffer, and keeps an id buffer alongside so that the face or
//! edge under any pixel is known exactly (picking). Faces can have a [`Material`]: a
//! colour, an opacity (transparent faces are drawn last, back to front) and a colour
//! texture mapped automatically along the model's axes. A [`Style`] can ask for the
//! part's reflection in a floor under it, and sets the [`DisplayStyle`]: shaded with or
//! without edges, hidden lines removed or visible (dashed, from the depth buffer), or
//! wireframe. It needs no GPU, which keeps the first
//! versions of the application simple and fully testable. The application's GPU viewport
//! draws the same [`Scene`] (see [`Scene::gpu_mesh`]) with the same colours and shading, and
//! falls back to this renderer when no GPU is available.
//!
//! The projection is orthographic, as is customary in mechanical CAD, and the world is
//! Y-up like SolidWorks: the Front view looks down −Z with X to the right.
//!
//! Without the application, [`mesh_deflection`] gives the display precision it would use
//! and [`snapshot`] draws a mesh from a standard view, fitted to the image.
//!
//! [`pathtrace`] is the other renderer: a path tracer for the Render tab, with
//! perspective, physically based surfaces, environment light and shadows.

// Never crash: a panic in a modelling or UI path would take the unsaved document with it.
// Return an error or fall back to a safe default instead (docs/ARCHITECTURE.md, "Never crash").
#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable,
    clippy::todo,
    clippy::unimplemented
)]
#![warn(clippy::indexing_slicing)]
#![cfg_attr(
    test,
    allow(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::panic,
        clippy::unreachable,
        clippy::indexing_slicing
    )
)]

mod camera;
mod headless;
mod material;
pub mod pathtrace;
mod raster;
mod style;
mod vec3;

pub use camera::{Camera, StandardView};
pub use headless::{
    NORMAL_MESH_FRACTION, mesh_deflection, snapshot, snapshot_from, snapshot_highlighted,
};
pub use material::{Material, Texture, TextureRef};
pub use raster::{
    AO_RADIUS, AO_REACH, Floor, Frame, GpuMesh, Ground, Highlight, Pick, Scene, f32_bytes,
    picks_in_rect, render, render_styled, u32_bytes,
};
pub use style::{DisplayStyle, EdgePass, HIDDEN_DASH, Rgb, Style};
