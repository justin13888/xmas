//! xmas engine: everything a piece needs, nothing it doesn't.
//!
//! Data flow (identical live and headless):
//! `Piece::draw` → [`canvas::Canvas`] (linear RGBA f32) → [`encode::encode`] →
//! [`encode::CellFrame`] → [`diff::DiffRenderer`] (terminal) *or* the recorder's rasterizer (PNG/video).

pub mod canvas;
pub mod color;
pub mod diff;
pub mod ease;
pub mod encode;
pub mod field;
pub mod noise;
pub mod particles;
pub mod physics;
pub mod piece;
pub mod rng;
#[cfg(feature = "term")]
pub mod term;
pub mod testcard;
pub mod timeline;

/// Everything a piece usually imports.
pub mod prelude {
    pub use crate::canvas::{Canvas, sample_stops};
    pub use crate::color::{Oklab, Palette, Rgb};
    pub use crate::ease::{self, approach, clamp01, lerp, remap, smoothstep};
    pub use crate::encode::Mode;
    pub use crate::field::{Field, Heightmap};
    pub use crate::noise::Noise;
    pub use crate::particles::Pool;
    pub use crate::piece::{DT, Event, Meta, Piece, Size, TICK_HZ, Tick};
    pub use crate::rng::{Rng, hash_f32, hash2};
    pub use crate::timeline::Timeline;
}
