//! The `RHWP_*` variables that turn on diagnostic output. The first question reads all of them, and
//! no later one reads the environment again. Set them before the program starts.
//!
//! `var` and `var_os` have the names and the answers of `std::env`, so that a line from rhwp needs
//! only this path.

use std::env::VarError;

#[cfg(not(target_arch = "wasm32"))]
fn all() -> &'static [(String, String)] {
    static ALL: std::sync::OnceLock<Vec<(String, String)>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| {
        std::env::vars_os()
            .filter_map(|(name, value)| {
                let name = name.into_string().ok()?;
                name.starts_with("RHWP_")
                    .then(|| (name, value.to_string_lossy().into_owned()))
            })
            .collect()
    })
}

/// A browser has no environment.
#[cfg(target_arch = "wasm32")]
fn all() -> &'static [(String, String)] {
    &[]
}

#[inline]
pub(crate) fn var_os(name: &str) -> Option<&'static str> {
    all()
        .iter()
        .find(|(known, _)| known == name)
        .map(|(_, value)| value.as_str())
}

#[inline]
pub(crate) fn var(name: &str) -> Result<&'static str, VarError> {
    var_os(name).ok_or(VarError::NotPresent)
}
