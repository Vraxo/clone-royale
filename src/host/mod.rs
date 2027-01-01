//! The window, the 3D drawing and the audio output: what the browser, the page
//! (`index.html`, the style sheets) and three.js's renderer are to the
//! original. Everything here is Bevy; the rest of the crate does not depend on
//! it and decides what is shown and played.

pub mod audio;
pub mod page;
pub mod scene;
