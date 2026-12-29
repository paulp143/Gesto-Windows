//! The window. This first version only shows that fonts, symbols and the graphics backend work.

use std::sync::Arc;

use eframe::egui;
use eframe::egui_wgpu::{WgpuConfiguration, WgpuSetup, WgpuSetupCreateNew, wgpu};
use gesto::tray_menu::Language;

use crate::style::{icon, install_fonts, program_icon, semibold};
use crate::{glyph, texts};

/// Opens the window and returns when it is closed.
pub fn run(language: Language) -> eframe::Result {
    let mut viewport = egui::ViewportBuilder::default()
        .with_title(texts::window_title(language))
        .with_inner_size([950.0, 600.0])
        .with_min_inner_size([800.0, 500.0]);
    if let Some(icon) = program_icon() {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport,
        renderer: eframe::Renderer::Wgpu,
        wgpu_options: graphics(),
        centered: true,
        persist_window: false,
        system_font_fallback: false,
        // Otherwise Ctrl+C, Ctrl+X and Ctrl+V arrive as clipboard events and cannot be recorded.
        clipboard_shortcuts: false,
        ..Default::default()
    };
    eframe::run_native(
        "Gesto Settings",
        options,
        Box::new(move |cc| {
            install_fonts(&cc.egui_ctx)?;
            cc.egui_ctx.set_theme(egui::ThemePreference::System);
            Ok(Box::new(App { language }))
        }),
    )
}

/// DX12 on the graphics card that saves power. Without a card, Windows brings a software one.
fn graphics() -> WgpuConfiguration {
    let mut setup = WgpuSetupCreateNew::without_display_handle();
    setup.instance_descriptor.backends = wgpu::Backends::DX12;
    setup.power_preference = wgpu::PowerPreference::LowPower;
    // The default reserves memory in blocks of 64 MB and more, for games. A window with some text
    // needs a small part of one.
    let describe = Arc::clone(&setup.device_descriptor);
    setup.device_descriptor = Arc::new(move |adapter| wgpu::DeviceDescriptor {
        memory_hints: wgpu::MemoryHints::MemoryUsage,
        ..describe(adapter)
    });
    WgpuConfiguration {
        wgpu_setup: WgpuSetup::CreateNew(setup),
        ..Default::default()
    }
}

struct App {
    language: Language,
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default().show(ui, |ui| {
            ui.label(semibold(texts::window_title(self.language), 20.0));
            ui.label("ÄÖÜ äöü ß ← ↑ → ↓");
            ui.horizontal(|ui| {
                for symbol in glyph::ALL {
                    ui.label(icon(symbol, 24.0));
                }
            });
        });
    }
}
