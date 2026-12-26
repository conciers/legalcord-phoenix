//! The window: which Discord to patch, and a button for each thing that can be done to it. It is
//! laid out like Illegalcord's own installer, with the same colors, fonts and measures.

use std::{f32::consts::TAU, path::PathBuf, sync::mpsc, thread, time::Duration};

use eframe::egui::{
    self, Align2, CentralPanel, Color32, CornerRadius, CursorIcon, FontData, FontDefinitions, FontFamily, FontId, Frame, IconData, Id, LayerId, Mesh, Order, Pos2, Rect, ResizeDirection, Sense, Shape, Stroke, StrokeKind, TextEdit,
    TextureHandle, Ui, Vec2, ViewportBuilder, ViewportCommand, pos2, vec2,
};

use crate::places::{Count, PLUGINS_ID, Places, RUNTIME_ID};

pub const TITLE: &str = "Legalcord Installer";
const SUPPORT: &str = "Discord starts without the Legalcord tabs: press Reinstall / Repair, which points its shortcuts at Legalcord again.\nIt takes long to open: the first start after an update can take two minutes. Don't open it again meanwhile.\nIt keeps crashing: after two bad starts it opens with every plugin off. Turn off the last ones you turned on.\nSomething is missing: press Reinstall / Repair, then restart Discord.";
const GITHUB: &str = "https://github.com/conciers/legalcord-phoenix";
const LOGO: &[u8] = include_bytes!("../assets/logo.rgba");
const LOGO_SIDE: usize = 128;

const LIGHT: Color32 = Color32::from_rgb(0x17, 0x17, 0x17);
const DARK: Color32 = Color32::from_rgb(0x0A, 0x0A, 0x0A);
const FILL: Color32 = Color32::from_rgb(0x12, 0x12, 0x12);
const HOVER: Color32 = Color32::from_rgb(0x26, 0x26, 0x26);
const WHITE: Color32 = Color32::WHITE;
const TEXT: Color32 = Color32::from_rgb(0xE5, 0xE5, 0xE5);
const SOFT: Color32 = Color32::from_rgb(0xD4, 0xD4, 0xD4);
const FAINT: Color32 = Color32::from_rgb(0xA1, 0xA1, 0xA1);
const LINE: Color32 = Color32::from_rgb(0x73, 0x73, 0x73);
const EDGE: Color32 = Color32::from_rgb(0x2C, 0x2C, 0x2C);
const RED: Color32 = Color32::from_rgb(0xFF, 0x65, 0x68);
const YELLOW: Color32 = Color32::from_rgb(0xFF, 0xF0, 0x85);
const GREEN: Color32 = Color32::from_rgb(0x7B, 0xF1, 0xA8);

/// Space left and right of everything.
const SIDE: f32 = 36.0;
const BAR: f32 = 36.0;
const BAR_BUTTON: f32 = 46.0;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Job {
    Install,
    Repair,
    Uninstall,
    Start,
    /// Get Discord Phoenix itself.
    Discord,
}

/// What a pop-up's button does, besides closing it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Press {
    Close,
    Start,
    Discord,
}

