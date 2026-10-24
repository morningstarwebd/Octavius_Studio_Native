//! Browser command submodules.

pub mod control;
pub mod host;
pub mod media;
pub mod research_acquisition;
pub mod research_session;
pub mod win32_e2e;

pub(crate) use control::*;
pub(crate) use host::*;
pub(crate) use media::*;
pub(crate) use research_acquisition::*;
pub(crate) use research_session::*;
pub(crate) use win32_e2e::*;
