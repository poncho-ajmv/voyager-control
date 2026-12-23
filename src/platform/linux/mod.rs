//! Read-only Linux diagnostics. No HID, ACPI or power plan writes.
mod report;
mod status;
use eframe::egui::{self, Color32, RichText};
use status::Status;
use std::{
    path::Path,
    time::{Duration, Instant},
};

pub(crate) fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    match args.as_slice() {
        [] => {
            if std::env::var_os("DISPLAY").is_none_or(|value| value.is_empty()) {
                return Err(
                    "X11 or XWayland is required for the window. Use --status in a terminal."
                        .into(),
                );
            }
            let options = eframe::NativeOptions {
                viewport: egui::ViewportBuilder::default()
                    .with_inner_size([640., 470.])
                    .with_min_inner_size([420., 340.])
                    .with_icon(eframe::icon_data::from_png_bytes(include_bytes!(
                        "../../../assets/voyager-logo.png"
                    ))?),
                ..Default::default()
            };
            eframe::run_native(
                "Voyager Control · Linux",
                options,
                Box::new(|_| Ok(Box::new(Dashboard::new()))),
            )?;
        }
        [arg] if arg == "--help" || arg == "-h" => println!(
            "Voyager Control · Linux preview (read-only)\n  voyager-control           Open the status window\n  voyager-control --status  Print hardware and thermal information\n  voyager-control --report  Print details for a bug report"
        ),
        [arg] if arg == "--report" => print!("{}", report::report(Path::new("/"))),
        [arg] if arg == "--status" => {
            for (label, value) in Status::read(Path::new("/")).rows() {
                println!("{label}: {value}");
            }
        }
        _ => return Err("Linux preview supports read-only diagnostics. Use --help.".into()),
    }
    Ok(())
}

struct Dashboard {
    status: Status,
    updated: Instant,
}

impl Dashboard {
    fn new() -> Self {
        Self {
            status: Status::read(Path::new("/")),
            updated: Instant::now(),
        }
    }
}

impl eframe::App for Dashboard {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let interval = Duration::from_secs(5);
        if self.updated.elapsed() >= interval {
            *self = Self::new();
        }
        ui.ctx()
            .request_repaint_after(interval.saturating_sub(self.updated.elapsed()));
        let accent = Color32::from_rgb(246, 190, 0);
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(Color32::from_rgb(14, 19, 24)).inner_margin(24))
            .show(ui, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    let heading = RichText::new("VOYAGER CONTROL    /    LINUX PREVIEW");
                    ui.label(heading.color(accent).strong());
                    ui.add_space(10.0);
                    ui.label(RichText::new("Status").size(28.0).strong().color(Color32::WHITE));
                    ui.add_space(16.0);
                    status_table(ui, &self.status);
                    ui.add_space(16.0);
                    ui.label(RichText::new("Read only · Refreshes every 5 seconds").color(accent));
                    let note = "USB detection does not confirm control access. Thermal zones use the names reported by Linux.";
                    ui.label(RichText::new(note).color(Color32::LIGHT_GRAY));
                });
            });
    }
}

fn status_table(ui: &mut egui::Ui, status: &Status) {
    let label_color = Color32::from_rgb(155, 177, 196);
    egui::Frame::new()
        .fill(Color32::from_rgb(26, 33, 41))
        .inner_margin(18)
        .corner_radius(10)
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            egui::Grid::new("hardware")
                .num_columns(2)
                .spacing([24.0, 14.0])
                .show(ui, |ui| {
                    for (label, value) in status.rows() {
                        ui.label(RichText::new(label).color(label_color));
                        ui.label(RichText::new(value).color(Color32::WHITE));
                        ui.end_row();
                    }
                });
        });
}
