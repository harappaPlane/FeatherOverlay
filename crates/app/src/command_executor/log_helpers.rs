/// Logs a failed command result while keeping the happy path allocation-free.
///
/// A macro (not a function) so every call site expands to its own
/// `file!()`/`line!()` dedup key in `ErrorDeduper`.
macro_rules! log_err {
    ($context:expr, $result:expr $(,)?) => {
        if let Err(err) = $result {
            log::error!("{}: {err}", $context);
        }
    };
}

pub(super) use log_err;
