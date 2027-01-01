//! Stand-ins for the browser facilities the original game leans on.
//!
//! The TypeScript game talks to `HTMLAudioElement`, `localStorage`,
//! `Date.now()`, `performance.now()` and `Math.random()`. A native build has
//! none of those, so the ported modules talk to the small models in here
//! instead, keeping their logic word for word. The windowed front end connects
//! the models to real audio output and real files; the tests connect them to
//! recordings of what the original asked the browser to do.
//!
//! Nothing in this module exists in the original. It is the seam between the
//! ported code and the platform.

pub mod audio;
pub mod clock;
pub mod document;
pub mod random;
pub mod storage;
