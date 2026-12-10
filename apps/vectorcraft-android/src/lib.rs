//! Roidery on Android.
//!
//! The desktop window's app (`VectorcraftApp`) in an eframe `NativeActivity`, drawn with OpenGL
//! ES 3. Touch input reaches egui through winit's Android backend, so the tools, panels and menus
//! work with a finger or a pen. Files: the first cut has no system file dialogs (Android has no
//! folder-based open/save here yet), so File › Open and Save answer that they need a path until a
//! storage-backed `Services` lands; the canvas, drawing, embroidery and export to a path work.
//!
//! Build the APK with `cargo apk build --release --target aarch64-linux-android` (see
//! `docs/android.md`). Untested on a device: this file is the entry point only.

#![cfg(target_os = "android")]

use eframe::egui;
use vectorcraft_engine::Session;
use vectorcraft_ui_egui::{Services, VectorcraftApp};

/// Android's entry point: winit hands the activity over, eframe runs the app on it.
#[unsafe(no_mangle)]
fn android_main(app: winit::platform::android::activity::AndroidApp) {
    let options = eframe::NativeOptions {
        android_app: Some(app),
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    let run = eframe::run_native(
        "Roidery",
        options,
        Box::new(|_cc| Ok(Box::new(VectorcraftApp::new(Session::new(), Services::default())))),
    );
    if let Err(e) = run {
        log::error!("Roidery could not start on Android: {e}");
    }
}
