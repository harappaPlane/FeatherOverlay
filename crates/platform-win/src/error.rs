use std::fmt;

/// Result alias for Windows platform operations.
pub type PlatformResult<T> = Result<T, PlatformError>;

/// Explicit error type returned by `platform-win`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlatformError {
    /// D3D11 device was removed or reset (`GetDeviceRemovedReason() != S_OK`).
    DeviceLost { reason: i32 },
    /// The captured monitor was disconnected or closed.
    MonitorLost,
    /// Requested monitor index is out of range for the current layout.
    InvalidMonitorIndex { index: usize, count: usize },
    /// D3D11 / DXGI / WinRT Direct3D initialization or resource failure.
    D3dInit {
        op: &'static str,
        code: i32,
        message: String,
    },
    /// Windows Graphics Capture session or frame pool failure.
    WgcError {
        op: &'static str,
        code: i32,
        message: String,
    },
    /// General Win32 API failure.
    Win32Error {
        op: &'static str,
        code: i32,
        message: String,
    },
    /// Caller supplied an invalid argument.
    InvalidArgument(&'static str),
}

impl PlatformError {
    /// Constructs a [`PlatformError::D3dInit`] from a `windows::core::Error`.
    #[must_use]
    pub fn d3d(op: &'static str, err: windows::core::Error) -> Self {
        Self::D3dInit {
            op,
            code: err.code().0,
            message: err.message(),
        }
    }

    /// Constructs a [`PlatformError::WgcError`] from a `windows::core::Error`.
    #[must_use]
    pub fn wgc(op: &'static str, err: windows::core::Error) -> Self {
        Self::WgcError {
            op,
            code: err.code().0,
            message: err.message(),
        }
    }

    /// Constructs a [`PlatformError::Win32Error`] from a `windows::core::Error`.
    #[must_use]
    pub fn win32(op: &'static str, err: windows::core::Error) -> Self {
        Self::Win32Error {
            op,
            code: err.code().0,
            message: err.message(),
        }
    }

    /// Returns `true` when this error represents a D3D11 device lost condition.
    #[must_use]
    pub const fn is_device_lost(&self) -> bool {
        matches!(self, Self::DeviceLost { .. })
    }
}

impl fmt::Display for PlatformError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DeviceLost { reason } => {
                write!(f, "D3D11 device lost (HRESULT 0x{:08X})", *reason as u32)
            }
            Self::MonitorLost => write!(f, "captured monitor was disconnected or closed"),
            Self::InvalidMonitorIndex { index, count } => {
                write!(f, "invalid monitor index {index} (available: {count})")
            }
            Self::D3dInit { op, code, message } => {
                write!(f, "D3D11 error in {op} (0x{:08X}): {message}", *code as u32)
            }
            Self::WgcError { op, code, message } => {
                write!(f, "WGC error in {op} (0x{:08X}): {message}", *code as u32)
            }
            Self::Win32Error { op, code, message } => {
                write!(f, "Win32 error in {op} (0x{:08X}): {message}", *code as u32)
            }
            Self::InvalidArgument(msg) => write!(f, "invalid argument: {msg}"),
        }
    }
}

impl std::error::Error for PlatformError {}
