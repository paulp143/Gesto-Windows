//! Keeps a second start in the same Windows session from running alongside the first one.

use windows::Win32::Foundation::{
    CloseHandle, ERROR_ACCESS_DENIED, ERROR_ALREADY_EXISTS, GetLastError, HANDLE,
};
use windows::Win32::System::Threading::CreateMutexW;
use windows::core::{HSTRING, Result};

/// The claim to be the only instance. It holds until the value is dropped or the process ends.
#[derive(Debug)]
pub struct SingleInstance(HANDLE);

impl SingleInstance {
    /// Makes `name` known as long as the value lives, even if others hold it too. The setup waits
    /// until nobody does.
    pub fn announce(name: &HSTRING) -> Result<Self> {
        // SAFETY: An `HSTRING` is zero-terminated, and the name is only read during the call.
        unsafe { CreateMutexW(None, false, name) }.map(Self)
    }

    /// Claims `name`. `None` if another instance holds it.
    pub fn acquire(name: &HSTRING) -> Result<Option<Self>> {
        // Nobody takes ownership: that the mutex exists is all that counts.
        // SAFETY: An `HSTRING` is zero-terminated, and the name is only read during the call.
        match unsafe { CreateMutexW(None, false, name) } {
            Ok(handle) => {
                // Read at once, before another call can overwrite it.
                // SAFETY: Has no preconditions.
                let existed = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
                let claim = Self(handle);
                // A refused claim is dropped here, which closes its handle.
                Ok((!existed).then_some(claim))
            }
            // The mutex of an instance that runs elevated may not be opened from here.
            Err(error) if error.code() == ERROR_ACCESS_DENIED.to_hresult() => Ok(None),
            Err(error) => Err(error),
        }
    }
}

impl Drop for SingleInstance {
    fn drop(&mut self) {
        // SAFETY: The handle came from `CreateMutexW` and is closed only here.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

#[cfg(test)]
mod tests {
    use windows::core::HSTRING;

    use super::*;

    /// A name of its own, so that neither a running Gesto nor another test run is in the way.
    fn test_name(test: &str) -> HSTRING {
        HSTRING::from(format!("Local\\Gesto.Test.{test}.{}", std::process::id()))
    }

    fn acquire(name: &HSTRING) -> Option<SingleInstance> {
        SingleInstance::acquire(name).expect("the mutex can be asked for")
    }

    #[test]
    fn second_claim_is_refused_while_the_first_lives() {
        let name = test_name("second");
        let first = acquire(&name);

        assert!(first.is_some());
        assert!(acquire(&name).is_none());
        // The refused claim must not have released the first one.
        assert!(acquire(&name).is_none());
    }

    #[test]
    fn claim_succeeds_again_after_the_first_one_ended() {
        let name = test_name("again");
        drop(acquire(&name).expect("nobody holds it yet"));

        assert!(acquire(&name).is_some());
    }

    #[test]
    fn several_programs_can_announce_the_same_name() {
        let name = test_name("announce");
        let first = SingleInstance::announce(&name).expect("the mutex can be made");
        let second = SingleInstance::announce(&name).expect("the mutex can be opened");

        drop(first);
        // The name is known as long as one of them lives.
        assert!(acquire(&name).is_none());
        drop(second);
        assert!(acquire(&name).is_some());
    }
}
