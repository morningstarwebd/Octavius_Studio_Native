#[cfg(all(windows, test))]
mod windows_imp;
#[cfg(all(windows, test))]
pub use windows_imp::*;

#[cfg(all(not(windows), test))]
mod stub;
#[cfg(all(not(windows), test))]
pub use stub::*;