struct Popup {
    title: String,
    color: Color32,
    text: String,
    buttons: Vec<(&'static str, Press)>,
}

impl Popup {
    fn new(title: &str, color: Color32, text: impl Into<String>) -> Self {
        Self { title: title.to_owned(), color, text: text.into(), buttons: vec![("Ok", Press::Close)] }
    }
}

struct Window {
    logo: TextureHandle,
    /// Discord's usual folder, and the one the user gave.
    usual: Places,
    elsewhere: bool,
    /// Whether the row for another folder shows.
    offered: bool,
    typed: String,
    count: Count,
    /// The folder `count` is for.
    counted: Option<PathBuf>,
    /// What is being done, and where its outcome comes from.
    busy: Option<(Job, mpsc::Receiver<Result<String, String>>)>,
    popup: Option<Popup>,
}

fn regular(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}

/// Writes `words` from `x`, centered on `y`, and gives back where they end.
fn write(ui: &Ui, x: f32, y: f32, words: &str, font: FontId, color: Color32) -> f32 {
    ui.painter().text(pos2(x, y), Align2::LEFT_CENTER, words, font, color).right()
}

/// A button as the original draws them: a white one for what matters most, dark ones otherwise.
fn button(ui: &Ui, rect: Rect, label: &str, main: bool, on: bool, size: f32) -> bool {
    let answer = ui.interact(rect, Id::unique(("button", label)), if on { Sense::click() } else { Sense::hover() });
    let over = on && answer.hovered();
    let (fill, ink) = match (main, over) {
        (true, false) => (WHITE, DARK),
        (true, true) => (SOFT, DARK),
        (false, false) => (LIGHT, TEXT),
        (false, true) => (HOVER, WHITE),
    };
    let dim = |color: Color32| if on { color } else { color.gamma_multiply(0.4) };
    ui.painter().rect(rect, CornerRadius::same(10), dim(fill), if main { Stroke::NONE } else { Stroke::new(1.0, dim(EDGE)) }, StrokeKind::Inside);
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, label, bold(size), dim(ink));
    if over {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    answer.clicked()
}

/// Words that open or do something, underlined under the pointer. Where they end, and whether they
/// were pressed.
fn link(ui: &Ui, x: f32, y: f32, words: &str) -> (f32, bool) {
    let galley = ui.painter().layout_no_wrap(words.to_owned(), regular(15.0), WHITE);
    let rect = Rect::from_min_size(pos2(x, y - galley.size().y / 2.0), galley.size());
    let answer = ui.interact(rect.expand2(vec2(6.0, 3.0)), Id::unique(("link", words)), Sense::click());
    ui.painter().galley(rect.min, galley, WHITE);
    if answer.hovered() {
        ui.painter().hline(rect.x_range(), rect.bottom(), Stroke::new(1.0, WHITE));
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    (rect.right(), answer.clicked())
}

fn separator(ui: &Ui, x: f32, y: f32) {
    ui.painter().vline(x, y - 9.0..=y + 9.0, Stroke::new(1.0, LINE));
}

/// Restarts Discord when it is open, so that what was just installed runs. What came of it, to go
/// after what the install said. The install itself is fine either way.
fn restart(places: &Places) -> String {
    if !places.running() {
        return ".\nIt runs the next time you start Discord from here".to_owned();
    }
    if let Some(left) = places.settling() {
        thread::sleep(left);
    }
    match places.launch() {
        Ok(_) => ".\nDiscord is restarting to apply it. That can take two minutes, so don't open it again meanwhile".to_owned(),
        Err(why) => format!(".\nDiscord couldn't be restarted: {why}. Press Restart Discord to apply it"),
    }
}

impl Window {
    fn places(&self) -> Places {
        if self.elsewhere && !self.typed.trim().is_empty() { self.usual.with(PathBuf::from(self.typed.trim())) } else { self.usual.clone() }
    }

    fn start(&mut self, job: Job, ctx: &egui::Context) {
        let (places, ctx) = (self.places(), ctx.clone());
        let (tell, told) = mpsc::channel();
        thread::spawn(move || {
            let _ = tell.send(match job {
                Job::Install => places.install(false).map(|said| said + &restart(&places)),
                Job::Repair => places.install(true).map(|said| said + &restart(&places)),
                Job::Uninstall => places.uninstall(),
                Job::Start => places.launch(),
                Job::Discord => places.get_discord(),
            });
            ctx.request_repaint();
        });
        (self.popup, self.busy) = (None, Some((job, told)));
    }

    /// Takes in what a finished job said, and counts the plugins when something changed.
    fn catch_up(&mut self, places: &Places) {
        if let Some((job, told)) = &self.busy
            && let Ok(said) = told.try_recv()
        {
            let restart = if *job == Job::Uninstall && places.running() { "\nRestart Discord to see the change." } else { "" };
            self.popup = Some(match (job, said) {
                (_, Err(why)) => Popup::new("Something went wrong", RED, why),
                (Job::Install, Ok(said)) => Popup::new("Installed!", GREEN, format!("Legalcord was successfully installed!\n{said}.")),
                (Job::Repair, Ok(said)) => Popup::new("Repaired!", GREEN, format!("Legalcord was successfully repaired!\n{said}.")),
                (Job::Uninstall, Ok(said)) => Popup::new("Uninstalled!", GREEN, format!("{said}.{restart}")),
                (Job::Discord, Ok(said)) => Popup::new("Discord is here!", GREEN, format!("{said}.")),
                (Job::Start, Ok(said)) => Popup::new("Starting Discord", GREEN, format!("{said}.\nAfter an update the first start can take two minutes before a window shows. Don't open Discord again meanwhile.")),
            });
            if *job == Job::Discord {
                self.usual = self.usual.again();
                self.elsewhere = false;
            }
            (self.busy, self.counted) = (None, None);
        }
        if self.busy.is_none() && self.counted.as_ref() != Some(&places.discord) {
            self.count = places.count();
            self.counted = Some(places.discord.clone());
        }
    }

    /// Dragging the bar moves the window, the edges size it, and three buttons do the rest.
    fn frame(&self, ui: &Ui, all: Rect) {
        let ctx = ui.ctx();
        let send = |command| ctx.send_viewport_cmd(command);
        let full = ctx.input(|input| input.viewport().maximized.unwrap_or(false));
        let bar = Rect::from_min_max(all.min, pos2(all.right() - 3.0 * BAR_BUTTON, all.top() + BAR));
        let held = ui.interact(bar, Id::unique("bar"), Sense::click_and_drag());
        if held.double_clicked() {
            send(ViewportCommand::Maximized(!full));
        } else if held.drag_started() {
            send(ViewportCommand::StartDrag);
        }
        let ink = Stroke::new(1.0, TEXT);
        for (nth, name) in ["minimize", "maximize", "close"].into_iter().enumerate() {
            let rect = Rect::from_min_size(pos2(all.right() - (3 - nth) as f32 * BAR_BUTTON, all.top()), vec2(BAR_BUTTON, BAR));
            let answer = ui.interact(rect, Id::unique(name), Sense::click());
            let (paint, at) = (ui.painter(), rect.center().round());
            if answer.hovered() {
                paint.rect_filled(rect, CornerRadius::ZERO, if nth == 2 { RED } else { HOVER });
            }
            match nth {
                0 => drop(paint.hline(at.x - 5.0..=at.x + 5.0, at.y, ink)),
                1 => drop(paint.rect_stroke(Rect::from_center_size(at, Vec2::splat(11.0)), CornerRadius::ZERO, ink, StrokeKind::Middle)),
                _ => {
                    paint.line_segment([at + vec2(-5.5, -5.5), at + vec2(5.5, 5.5)], ink);
                    paint.line_segment([at + vec2(5.5, -5.5), at + vec2(-5.5, 5.5)], ink);
                }
            }
            if answer.clicked() {
                send(match nth {
                    0 => ViewportCommand::Minimized(true),
                    1 => ViewportCommand::Maximized(!full),
                    _ => ViewportCommand::Close,
                });
            }
        }
        if full {
            return;
        }
        let Some(at) = ctx.input(|input| input.pointer.hover_pos()) else { return };
        let near = |edge: f32, at: f32| (edge - at).abs() < 5.0;
        let edge = match (near(all.left(), at.x), near(all.right(), at.x), near(all.top(), at.y), near(all.bottom(), at.y)) {
            (true, _, true, _) => (ResizeDirection::NorthWest, CursorIcon::ResizeNwSe),
            (_, true, _, true) => (ResizeDirection::SouthEast, CursorIcon::ResizeNwSe),
            (_, true, true, _) => (ResizeDirection::NorthEast, CursorIcon::ResizeNeSw),
            (true, _, _, true) => (ResizeDirection::SouthWest, CursorIcon::ResizeNeSw),
            (true, ..) => (ResizeDirection::West, CursorIcon::ResizeHorizontal),
            (_, true, ..) => (ResizeDirection::East, CursorIcon::ResizeHorizontal),
            (_, _, true, _) => (ResizeDirection::North, CursorIcon::ResizeVertical),
            (.., true) => (ResizeDirection::South, CursorIcon::ResizeVertical),
            _ => return,
        };
        ctx.set_cursor_icon(edge.1);
        if ctx.input(|input| input.pointer.primary_pressed()) {
            send(ViewportCommand::BeginResize(edge.0));
        }
    }

    fn header(&self, ui: &Ui, all: Rect) {
        let (left, top) = (all.left() + SIDE, all.top());
        let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        ui.painter().image(self.logo.id(), Rect::from_min_size(pos2(left, top + 45.0), Vec2::splat(60.0)), whole, WHITE);
        let (x, y) = (left + 76.0, top + 100.0);
        write(ui, x, top + 61.0, TITLE, bold(33.0), WHITE);
        let end = write(ui, x, y, concat!("Installer v", env!("CARGO_PKG_VERSION")), regular(15.0), SOFT);
        let end = write(ui, end + 10.0, y, PLUGINS_ID, bold(15.0), WHITE);
        separator(ui, end + 13.0, y);
        let end = write(ui, end + 22.0, y, "Legalcord in it:", regular(15.0), SOFT);
        let end = write(ui, end + 10.0, y, RUNTIME_ID, bold(15.0), WHITE);
        let (words, color) = match (self.count.whole(), self.count.some()) {
            (true, _) => ("(Up to date)", GREEN),
            (_, true) => ("(Update ready)", YELLOW),
            _ => ("(Not installed)", FAINT),
        };
        write(ui, end + 11.0, y, words, regular(15.0), color);
    }

    /// The card under the header. Where it ends.
    fn notice(&self, ui: &Ui, all: Rect) -> f32 {
        let (left, right, top) = (all.left() + SIDE, all.right() - SIDE, all.top() + 142.0);
        let about = "Every plugin starts switched off. Turn on the ones you want in Discord's Settings, under Legalcord Settings, Plugins.\nIf Discord is open, installing restarts it, which ends any call you're in.\nDiscord doesn't allow modified clients and can ban an account for using one.";
        let text = ui.painter().layout(about.to_owned(), regular(16.5), SOFT, right - left - 36.0);
        let bottom = top + 42.0 + text.size().y + 14.0;
        ui.painter().rect(Rect::from_min_max(pos2(left, top), pos2(right, bottom)), CornerRadius::same(12), LIGHT, Stroke::new(1.0, EDGE), StrokeKind::Inside);
        write(ui, left + 18.0, top + 25.0, "Before You Install", bold(16.5), YELLOW);
        ui.painter().galley(pos2(left + 18.0, top + 42.0), text, SOFT);
        bottom
    }

    /// A round mark and its label. Where the label ends, and whether it was picked.
    fn radio(ui: &Ui, x: f32, y: f32, on: bool, label: &str) -> (f32, bool) {
        let end = write(ui, x + 30.0, y, label, bold(16.5), TEXT);
        let answer = ui.interact(Rect::from_min_max(pos2(x, y - 14.0), pos2(end, y + 14.0)), Id::unique(("radio", label)), Sense::click());
        let center = pos2(x + 13.0, y - 1.0);
        ui.painter().circle_filled(center, 12.0, HOVER);
        if on {
            ui.painter().circle_filled(center, 9.0, WHITE);
        }
        if answer.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        (end, answer.clicked())
    }

    /// The installs to choose from. Where they end.
    fn installs(&mut self, ui: &mut Ui, all: Rect, top: f32) -> f32 {
        let (left, right) = (all.left() + SIDE, all.right() - SIDE);
        write(ui, left, top + 50.0, "Select a Discord Install", bold(23.0), WHITE);
        if button(ui, Rect::from_min_size(pos2(right - 115.0, top + 33.0), vec2(115.0, 34.0)), "Refresh", false, self.busy.is_none(), 15.0) {
            self.usual = self.usual.again();
            self.counted = None;
        }
        ui.painter().hline(left..=right, top + 85.0, Stroke::new(1.0, EDGE));
        let mut y = top + 121.0;
        if self.usual.found() {
            let (end, picked) = Self::radio(ui, left, y, !self.elsewhere, "Discord Phoenix");
            if picked {
                self.elsewhere = false;
            }
            let mut end = end;
            if !self.elsewhere {
                end = self.badge(ui, end + 10.0, y, &self.usual);
            }
            write(ui, end + 11.0, y, &self.usual.discord.display().to_string(), regular(16.5), FAINT);
            y += 40.0;
        } else {
            write(ui, left, y, "No Discord Phoenix found. Press Install to get it, or give its folder below.", regular(19.0), TEXT);
            self.offered = true;
            y += 44.0;
        }
        if self.offered {
            let (end, picked) = Self::radio(ui, left, y, self.elsewhere, "Custom Install Location");
            self.elsewhere |= picked;
            if self.elsewhere && !self.typed.trim().is_empty() {
                let places = self.places();
                if places.found() {
                    self.badge(ui, end + 10.0, y, &places);
                } else {
                    write(ui, end + 10.0, y, "[No Discord Phoenix in it]", bold(15.0), YELLOW);
                }
            }
            y += 24.0;
            if self.elsewhere {
                let field = Rect::from_min_max(pos2(left, y), pos2(right - 125.0, y + 42.0));
                ui.painter().rect(field, CornerRadius::same(10), FILL, Stroke::new(1.0, LINE), StrokeKind::Inside);
                let edit = TextEdit::singleline(&mut self.typed).hint_text("Enter the path to your Discord Phoenix folder").font(regular(16.5)).text_color(TEXT).frame(Frame::NONE);
                ui.put(field.shrink2(vec2(14.0, 9.0)), edit);
                if button(ui, Rect::from_min_max(pos2(right - 115.0, y), pos2(right, y + 42.0)), "Browse", false, true, 15.0)
                    && let Some(folder) = rfd::FileDialog::new().set_title("Pick the Discord Phoenix folder").pick_folder()
                {
                    self.typed = folder.display().to_string();
                }
                y += 42.0;
            }
            y += 22.0;
        }
        y + 7.0
    }

    /// What is in the chosen Discord. Where the words end.
    fn badge(&self, ui: &Ui, x: f32, y: f32, places: &Places) -> f32 {
        let (words, color) = if !places.found() {
            ("[Not Installed]", YELLOW)
        } else if self.count.whole() {
            ("[Legalcord Installed]", GREEN)
        } else if self.count.some() {
            ("[Legalcord Outdated]", YELLOW)
        } else {
            return x - 10.0;
        };
        write(ui, x, y, words, bold(15.0), color)
    }

    fn buttons(&mut self, ui: &Ui, all: Rect, top: f32, places: &Places) {
        const GAP: f32 = 10.0;
        let free = self.busy.is_none();
        let running = places.running();
        let width = ((all.width() - 2.0 * SIDE - 3.0 * GAP) / 4.0).floor();
        let rows = [
            (Job::Install, "Install", free),
            (Job::Repair, "Reinstall / Repair", free),
            (Job::Uninstall, "Uninstall", free && self.count.some()),
            (Job::Start, if running { "Restart Discord" } else { "Start Discord" }, free),
        ];
        for (nth, (job, label, on)) in rows.into_iter().enumerate() {
            let rect = Rect::from_min_size(pos2(all.left() + SIDE + nth as f32 * (width + GAP), top), vec2(width, 52.0));
            if !button(ui, rect, label, nth == 0, on, 16.5) {
                continue;
            }
            if !places.found() {
                let mut popup = Popup::new("Discord Phoenix isn't here", YELLOW, "Discord Phoenix isn't installed in any usual place. Legalcord can download it from Discord's own servers, about 220 MB. If you have it somewhere else, pick its folder under Custom Install Location.");
                popup.buttons = vec![("Download Discord", Press::Discord), ("Cancel", Press::Close)];
                self.popup = Some(popup);
            } else if job == Job::Start && running {
                let mut popup = Popup::new("Restart Discord?", YELLOW, "This closes Discord and ends any call you're in.");
                popup.buttons = vec![("Restart", Press::Start), ("Cancel", Press::Close)];
                self.popup = Some(popup);
            } else {
                self.start(job, ui.ctx());
            }
        }
        let y = top + 73.0;
        let mut x = all.left() + SIDE + 6.0;
        for (nth, words) in ["Support", "GitHub", "Custom Install Location"].into_iter().enumerate() {
            if nth == 2 && self.offered {
                break;
            }
            if nth > 0 {
                separator(ui, x + 14.0, y);
                x += 29.0;
            }
            let (end, pressed) = link(ui, x, y, words);
            x = end;
            match nth {
                _ if !pressed => {}
                0 => self.popup = Some(Popup::new("Support", WHITE, SUPPORT)),
                1 => ui.ctx().open_url(egui::OpenUrl::new_tab(GITHUB)),
                _ => (self.offered, self.elsewhere) = (true, true),
            }
        }
    }

    /// What is going on, what came of it, or a question, over everything else.
    fn popup(&mut self, ui: &mut Ui, all: Rect) {
        let busy = self.busy.as_ref().map(|(job, _)| match job {
            Job::Install => "Installing...",
            Job::Repair => "Writing everything again...",
            Job::Uninstall => "Removing...",
            Job::Start => "Starting Discord...",
            Job::Discord => "Getting Discord Phoenix...",
        });
        let (title, color, text, buttons) = match (&self.popup, busy) {
            (_, Some(words)) => (words.to_owned(), WHITE, "This takes a few seconds, or a minute if Discord has only just started.".to_owned(), vec![]),
            (Some(popup), _) => (popup.title.clone(), popup.color, popup.text.clone(), popup.buttons.clone()),
            _ => return,
        };
        let layer = LayerId::new(Order::Foreground, Id::unique("popup"));
        let mut pressed = None;
        ui.scope_builder(egui::UiBuilder::new().layer_id(layer).max_rect(all), |ui| {
            // Nothing under it can be pressed, but the window can still be moved and closed.
            ui.interact(Rect::from_min_max(pos2(all.left(), all.top() + BAR), all.max), Id::unique("shade"), Sense::click_and_drag());
            ui.painter().rect_filled(all, CornerRadius::ZERO, Color32::from_black_alpha(0xC0));
            let title = ui.painter().layout_no_wrap(title, bold(23.0), color);
            let text = ui.painter().layout(text, regular(16.5), TEXT, 560.0);
            let wide = |label: &str| if label.len() > 8 { 175.0 } else { 120.0 };
            let row: f32 = buttons.iter().map(|(label, _)| wide(label) + 10.0).sum();
            let width = title.size().x.max(text.size().x).max(row - 10.0).max(294.0) + 56.0;
            let height = 78.0 + text.size().y + if buttons.is_empty() { 28.0 } else { 33.0 + 40.0 + 24.0 };
            // On whole pixels, so that its edges stay sharp.
            let rect = Rect::from_min_size((all.center() - vec2(width, height) / 2.0).round(), vec2(width, height).round());
            ui.painter().rect(rect, CornerRadius::same(14), LIGHT, Stroke::new(1.5, Color32::from_rgb(0x5C, 0x5C, 0x5C)), StrokeKind::Inside);
            let left = rect.left() + 28.0;
            ui.painter().galley(pos2(left, rect.top() + 40.0 - title.size().y / 2.0), title, color);
            let under = rect.top() + 78.0 + text.size().y;
            ui.painter().galley(pos2(left, rect.top() + 78.0), text, TEXT);
            if buttons.is_empty() {
                // A dot going round.
                let turn = ui.input(|input| input.time) as f32 * TAU;
                let center = pos2(rect.right() - 38.0, rect.top() + 40.0);
                ui.painter().circle_stroke(center, 9.0, Stroke::new(2.0, HOVER));
                ui.painter().circle_filled(center + 9.0 * Vec2::angled(turn), 3.0, WHITE);
                ui.ctx().request_repaint();
            }
            let mut x = left;
            for (nth, (label, press)) in buttons.into_iter().enumerate() {
                let place = Rect::from_min_size(pos2(x, under + 33.0), vec2(wide(label), 40.0));
                if button(ui, place, label, nth == 0, true, 16.5) {
                    pressed = Some(press);
                }
                x = place.right() + 10.0;
            }
        });
        if self.busy.is_none() && ui.input(|input| input.key_pressed(egui::Key::Escape)) {
            pressed = Some(Press::Close);
        }
        match pressed {
            Some(Press::Start) => self.start(Job::Start, ui.ctx()),
            Some(Press::Discord) => self.start(Job::Discord, ui.ctx()),
            Some(Press::Close) => self.popup = None,
            None => {}
        }
    }
}

/// Light in the top left corner, dark in the bottom right one.
fn backdrop(all: Rect) -> Shape {
    let between = |share: f32| {
        let mix = |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * share).round() as u8;
        Color32::from_rgb(mix(LIGHT.r(), DARK.r()), mix(LIGHT.g(), DARK.g()), mix(LIGHT.b(), DARK.b()))
    };
    let mut mesh = Mesh::default();
    let corners: [(Pos2, f32); 4] = [(all.left_top(), 0.0), (all.right_top(), 0.45), (all.right_bottom(), 1.0), (all.left_bottom(), 0.55)];
    for (at, share) in corners {
        mesh.colored_vertex(at, between(share));
    }
    mesh.add_triangle(0, 1, 3);
    mesh.add_triangle(1, 2, 3);
    Shape::mesh(mesh)
}

impl eframe::App for Window {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let places = self.places();
        self.catch_up(&places);
        // Discord may open, close or update meanwhile.
        ui.ctx().request_repaint_after(Duration::from_secs(1));
        CentralPanel::default().frame(Frame::NONE).show(ui, |ui| {
            let all = ui.max_rect();
            ui.painter().add(backdrop(all));
            self.header(ui, all);
            let end = self.notice(ui, all);
            let end = self.installs(ui, all, end);
            self.buttons(ui, all, end, &places);
            self.popup(ui, all);
            self.frame(ui, all);
        });
    }
}

