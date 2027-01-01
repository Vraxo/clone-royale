//! Card and unit definitions, one directory per card as in the TypeScript
//! `src/cards/<Card>/` tree. The constant names (`ARCHER`, `ARCHERS_CARD`, ...)
//! are the original export names.

// `cards/archer/archer.rs` mirrors `src/cards/Archer/Archer.ts`: the unit file
// carries its directory's name, as in the original.
#![allow(clippy::module_inception)]

pub mod archer;
pub mod arrows;
pub mod baby_dragon;
pub mod cannon;
pub mod fireball;
pub mod giant;
pub mod knight;
pub mod mini_pekka;
pub mod skeleton;
pub mod valkyrie;
pub mod zap;
