//! The engine of Ampwright inside an audio worklet of a browser, and the guitar that visitors
//! of the website play it with.
//!
//! There is no binding generator: the page calls plain functions and reads plain memory, see
//! [`exports`] and `site/src/audio/worklet.js`.

pub mod exports;
pub mod numbers;
pub mod player;
pub mod stage;
pub mod strings;
