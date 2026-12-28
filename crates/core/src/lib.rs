//! IDs, types, pure rules, state machines, ports and the operation runner. No input or output.

pub mod access;
pub mod app;
pub mod choice;
pub mod files;
pub mod formats;
pub mod ids;
pub mod lease;
pub mod machine;
pub mod operation;
pub mod ports;
pub mod secret;
pub mod serves;
pub mod sharing;
pub mod text;
pub mod time;
pub mod version;

use std::future::Future;
use std::pin::Pin;

/// What every port method returns. A boxed future, so that a port can be used as `Arc<dyn Port>`
/// and `apps/control` can pick the real or the fake side when it starts. An implementation is
/// `Box::pin(async move { ... })`.
pub type Answer<'a, T, E> = Pin<Box<dyn Future<Output = Result<T, E>> + Send + 'a>>;
