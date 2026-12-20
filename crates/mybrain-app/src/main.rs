//! Brainwash - Local-first personal knowledge base and graph (Rune frontend).
//!
//! All modules, shell, and theme live in the `mybrain_app` library crate so
//! `TypeId`s are compiled exactly once across both the library and binary targets.

#![forbid(unsafe_code)]

fn main() {
    mybrain_app::run_app();
}
