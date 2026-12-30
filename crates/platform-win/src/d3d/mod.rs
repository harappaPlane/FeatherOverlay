mod texture;

use windows::Graphics::DirectX::Direct3D11::IDirect3DDevice;
use windows::Win32::Foundation::HMODULE;
use windows::Win32::Graphics::Direct3D::{
    D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_UNKNOWN, D3D_FEATURE_LEVEL, D3D_FEATURE_LEVEL_11_0,
    D3D_FEATURE_LEVEL_11_1,
};
use windows::Win32::Graphics::Direct3D11::{
    D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION, D3D11CreateDevice, ID3D11Device,
    ID3D11DeviceContext, ID3D11Multithread,
};
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory1, IDXGIAdapter, IDXGIDevice, IDXGIFactory1,
};
use windows::Win32::System::WinRT::Direct3D11::CreateDirect3D11DeviceFromDXGIDevice;
use windows::core::Interface;

use crate::error::{PlatformError, PlatformResult};

/// Hardware D3D11 device, immediate context, and WinRT `IDirect3DDevice` wrapper
/// configured with BGRA support and `ID3D11Multithread` protection enabled.
#[derive(Clone)]
pub struct D3dContext {
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    winrt_device: IDirect3DDevice,
    feature_level: D3D_FEATURE_LEVEL,
}

// SAFETY: `D3dContext::new()` enables `ID3D11Multithread::SetMultithreadProtected(true)`,
// making `ID3D11Device`, `ID3D11DeviceContext`, and the agile WinRT `IDirect3DDevice`
// safe to share across the WGC worker thread and the main thread.
unsafe impl Send for D3dContext {}
unsafe impl Sync for D3dContext {}

impl D3dContext {
    /// Initializes a hardware D3D11 device (Feature Level 11.1 / 11.0) with
    /// `D3D11_CREATE_DEVICE_BGRA_SUPPORT`, enables `ID3D11Multithread` protection,
    /// and wraps the underlying `IDXGIDevice` as a WinRT [`IDirect3DDevice`].
    pub fn new() -> PlatformResult<Self> {
        Self::new_on_adapter(None)
    }

