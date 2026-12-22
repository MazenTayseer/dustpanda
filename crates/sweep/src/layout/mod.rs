//! Pictures of a folder as plain geometry, for the views to paint.
//!
//! - `treemap`  nested rectangles (squarified layout)
//! - `sunburst` rings of arcs
//!
//! Both are limited by what can be seen: items too small to draw are merged
//! into one "small items" shape.

pub mod sunburst;
pub mod treemap;
