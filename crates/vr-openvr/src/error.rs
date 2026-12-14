use std::fmt;

use domain::OverlayId;

/// Result alias for OpenVR operations.
pub type VrResult<T> = Result<T, VrError>;

/// Explicit error type returned by `vr-openvr` without panicking when SteamVR
/// is not running or `openvr_api.dll` is unavailable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VrError {
    /// Failed to load `openvr_api.dll` via `libloading`.
    LibraryLoadFailed(String),
    /// A required C entry point was missing from `openvr_api.dll`.
    SymbolNotFound(String),
    /// `VR_InitInternal2` returned a non-zero `EVRInitError`.
    InitFailed { code: i32, retryable: bool },
    /// `VR_GetGenericInterface` returned a null pointer or non-zero error.
    InterfaceUnavailable { name: &'static str, code: i32 },
    /// An `IVROverlay` call returned a non-zero `EVROverlayError`.
    OverlayError { op: &'static str, code: i32 },
    /// An `IVRInput` call returned a non-zero `EVRInputError`.
    InputError { op: &'static str, code: i32 },
    /// An `IVRApplications` call returned a non-zero `EVRApplicationError`.
    ApplicationError { op: &'static str, code: i32 },
    /// A filesystem path could not be represented as a C string.
    InvalidPath(String),
    /// Caller passed an invalid argument (e.g., null texture pointer or NaN).
    InvalidArgument(&'static str),
    /// Requested logical overlay has not been created.
    OverlayNotCreated(OverlayId),
    /// Retry loop was cancelled before OpenVR became available.
    InitCancelled,
}

impl VrError {
    /// Returns `true` when the error indicates SteamVR is not yet ready and
    /// initialization should be retried after a delay.
    #[must_use]
    pub const fn is_retryable(&self) -> bool {
        matches!(
            self,
            Self::InitFailed {
                retryable: true,
                ..
            }
        )
    }
}

impl fmt::Display for VrError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::LibraryLoadFailed(msg) => write!(f, "failed to load openvr_api.dll: {msg}"),
            Self::SymbolNotFound(sym) => write!(f, "missing OpenVR symbol: {sym}"),
            Self::InitFailed { code, retryable } => {
                write!(
                    f,
                    "VR_InitInternal2 failed with code {code} (retryable={retryable})"
                )
            }
            Self::InterfaceUnavailable { name, code } => {
                write!(f, "OpenVR interface {name} unavailable (code {code})")
            }
            Self::OverlayError { op, code } => {
                write!(f, "IVROverlay::{op} failed with error code {code}")
            }
            Self::InputError { op, code } => {
                write!(f, "IVRInput::{op} failed with error code {code}")
            }
            Self::ApplicationError { op, code } => {
                write!(f, "IVRApplications::{op} failed with error code {code}")
            }
            Self::InvalidPath(path) => write!(f, "invalid C path string: {path}"),
            Self::InvalidArgument(msg) => write!(f, "invalid argument: {msg}"),
            Self::OverlayNotCreated(id) => write!(f, "overlay not created: {id:?}"),
            Self::InitCancelled => write!(f, "OpenVR initialization cancelled"),
        }
    }
}

impl std::error::Error for VrError {}
