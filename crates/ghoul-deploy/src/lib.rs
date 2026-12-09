//! Deployment lookup, download, verification and extraction for Ghoul.
//!
//! Network access sits behind the [`DeploymentSource`] trait so tests can run
//! without a live service.
#![forbid(unsafe_code)]

/// A source of deployment data and packages.
pub trait DeploymentSource {}
