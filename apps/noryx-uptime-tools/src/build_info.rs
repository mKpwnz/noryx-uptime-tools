//! Compile-time build identity, never inferred from a runtime preference or file name.
pub const DEV_BUILD: bool = cfg!(any(
    debug_assertions,
    feature = "dev-build",
    feature = "diagnostics"
));
