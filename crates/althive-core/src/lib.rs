pub mod atomic_io;
pub mod backup;
pub mod diagnostics;
pub mod error;
pub mod launch;
pub mod library;
pub mod model;
pub mod paths;
pub mod process;
pub mod roblox;
pub mod settings;
pub mod validation;
pub mod vault;
pub mod window;

pub use error::CoreError;
pub use launch::{build_launch_uri, detect_runner, launch_uri, LaunchTarget};
pub use model::{Account, AccountPatch, AccountSummary, HealthStatus};
pub use paths::AppPaths;
