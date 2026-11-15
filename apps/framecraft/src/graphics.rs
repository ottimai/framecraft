//! Which graphics API draws the window.
//!
//! eframe offers wgpu every backend it was built with, and between equal GPUs wgpu takes Vulkan
//! first, on Windows too, where a faulting vendor Vulkan driver takes the app down as the window
//! opens (FigCraft met this). Direct3D 12 is part of Windows, and its software adapter draws in a
//! virtual machine without a GPU, so on Windows wgpu is offered Direct3D 12, and OpenGL for
//! hardware without a Direct3D 12 driver.
//!
//! Direct3D 12 compiles shaders with FXC, which is part of Windows: wgpu would otherwise take the
//! first `dxcompiler.dll` on the search path, another program's, which can fail without the
//! `dxil.dll` beside it. wgpu's indirect-call validation shaders are left out: FrameCraft draws
//! nothing indirectly, so they would check nothing, and compiling them lost the device on some
//! drivers.
//!
//! `WGPU_BACKEND` (`dx12`, `vulkan`, `gl`, `metal`), `WGPU_DX12_COMPILER` and
//! `WGPU_VALIDATION_INDIRECT_CALL` still override these choices.

use eframe::egui_wgpu::{WgpuConfiguration, WgpuSetup};
use eframe::wgpu::{Backends, Dx12Compiler, InstanceFlags};

/// Direct3D 12, then OpenGL: wgpu ranks a hardware GPU on either ahead of Direct3D's software one.
pub const WINDOWS: Backends = Backends::DX12.union(Backends::GL);

/// The backends to offer wgpu: `requested` (`WGPU_BACKEND`) when set, [`WINDOWS`] on Windows,
/// otherwise eframe's `defaults`.
pub fn backends(requested: Option<Backends>, windows: bool, defaults: Backends) -> Backends {
    requested.unwrap_or(if windows { WINDOWS } else { defaults })
}

/// Set up `options` as the module docs say.
pub fn configure(options: &mut WgpuConfiguration) {
    let WgpuSetup::CreateNew(create) = &mut options.wgpu_setup else { return };
    let instance = &mut create.instance_descriptor;
    instance.backends = backends(Backends::from_env(), cfg!(windows), instance.backends);
    instance.backend_options.dx12.shader_compiler = Dx12Compiler::from_env().unwrap_or(Dx12Compiler::Fxc);
    instance.flags = instance.flags.difference(InstanceFlags::VALIDATION_INDIRECT_CALL).with_env();
}
