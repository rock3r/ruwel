//! Tells an app that a new version exists, from a signed feed on the app's server. See `docs/updates.md`.
#![cfg(not(target_family = "wasm"))]
mod check;
mod feed;

pub use check::{BadSetup, CheckError, Checker};
pub use feed::{Feed, FeedError, Package, PrivateKey, PublicKey, Release};
pub use semver::Version;
