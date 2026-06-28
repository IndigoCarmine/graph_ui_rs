//! GUI scaffold (Track B). Replaced in the worktree with the full egui-snarl
//! node editor + evaluation preview. For now it just compiles so both tracks
//! branch from a green base.

use eframe::CreationContext;

pub struct App;

impl App {
    pub fn new(_cc: &CreationContext<'_>) -> Self {
        App
    }
}

impl eframe::App for App {
    // eframe 0.34 in this environment hands the app a `Ui` directly
    // (the classic `update(ctx,..)` is deprecated). This is convenient:
    // `SnarlWidget::show` also takes a `&mut Ui`.
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        ui.label("graph_ui_rs scaffold — node editor goes here");
    }
}
