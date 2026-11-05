//! Lock of the process environment for the unit tests

use std::sync::{Mutex, MutexGuard};

/// Environment variables are global to the process and tests run in parallel, so the tests
/// changing them, or reading the ones other tests change, must hold this lock
static ENV_LOCK: Mutex<()> = Mutex::new(());

/// Take the environment lock for the rest of the test (a failed test does not block the others)
pub(crate) fn lock_env() -> MutexGuard<'static, ()> {
    ENV_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}