    /// Initializes a hardware D3D11 device on an optional DXGI adapter index
    /// (e.g. the SteamVR HMD adapter) with fallback-free explicit selection.
    pub fn new_on_adapter(adapter_index: Option<u32>) -> PlatformResult<Self> {
        let feature_levels = [D3D_FEATURE_LEVEL_11_1, D3D_FEATURE_LEVEL_11_0];
        let mut device: Option<ID3D11Device> = None;
        let mut context: Option<ID3D11DeviceContext> = None;
        let mut feature_level = D3D_FEATURE_LEVEL(0);

        let (adapter, driver_type) = match adapter_index {
            Some(idx) => {
                // SAFETY: `CreateDXGIFactory1` returns a valid COM interface.
                let factory: IDXGIFactory1 = unsafe { CreateDXGIFactory1() }
                    .map_err(|err| PlatformError::d3d("CreateDXGIFactory1", err))?;
                // SAFETY: `factory` is a valid `IDXGIFactory1`.
                let adapter1 = unsafe { factory.EnumAdapters1(idx) }
                    .map_err(|err| PlatformError::d3d("IDXGIFactory1::EnumAdapters1", err))?;
                let adapter: IDXGIAdapter = adapter1
                    .cast()
                    .map_err(|err| PlatformError::d3d("cast<IDXGIAdapter>", err))?;
                // MSDN requires D3D_DRIVER_TYPE_UNKNOWN when pAdapter is non-null.
                (Some(adapter), D3D_DRIVER_TYPE_UNKNOWN)
            }
            None => (None, D3D_DRIVER_TYPE_HARDWARE),
        };

        // SAFETY: Output pointers are valid local stack variables; feature_levels
        // slice is valid for the duration of the call.
        unsafe {
            D3D11CreateDevice(
                adapter.as_ref(),
                driver_type,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                Some(&feature_levels),
                D3D11_SDK_VERSION,
                Some(&mut device),
                Some(&mut feature_level),
                Some(&mut context),
            )
            .map_err(|err| PlatformError::d3d("D3D11CreateDevice", err))?;
        }

        let device = device.ok_or(PlatformError::InvalidArgument(
            "D3D11CreateDevice returned null device",
        ))?;
        let context = context.ok_or(PlatformError::InvalidArgument(
            "D3D11CreateDevice returned null context",
        ))?;

        let multithread: ID3D11Multithread = context
            .cast()
            .map_err(|err| PlatformError::d3d("QueryInterface<ID3D11Multithread>", err))?;
        // SAFETY: Enabling multithread protection on a freshly created D3D11 device
        // is required before sharing its immediate context across WGC and main threads.
        // `SetMultithreadProtected` returns the PREVIOUS state (false on a fresh device).
        // SAFETY: `SetMultithreadProtected` returns the previous state (false on a fresh device).
        let _previous_protected = unsafe { multithread.SetMultithreadProtected(true) };
        // SAFETY: `GetMultithreadProtected` is a read-only query on a valid interface.
        if !unsafe { multithread.GetMultithreadProtected() }.as_bool() {
            log::warn!(
                "[d3d] ID3D11Multithread::GetMultithreadProtected returned false after enable"
            );
        }

        let dxgi_device: IDXGIDevice = device
            .cast()
            .map_err(|err| PlatformError::d3d("QueryInterface<IDXGIDevice>", err))?;
        // SAFETY: `dxgi_device` is a valid COM interface from `device`.
        let inspectable = unsafe { CreateDirect3D11DeviceFromDXGIDevice(&dxgi_device) }
            .map_err(|err| PlatformError::d3d("CreateDirect3D11DeviceFromDXGIDevice", err))?;
        let winrt_device: IDirect3DDevice = inspectable
            .cast()
            .map_err(|err| PlatformError::d3d("cast<IDirect3DDevice>", err))?;

        Ok(Self {
            device,
            context,
            winrt_device,
            feature_level,
        })
    }

    /// Returns a reference to the underlying `ID3D11Device`.
    #[must_use]
    pub fn device(&self) -> &ID3D11Device {
        &self.device
    }

    /// Returns a reference to the immediate `ID3D11DeviceContext`.
    #[must_use]
    pub fn context(&self) -> &ID3D11DeviceContext {
        &self.context
    }

    /// Returns a reference to the WinRT `IDirect3DDevice` used by WGC.
    #[must_use]
    pub fn winrt_device(&self) -> &IDirect3DDevice {
        &self.winrt_device
    }

    /// Returns the negotiated D3D feature level.
    #[must_use]
    pub fn feature_level(&self) -> D3D_FEATURE_LEVEL {
        self.feature_level
    }

    /// Submits all pending immediate-context commands to the GPU.
    pub fn flush(&self) {
        // SAFETY: `Flush` is a valid immediate-context operation on a live device.
        unsafe {
            self.context.Flush();
        }
    }

    /// Returns `true` if the D3D11 device has been removed or reset.
    #[must_use]
    pub fn is_device_lost(&self) -> bool {
        // SAFETY: `GetDeviceRemovedReason` is a read-only COM query on a valid device.
        unsafe { self.device.GetDeviceRemovedReason() }.is_err()
    }

    /// Returns `Ok(())` when the device is healthy, or [`PlatformError::DeviceLost`]
    /// with the underlying `HRESULT` if removed/reset.
    pub fn check_device_status(&self) -> PlatformResult<()> {
        // SAFETY: `GetDeviceRemovedReason` is a read-only COM query on a valid device.
        match unsafe { self.device.GetDeviceRemovedReason() } {
            Ok(()) => Ok(()),
            Err(err) => Err(PlatformError::DeviceLost {
                reason: err.code().0,
            }),
        }
    }
}
