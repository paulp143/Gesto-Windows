//! The update helper of Gesto, the only program with network code. It runs only while it checks for
//! an update, and only if the user has switched that on.

/// The one request over HTTPS, with WinHTTP.
#[cfg(windows)]
pub mod http;
/// One run of the helper, from its command line to its one line of output.
#[cfg(windows)]
pub mod run;
#[cfg(windows)]
pub mod setup;
#[cfg(windows)]
pub mod signature;
