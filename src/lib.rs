//! The parts of magic-numpad-keys that don't touch Windows: key layout, mapping, the held set,
//! settings and the wording. `cargo test` runs all of it in WSL.

pub mod battery;
pub mod describe;
pub mod device_id;
pub mod holds;
pub mod icons;
pub mod keys;
pub mod mapping;
pub mod settings;
