use eframe::egui_wgpu::{WgpuConfiguration, WgpuSetup};
use eframe::wgpu::{Backends, InstanceFlags};

use crate::graphics::{WINDOWS, backends, configure};

#[test]
fn windows_is_offered_direct3d_and_opengl_only() {
    assert_eq!(backends(None, true, Backends::all()), WINDOWS);
    assert!(!WINDOWS.contains(Backends::VULKAN));
    assert_eq!(backends(None, false, Backends::PRIMARY), Backends::PRIMARY);
}

#[test]
fn the_requested_backend_wins_everywhere() {
    assert_eq!(backends(Some(Backends::VULKAN), true, Backends::all()), Backends::VULKAN);
    assert_eq!(backends(Some(Backends::GL), false, Backends::PRIMARY), Backends::GL);
}

#[test]
fn configure_leaves_out_the_indirect_validation() {
    let mut options = WgpuConfiguration::default();
    configure(&mut options);
    let WgpuSetup::CreateNew(create) = &options.wgpu_setup else { panic!("eframe creates its own device by default") };
    if std::env::var_os("WGPU_VALIDATION_INDIRECT_CALL").is_none() {
        assert!(!create.instance_descriptor.flags.contains(InstanceFlags::VALIDATION_INDIRECT_CALL));
    }
    if cfg!(windows) && std::env::var_os("WGPU_BACKEND").is_none() {
        assert_eq!(create.instance_descriptor.backends, WINDOWS);
    }
}
