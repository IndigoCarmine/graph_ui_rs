//! graph_ui_rs — a Blender-style node-graph editor built on the egui-wgpu
//! stack (eframe with the wgpu renderer + egui-snarl). Track B (GUI).

mod app;
mod custom_ui;
mod group_ui;

fn main() -> eframe::Result<()> {
    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1100.0, 720.0]),
        // Force the wgpu backend ("egui-wgpu系").
        renderer: eframe::Renderer::Wgpu,
        ..Default::default()
    };
    eframe::run_native(
        "graph_ui_rs — node graph",
        native_options,
        Box::new(|cc| Ok(Box::new(app::App::new(cc)))),
    )
}
