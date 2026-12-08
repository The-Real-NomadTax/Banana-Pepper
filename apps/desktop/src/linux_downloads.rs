use banana_runtime::{dependencies::linux::Download, storage::Paths};
use eframe::egui;
use std::{path::Path, sync::mpsc};

const DOWNLOADS: [(Download, &str); 3] = [
    (Download::Theora, "Legacy Theora video (32-bit)"),
    (Download::PhysX, "Legacy PhysX (32-bit)"),
    (
        Download::ArchLibraries,
        "Arch graphics and audio libraries (32-bit)",
    ),
];

#[derive(Default)]
pub struct LinuxDownloads {
    open: bool,
    worker: Option<mpsc::Receiver<Result<(), String>>>,
    result: Option<Result<(), String>>,
}

impl LinuxDownloads {
    pub fn open(&mut self) {
        self.open = true;
    }

    pub fn show(&mut self, ctx: &egui::Context) {
        if let Some(worker) = &self.worker {
            self.result = match worker.try_recv() {
                Ok(result) => Some(result),
                Err(mpsc::TryRecvError::Disconnected) => {
                    Some(Err("The download worker stopped unexpectedly.".into()))
                }
                Err(mpsc::TryRecvError::Empty) => None,
            };
            if self.result.is_some() {
                self.worker = None;
            }
        }
        if !self.open {
            return;
        }

        let mut open = self.open;
        egui::Window::new("Linux downloads")
            .open(&mut open)
            .default_width(500.0)
            .show(ctx, |ui| match Paths::discover() {
                Ok(paths) => self.show_downloads(ui, &paths.data),
                Err(error) => {
                    ui.colored_label(egui::Color32::LIGHT_RED, error);
                }
            });
        self.open = open;
    }

    fn show_downloads(&mut self, ui: &mut egui::Ui, data: &Path) {
        ui.label("Libraries are saved in your Banana Pepper data folder.");
        ui.add_space(6.0);
        for (download, label) in DOWNLOADS {
            if !download.available() {
                continue;
            }
            ui.horizontal_wrapped(|ui| {
                ui.label(label);
                if download.ready(data) {
                    ui.weak("Available");
                } else if ui
                    .add_enabled(self.worker.is_none(), egui::Button::new("Download"))
                    .clicked()
                {
                    let (send, receive) = mpsc::channel();
                    let data = data.to_owned();
                    let ctx = ui.ctx().clone();
                    self.result = None;
                    self.worker = Some(receive);
                    std::thread::spawn(move || {
                        let _ = send.send(download.stage(&data));
                        ctx.request_repaint();
                    });
                }
            });
        }
        if self.worker.is_some() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Downloading and verifying libraries…");
            });
        } else if let Some(result) = &self.result {
            match result {
                Ok(()) => {
                    ui.label("Download complete.");
                }
                Err(error) => {
                    ui.colored_label(egui::Color32::LIGHT_RED, error);
                }
            }
        }
    }
}