fn fonts() -> FontDefinitions {
    let mut fonts = FontDefinitions::default();
    let spare = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    for (name, bytes, family) in [
        ("inter", include_bytes!("../assets/Inter-Regular.ttf").as_slice(), FontFamily::Proportional),
        ("inter bold", include_bytes!("../assets/Inter-SemiBold.ttf").as_slice(), FontFamily::Name("bold".into())),
    ] {
        fonts.font_data.insert(name.to_owned(), FontData::from_static(bytes).into());
        // Letters it lacks, as in a folder's name, come from the fonts that ship with the window.
        fonts.families.insert(family, [name.to_owned()].into_iter().chain(spare.iter().cloned()).collect());
    }
    fonts
}

pub fn open() -> Result<(), String> {
    let usual = Places::new(None)?;
    let icon = IconData { rgba: LOGO.to_vec(), width: LOGO_SIDE as u32, height: LOGO_SIDE as u32 };
    let viewport = ViewportBuilder::default().with_inner_size([1200.0, 800.0]).with_min_inner_size([800.0, 580.0]).with_decorations(false).with_icon(icon);
    let options = eframe::NativeOptions { viewport, centered: true, persist_window: false, ..Default::default() };
    eframe::run_native(
        TITLE,
        options,
        Box::new(move |cc| {
            cc.egui_ctx.set_fonts(fonts());
            cc.egui_ctx.set_theme(egui::Theme::Dark);
            let picture = egui::ColorImage::from_rgba_unmultiplied([LOGO_SIDE; 2], LOGO);
            let logo = cc.egui_ctx.load_texture("logo", picture, egui::TextureOptions::LINEAR);
            Ok(Box::new(Window { logo, usual, elsewhere: false, offered: false, typed: String::new(), count: Count::default(), counted: None, busy: None, popup: None }))
        }),
    )
    .map_err(|why| why.to_string())
}
