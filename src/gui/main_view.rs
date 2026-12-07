//! Navigation and pages for the main window.

use eframe::egui;
use std::time::{Duration, Instant};

use super::status::{self, Action, Tone};
use super::{theme, widgets, App, DONATE_URL, TELEGRAM_GROUP_URL};
use crate::ops::{Cap, Cmd, InstallRow, Level, State};

#[derive(Clone, Copy, Default, PartialEq, Eq, Hash, Debug)]
enum Page {
    #[default]
    Overview,
    Integration,
    Settings,
    Log,
}

impl Page {
    const ALL: [Self; 4] = [Self::Overview, Self::Integration, Self::Settings, Self::Log];

    fn label(self) -> &'static str {
        match self {
            Self::Overview => "Overview",
            Self::Integration => "Integration",
            Self::Settings => "Settings",
            Self::Log => "Log",
        }
    }

    fn icon(self) -> &'static str {
        match self {
            Self::Overview => widgets::OVERVIEW,
            Self::Integration => widgets::INTEGRATION,
            Self::Settings => widgets::SETTINGS,
            Self::Log => widgets::LOG,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Setup {
    OwnAddress,
}

impl Setup {
    fn cap(self) -> Cap {
        Cap::OwnProxy
    }
}

#[derive(Default)]
pub(super) struct ViewState {
    page: Page,
    setup: Option<Setup>,
    focus_setup: bool,
    saving_proxy: Option<Cap>,
    proxy_saved: Option<(Cap, Result<(), String>)>,
    relay_path_copied: Option<Instant>,
    log_copied: Option<(Instant, bool)>,
    confirm_deactivation: bool,
}

impl ViewState {
    fn open(&mut self, page: Page) {
        self.page = page;
        self.setup = None;
        self.focus_setup = false;
    }

    fn begin_setup(&mut self, setup: Setup) {
        self.open(Page::Settings);
        self.proxy_saved = None;
        self.highlight(setup);
    }

    fn highlight(&mut self, setup: Setup) {
        self.setup = Some(setup);
        self.focus_setup = true;
    }

    fn focus(&mut self, step: Setup, response: &egui::Response) {
        if self.setup == Some(step) && self.focus_setup {
            self.focus_setup = false;
            response.request_focus();
            response.scroll_to_me(Some(egui::Align::Center));
        }
    }

    fn is_setting_up(&self, cap: Cap) -> bool {
        self.setup.is_some_and(|step| step.cap() == cap)
    }

    pub(super) fn proxy_saved(&mut self, cap: Cap, result: Result<(), String>) {
        if self.saving_proxy != Some(cap) {
            return;
        }
        self.saving_proxy = None;
        if result.is_ok() && self.is_setting_up(cap) {
            self.open(Page::Overview);
        }
        self.proxy_saved = Some((cap, result));
    }
}

pub fn view(app: &mut App, ui: &mut egui::Ui) {
    let colors = theme::palette(ui);
    footer_panel(colors).show(ui, |ui| footer(app, ui));

    if let Some(progress) = progress_message(app) {
        egui::Panel::bottom("main-progress")
            .exact_size(34.0)
            .frame(strip_frame(colors).fill(colors.accent))
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    ui.add(egui::Spinner::new().size(21.0).color(colors.on_accent));
                    ui.label(
                        egui::RichText::new(progress)
                            .size(14.0)
                            .strong()
                            .color(colors.on_accent),
                    );
                });
            });
    }

    egui::Panel::left("main-nav")
        .exact_size(172.0)
        .resizable(false)
        .frame(
            egui::Frame::new()
                .fill(colors.chrome)
                .inner_margin(egui::Margin::symmetric(10, 16)),
        )
        .show_separator_line(true)
        .show(ui, |ui| navigation(app, ui));

    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(colors.bg))
        .show(ui, |ui| {
            if app.main_view.page == Page::Log {
                egui::Frame::new()
                    .inner_margin(egui::Margin::symmetric(24, 20))
                    .show(ui, |ui| page_content(app, ui));
                return;
            }
            egui::ScrollArea::vertical()
                .id_salt(("main-page", app.main_view.page))
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    egui::Frame::new()
                        .inner_margin(egui::Margin::symmetric(24, 14))
                        .show(ui, |ui| page_content(app, ui));
                });
        });
    deactivation_dialog(app, ui.ctx());
}

fn strip_frame(colors: &theme::Palette) -> egui::Frame {
    egui::Frame::new()
        .fill(colors.chrome)
        .inner_margin(egui::Margin::symmetric(16, 5))
}

fn footer_panel(colors: &theme::Palette) -> egui::Panel {
    egui::Panel::bottom("main-footer")
        .exact_size(44.0)
        .frame(strip_frame(colors))
        .show_separator_line(true)
}

fn navigation(app: &mut App, ui: &mut egui::Ui) {
    let colors = theme::palette(ui);
    ui.spacing_mut().item_spacing.y = 4.0;
    for page in Page::ALL {
        let selected = page == app.main_view.page;
        let color = if selected {
            colors.accent_text
        } else {
            colors.text
        };
        let button = egui::Button::selectable(
            selected,
            widgets::icon_text(page.icon(), page.label(), color),
        )
        .fill(if selected { colors.soft } else { colors.card })
        .stroke(egui::Stroke::NONE)
        .min_size(egui::vec2(ui.available_width(), 36.0));
        if ui.add(button).clicked() && !selected {
            app.main_view.open(page);
            app.log_all_selected = false;
        }
    }
    ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
        if ui
            .link(widgets::text_icon(
                "Thanks",
                widgets::HEART,
                colors.accent_text,
            ))
            .clicked()
        {
            crate::utils::open_url_as_user(DONATE_URL);
        }
        if ui
            .link(widgets::text_icon(
                "Telegram group",
                widgets::SEND,
                colors.accent_text,
            ))
            .clicked()
        {
            crate::utils::open_url_as_user(TELEGRAM_GROUP_URL);
        }
    });
}

fn page_content(app: &mut App, ui: &mut egui::Ui) {
    match app.main_view.page {
        Page::Overview => {
            title(app, ui, Page::Overview.label());
            overview(app, ui);
        }
        Page::Integration => {
            title(app, ui, Page::Integration.label());
            integration(app, ui);
        }
        Page::Settings => {
            title(app, ui, Page::Settings.label());
            settings(app, ui);
        }
        Page::Log => journal(app, ui),
    }
}

fn elevate_button(app: &mut App, ui: &mut egui::Ui) {
    if !app.status.as_ref().is_some_and(|s| !s.admin) {
        return;
    }
    if widgets::command(
        ui,
        widgets::KEY,
        "Restart as administrator",
        false,
        !app.is_busy(),
    )
    .clicked()
    {
        app.request_elevation();
    }
}

fn title(app: &mut App, ui: &mut egui::Ui, text: &str) {
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(text).size(24.0).strong());
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            theme_toggle(app, ui);
            super::update_controls::update_button(app, ui);
            #[cfg(windows)]
            elevate_button(app, ui);
        });
    });
    ui.add_space(4.0);
}

fn theme_toggle(app: &mut App, ui: &mut egui::Ui) {
    if let (_, Some(next)) = theme_toggle_button(app.theme, ui) {
        app.theme = next;
        theme::set_preference(ui.ctx(), next);
        app.worker.send(Cmd::SetTheme(next));
    }
}

fn theme_toggle_button(
    current: crate::settings::ThemeMode,
    ui: &mut egui::Ui,
) -> (egui::Response, Option<crate::settings::ThemeMode>) {
    let colors = theme::palette(ui);
    let dark = ui.visuals().dark_mode;
    let icon = if dark { widgets::SUN } else { widgets::MOON };
    let mut hint = if dark {
        "Switch to light theme".to_string()
    } else {
        "Switch to dark theme".to_string()
    };
    if current != crate::settings::ThemeMode::System {
        hint.push_str("\nRight-click for system theme");
    }
    let resp = ui
        .add(
            egui::Button::new(
                egui::RichText::new(icon)
                    .font(theme::icon_font(17.0))
                    .color(colors.muted),
            )
            .frame_when_inactive(false)
            .min_size(egui::vec2(32.0, 32.0)),
        )
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(hint);
    let next = if resp.clicked() {
        Some(if dark {
            crate::settings::ThemeMode::Light
        } else {
            crate::settings::ThemeMode::Dark
        })
    } else if resp.secondary_clicked() && current != crate::settings::ThemeMode::System {
        Some(crate::settings::ThemeMode::System)
    } else {
        None
    };
    (resp, next)
}

/// Everything the verdict is made of, read off the window's own state.
fn facts(app: &App) -> Option<status::Facts> {
    let s = app.status.as_ref()?;
    Some(status::Facts::read(s, &app.gate, app.gate_at.elapsed()))
}

fn status_card(app: &mut App, ui: &mut egui::Ui) {
    let colors = theme::palette(ui);
    let Some(f) = facts(app) else {
        widgets::card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.add(egui::Spinner::new().size(16.0));
                ui.label(egui::RichText::new("Checking the system…").size(15.0));
            });
        });
        return;
    };
    let h = status::headline(&f);
    let (icon, accent, fill) = match h.tone {
        Tone::Ok => (widgets::ANSWER, colors.accent_text, colors.soft),
        Tone::Wait => (widgets::WAIT, colors.accent_text, colors.soft),
        Tone::Fixing => (widgets::REPAIR, colors.warn, colors.card),
        Tone::Action => (widgets::ALERT, colors.bad, colors.card),
        Tone::Off => (widgets::POWER, colors.muted, colors.card),
    };
    // Ages on the card count up on their own; without a repaint “a minute ago”
    // would stay “a minute ago” until the mouse moved.
    if f.refusal.is_some() || f.answer.is_some() || f.dropped.is_some() || f.verify.is_some() {
        ui.ctx().request_repaint_after(Duration::from_secs(1));
    }

    let busy = app.is_busy();
    let mut pressed: Option<Action> = None;
    let mut copy = false;
    let mut reveal: Option<std::path::PathBuf> = None;
    egui::Frame::new()
        .fill(fill)
        .corner_radius(egui::CornerRadius::same(theme::RADIUS))
        .inner_margin(egui::Margin::symmetric(16, 11))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(egui::vec2(34.0, 34.0), egui::Sense::hover());
                ui.painter().rect_filled(rect, egui::CornerRadius::same(6), colors.bg);
                ui.painter().text(
                    rect.center(), egui::Align2::CENTER_CENTER, icon, theme::icon_font(19.0), accent,
                );
                if h.tone == Tone::Ok {
                    ui.vertical(|ui| {
                        ui.label(egui::RichText::new("Model replied").size(22.0).strong());
                        if let Some(ago) = f.answer {
                            ui.label(egui::RichText::new(format!("Last reply {}", status::ago_text(ago))).size(12.5).color(colors.muted));
                        }
                    });
                    if let Some(route) = f.route.as_deref().filter(|r| !r.is_empty()) {
                        ui.add_space(16.0);
                        route_badge_box(ui, route, colors);
                    }
                } else {
                    ui.label(egui::RichText::new(&h.title).size(22.0).strong());
                }
            });
            if h.tone != Tone::Ok {
                ui.label(egui::RichText::new(&h.detail).size(13.5).color(colors.text));
            }
            let exclusion_path = status::exclusion_path(&f, &h);
            if h.action.is_some() || exclusion_path.is_some() {
                ui.add_space(10.0);
                ui.horizontal_wrapped(|ui| {
                    if let Some(action) = h.action {
                        if widgets::primary(ui, action.label(), !busy).clicked() {
                            pressed = Some(action);
                        }
                    }
                    if let Some(path) = &exclusion_path {
                        let copied = app
                            .main_view
                            .relay_path_copied
                            .is_some_and(|at| at.elapsed() < Duration::from_secs(4));
                        let label = if copied {
                            "Path copied"
                        } else {
                            "Copy path"
                        };
                        if widgets::command(ui, widgets::COPY, label, false, true)
                            .on_hover_text(format!(
                                "Copy path {path} to add it to your antivirus, firewall, or VPN exclusions"
                            ))
                            .clicked()
                        {
                            if !crate::utils::set_clipboard_text(path) {
                                ui.ctx().copy_text(path.clone());
                            }
                            app.main_view.relay_path_copied = Some(Instant::now());
                        }
                        if copied {
                            ui.ctx().request_repaint_after(Duration::from_millis(500));
                        }
                    }
                });
            }
            if super::report::ENABLED {
                ui.add_space(6.0);
                // The saved file is named on a line of its own, under the buttons.
                // A report the size of these is pasted into a chat as a wall of
                // text nobody reads and half of them arrive truncated, so the file
                // *is* the deliverable and its name is what the user has to act on;
                // the path is not shown, because “the desktop” plus “Show file” is
                // what actually gets them to it.
                let saved = app
                    .report_saved
                    .clone()
                    .filter(|(at, _)| at.elapsed() < REPORT_SHOWN_FOR);
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(!busy, egui::Button::new(egui::RichText::new("Save report").size(12.5)))
                        .on_hover_text("A complete diagnostic report in one file on your desktop. Attach it to your message to help explain why Antigravity is or is not responding.")
                        .clicked()
                    {
                        copy = true;
                    }
                    if let Some((_, path)) = &saved {
                        if ui
                            .add(egui::Button::new(egui::RichText::new("Show file").size(12.5)))
                            .on_hover_text("Open report folder")
                            .clicked()
                        {
                            reveal = Some(path.clone());
                        }
                    }
                });
                if let Some((_, path)) = &saved {
                    ui.add_space(4.0);
                    ui.label(
                        egui::RichText::new(format!(
                            "Report saved to your desktop as “{}”. Attach this file to your message.",
                            path.file_name()
                                .map(|f| f.to_string_lossy().into_owned())
                                .unwrap_or_default()
                        ))
                        .size(12.5)
                        .color(theme::palette(ui).ok),
                    );
                    ui.ctx().request_repaint_after(Duration::from_millis(500));
                }
                if app
                    .report_clipboard_at
                    .is_some_and(|at| at.elapsed() < REPORT_SHOWN_FOR)
                {
                    ui.add_space(4.0);
                    ui.label(
                        egui::RichText::new(
                            "Could not save the file. The report was copied to the clipboard; paste it into your message.",
                        )
                        .size(12.5)
                        .color(theme::palette(ui).warn),
                    );
                    ui.ctx().request_repaint_after(Duration::from_millis(500));
                }
            }
        });

    match pressed {
        Some(Action::EnableAll) => app.worker.send(Cmd::EnableAll),
        Some(Action::Repair) => app.worker.send(Cmd::Repair),
        Some(Action::Elevate) => app.request_elevation(),
        Some(Action::Verify) => {
            if let Some((_, url)) = &f.verify {
                crate::utils::open_url_as_user(url);
            }
        }
        None => {}
    }
    if copy {
        let text = super::report::build(app.status.as_ref(), &app.gate);
        // The clipboard as well, always: it costs nothing and a user who would
        // rather paste still can.
        ui.ctx().copy_text(text.clone());
        let now = std::time::Instant::now();
        match crate::utils::desktop_dir()
            .and_then(|dir| crate::utils::save_text_file(&dir, crate::utils::REPORT_FILE, &text))
        {
            Some(path) => {
                app.report_saved = Some((now, path));
                app.report_clipboard_at = None;
            }
            None => {
                app.report_saved = None;
                app.report_clipboard_at = Some(now);
            }
        }
    }
    if let Some(path) = reveal {
        crate::utils::reveal_in_explorer(&path);
    }
    if f.relay_uses_vpn {
        ui.add_space(6.0);
        ui.label(egui::RichText::new(status::VPN_TRAFFIC_NOTICE).color(theme::palette(ui).warn));
        vpn_exclusion_button(app, ui, &f);
    }
}

fn route_badge_box(ui: &mut egui::Ui, route: &str, colors: &theme::Palette) -> egui::Rect {
    let target_w = ui.available_width().max(220.0);
    egui::Frame::new()
        .fill(colors.bg)
        .stroke(egui::Stroke::new(1.0, colors.line))
        .corner_radius(egui::CornerRadius::same(theme::RADIUS_SMALL))
        .inner_margin(egui::Margin::symmetric(14, 6))
        .show(ui, |ui| {
            ui.set_min_width((target_w - 28.0).max(180.0));
            ui.vertical(|ui| {
                ui.label(
                    egui::RichText::new("Active route")
                        .size(11.5)
                        .color(colors.muted),
                );
                ui.label(
                    egui::RichText::new(route)
                        .size(14.5)
                        .strong()
                        .color(colors.text),
                );
            });
        })
        .response
        .rect
}

/// How long the card goes on saying where the report was saved. Four seconds
/// was right for “copied”; this one is an instruction to go and find a
/// file and attach it, and the user is in another window by then.
const REPORT_SHOWN_FOR: Duration = Duration::from_secs(30);

// ---------------------------------------------------------------------------
// Antigravity: the three switches anyone needs, and the installs
// ---------------------------------------------------------------------------

fn overview(app: &mut App, ui: &mut egui::Ui) {
    status_card(app, ui);
    ui.add_space(6.0);
    if ui.available_width() >= 620.0 {
        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.x = 24.0;
            let painter = ui.painter().clone();
            ui.columns(2, |columns| {
                account_controls(app, &mut columns[0]);
                network_controls(app, &mut columns[1]);
                let left = columns[0].min_rect();
                let right = columns[1].min_rect();
                painter.vline(
                    (left.right() + right.left()) / 2.0,
                    left.top()..=left.bottom().max(right.bottom()),
                    egui::Stroke::new(1.0, theme::palette(&columns[0]).line),
                );
            });
        });
    } else {
        account_controls(app, ui);
        ui.add_space(8.0);
        network_controls(app, ui);
    }
}

fn section_title(ui: &mut egui::Ui, label: &str) {
    ui.label(egui::RichText::new(label).size(15.0).strong());
}

fn account_controls(app: &mut App, ui: &mut egui::Ui) {
    section_title(ui, "Controls");
    cap_row(app, ui, Cap::ClientPatch);
    ui.separator();
    bypass_master(app, ui);
    ui.separator();
    cap_row(app, ui, Cap::Watchdog);
    #[cfg(windows)]
    {
        ui.separator();
        app.startup.view(ui);
    }
}

fn network_controls(app: &mut App, ui: &mut egui::Ui) {
    section_title(ui, "Network and proxy");
    let caps = [Cap::Dns, Cap::LocalProxy, Cap::OwnProxy];
    for (index, cap) in caps.into_iter().enumerate() {
        if index > 0 {
            ui.separator();
        }
        cap_row(app, ui, cap);
    }
}

fn control_label(ui: &mut egui::Ui, icon: &str, title: &str, hint: &str) {
    let colors = theme::palette(ui);
    ui.add(egui::Label::new(widgets::icon_text(
        icon,
        title,
        colors.text,
    )))
    .on_hover_text(hint);
}

fn bypass_master(app: &mut App, ui: &mut egui::Ui) {
    let mut on = app.status.as_ref().is_some_and(|status| status.bypass_on());
    let enabled = app.status.is_some() && !app.is_busy();
    let flipped = widgets::switch_row(ui, &mut on, enabled, "Bypass error 400", |ui| {
        control_label(
            ui,
            widgets::ROUTE,
            "Bypass error 400",
            status::BYPASS_TEXT.1,
        );
    });
    if flipped {
        for cap in crate::ops::bypass_order(on) {
            app.worker.send(Cmd::Set(cap, on));
        }
    }
}

fn integration(app: &mut App, ui: &mut egui::Ui) {
    let Some(rows) = app.status.as_ref().map(|status| status.installs.clone()) else {
        ui.horizontal(|ui| {
            ui.add(egui::Spinner::new().size(14.0));
            widgets::hint(ui, "Searching…");
        });
        return;
    };
    let colors = theme::palette(ui);
    egui::Frame::new()
        .fill(colors.card)
        .corner_radius(egui::CornerRadius::same(theme::RADIUS))
        .inner_margin(egui::Margin::symmetric(12, 8))
        .stroke(egui::Stroke::new(1.0, colors.line))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                section_title(ui, "Antigravity installations");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let found = rows.iter().filter(|row| row.path.is_some()).count();
                    ui.label(
                        egui::RichText::new(format!("Found {found} of {}", rows.len()))
                            .size(12.5)
                            .color(colors.muted),
                    );
                });
            });
            ui.separator();
            for (index, row) in rows.iter().enumerate() {
                if index > 0 {
                    ui.separator();
                }
                ui.push_id(index, |ui| integration_row(app, ui, row));
            }
        });
}

fn integration_row(app: &mut App, ui: &mut egui::Ui, row: &InstallRow) {
    let colors = theme::palette(ui);
    let enabled = !app.is_busy();
    ui.horizontal(|ui| {
        ui.set_min_height(32.0);
        let label = ui.label(row.label);
        if let Some(path) = &row.path {
            label.on_hover_text(path.display().to_string());
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let edit = ui.add_enabled(
                enabled,
                egui::Button::new(widgets::icon_text(widgets::FOLDER, "", colors.muted))
                    .frame_when_inactive(false)
                    .min_size(egui::vec2(32.0, 28.0)),
            );
            if edit.on_hover_text("Set the path manually").clicked() {
                app.path_dialog = Some(
                    row.path
                        .as_ref()
                        .map(|path| path.display().to_string())
                        .unwrap_or_default(),
                );
            }
            match (&row.path, row.patched) {
                (Some(path), Some(true)) => {
                    if widgets::command(ui, widgets::REPAIR, "Undo patch", false, enabled).clicked()
                    {
                        app.worker.send(Cmd::UnpatchInstall(path.clone()));
                    }
                    ui.label(widgets::icon_text(
                        widgets::CHECK,
                        "Patch applied",
                        colors.ok,
                    ));
                }
                (Some(path), Some(false)) => {
                    if widgets::command(ui, widgets::REPAIR, "Apply patch", false, enabled)
                        .clicked()
                    {
                        app.worker.send(Cmd::PatchInstall(path.clone()));
                    }
                    ui.label(widgets::icon_text("", "Not patched", colors.muted));
                }
                (None, _) => {
                    ui.label(widgets::icon_text("", "Not found", colors.muted));
                }
                (Some(_), None) => {
                    ui.label(widgets::icon_text("", "Patch not verified", colors.muted));
                }
            }
        });
    });
}

/// Debug builds can unfold network diagnostics on start.
fn dev_open() -> bool {
    cfg!(debug_assertions) && std::env::var_os("AG_UNLOCKER_DEV_OPEN").is_some()
}

fn advanced_network(app: &mut App, ui: &mut egui::Ui) {
    let facts = facts(app);
    let relay_uses_vpn = facts.as_ref().is_some_and(|f| f.relay_uses_vpn);
    network_facts(app, ui, relay_uses_vpn);
    if let Some(facts) = facts.as_ref().filter(|f| !f.relay_uses_vpn) {
        vpn_exclusion_button(app, ui, facts);
    }
    ui.separator();
    providers_list(app, ui);
}

/// A small `i` icon that opens or closes the text kept under `key`. Returns whether
/// the text is showing.
fn info_toggle(ui: &mut egui::Ui, key: &str) -> bool {
    let id = egui::Id::new(key);
    let mut open = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
    if widgets::info_button(ui, open).clicked() {
        open = !open;
    }
    ui.data_mut(|d| d.insert_temp(id, open));
    open
}

fn info_open(ui: &egui::Ui, key: &str) -> bool {
    ui.data(|d| d.get_temp::<bool>(egui::Id::new(key)))
        .unwrap_or(false)
}

fn vpn_exclusion_path(facts: &status::Facts) -> std::io::Result<std::path::PathBuf> {
    match (facts.relay_running, facts.relay_exe.as_str()) {
        (true, "") => Ok(crate::background::installed_exe()),
        (true, path) => Ok(path.into()),
        (false, _) => std::env::current_exe(),
    }
}

/// Copies the executable path needed by per-app split tunnelling.
fn vpn_exclusion_button(app: &mut App, ui: &mut egui::Ui, facts: &status::Facts) {
    let copied = app
        .vpn_path_copied
        .is_some_and(|at| at.elapsed() < Duration::from_secs(5));
    let label = if copied {
        "Path copied"
    } else {
        "Copy path for VPN exclusion"
    };
    ui.horizontal(|ui| {
        if ui
            .add(egui::Button::new(egui::RichText::new(label).size(13.0)))
            .clicked()
        {
            if let Ok(exe) = vpn_exclusion_path(facts) {
                let path = exe.display().to_string();
                if crate::utils::set_clipboard_text(&path) {
                    app.vpn_path_copied = Some(std::time::Instant::now());
                } else {
                    ui.ctx().copy_text(path);
                }
            }
        }
        info_toggle(ui, "vpn-info");
    });
    if info_open(ui, "vpn-info") {
        widgets::hint(
            ui,
            "Copies the path to the running bypass service or, if the service is disabled, to AI Unlocker itself. Add this path to your VPN exclusions.",
        );
    }
    if copied {
        ui.ctx().request_repaint_after(Duration::from_millis(500));
    }
}

/// What the relay says about the network right now: the VPN, where it comes
/// out, and the path in use. Facts, not advice - there is nothing here the
/// user has to act on, which is why it sits in the folded section.
fn network_facts(app: &App, ui: &mut egui::Ui, relay_uses_vpn: bool) {
    let Some(r) = app.gate.relay.as_ref() else {
        return;
    };
    let vpn = if !r.tunnel {
        "No VPN detected.".to_string()
    } else if r.vpn_exit.is_empty() {
        "VPN is active — the service's connections to the supported services bypass it.".to_string()
    } else if crate::upstream::region_is_blocked(&r.vpn_exit) {
        format!(
            "VPN is active, exit: {} — it returns error 400, so connections bypass it.",
            r.vpn_exit
        )
    } else {
        format!(
            "VPN is active, exit: {} — it is being used as one of the routes.",
            r.vpn_exit
        )
    };
    if !relay_uses_vpn {
        widgets::hint(ui, &vpn);
    }
    if !r.route.is_empty() {
        widgets::hint(ui, &format!("Current first route: {}.", r.route));
    }
    if !r.loopback {
        widgets::hint(
            ui,
            "The service is not intercepting Google server names yet. Antigravity uses those names \
             only if it is restarted after enabling the bypass.",
        );
    }
    ui.add_space(8.0);
    ui.separator();
    ui.add_space(8.0);
}

/// How a provider's name is written in the list.
///
/// The pool stores them the way they are typed as hostnames — all lower case —
/// which reads as sloppy in a list of proper names. An acronym stays an acronym
/// (`dns-ai.ru` → `DNS-AI.RU`); everything else just gets its first letter.
/// Presentation only: the stored name is what every switch, the deny-list and
/// the saved order are keyed by, and it never changes.
fn providers_list(app: &mut App, ui: &mut egui::Ui) {
    // Copied out before anything is drawn: the rows below need `&mut app` for
    // the rotation switch, and holding a borrow of `app.status` across that is
    // what the borrow checker (rightly) refuses.
    let Some((dns_on, rotating)) = app
        .status
        .as_ref()
        .map(|s| (s.dns.is_on(), s.dns_rotation.is_on()))
    else {
        return;
    };
    // Drawn from the window's own copy, which a drag rearranges immediately; the
    // worker's snapshot is adopted back into it whenever no drag is in flight.
    let providers = app.providers_local.clone();
    if providers.is_empty() {
        return;
    }
    let mut flip: Option<(String, bool)> = None;
    // (from, to) — set the moment the pointer passes over another row, not on
    // release: the row has to follow the cursor while the button is still down.
    let mut moved: Option<(usize, usize)> = None;
    let mut dropped = false;

    egui::CollapsingHeader::new(
        egui::RichText::new("DNS servers to use")
            .size(12.5)
            .color(theme::palette(ui).muted),
    )
    .id_salt("providers")
    .default_open(true)
    .show(ui, |ui| {
        let first_on = providers.iter().position(|p| p.enabled);
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new("Reorder by dragging the “≡” handle")
                    .size(12.0)
                    .color(theme::palette(ui).muted),
            );
            info_toggle(ui, "providers-info");
        });
        if info_open(ui, "providers-info") {
            widgets::hint(
                ui,
                "Drag the handles on the left to reorder. The first server in the list is queried first.",
            );
        }
        ui.add_space(4.0);

        for (i, p) in providers.iter().enumerate() {
            let row = ui
                .horizontal(|ui| {
                    ui.add_space(6.0);
                    // Only the grip drags. Making the whole row a drag source
                    // put a drag sense over the switch too, so aiming at the
                    // switch and moving a pixel dragged the row instead of
                    // toggling it.
                    //
                    // The id is keyed by name, not by index: an id tied to the
                    // position would follow the slot rather than the row.
                    let id = egui::Id::new(("dns-provider", p.name.as_str()));
                    ui.dnd_drag_source(id, i, |ui| {
                        ui.label(
                            egui::RichText::new("≡")
                                .size(15.0)
                                .color(theme::palette(ui).muted),
                        );
                    })
                    .response
                    .on_hover_cursor(egui::CursorIcon::Grab);

                    // Not tied to `busy`: a provider switch is a settings write
                    // and answers at once, so it must not wait behind whatever
                    // the worker is doing for another switch.
                    let mut on = p.enabled;
                    let label = status::provider_name(&p.name);
                    if widgets::switch(ui, &mut on, dns_on && p.available, &label).changed() {
                        flip = Some((p.name.clone(), on));
                    }
                    // Without rotation only the first enabled one is ever asked,
                    // so the rest are drawn as what they are: on, but not in use.
                    let idle = !rotating && p.enabled && first_on != Some(i);
                    let text = egui::RichText::new(label).size(13.0);
                    ui.label(if idle || !p.available {
                        text.color(theme::palette(ui).muted)
                    } else {
                        text
                    });
                    if !p.available {
                        widgets::hint(ui, "— not set");
                    } else if idle {
                        widgets::hint(ui, "— not in use");
                    }
                })
                .response;

            // The whole row is the drop target, not just the grip: aiming at a
            // 15 px glyph to finish a drag is not something anyone should have
            // to do.
            // Hover, not release: the list rearranges under the pointer while
            // the button is still down, which is what makes a drag feel like
            // moving a thing rather than aiming at a slot.
            if let Some(from) = row.dnd_hover_payload::<usize>() {
                if *from != i {
                    moved = Some((*from, i));
                }
            }
            if row.dnd_release_payload::<usize>().is_some() {
                dropped = true;
            }
        }

        ui.add_space(6.0);
        ui.separator();
        ui.add_space(4.0);
        cap_row(app, ui, Cap::DnsRotation);
    });

    if let Some((name, on)) = flip {
        // The row flips under the pointer this frame; the worker's snapshot
        // confirms (or, for the last provider, takes it back) a moment later.
        if let Some(row) = app.providers_local.iter_mut().find(|r| r.name == name) {
            row.enabled = on;
        }
        app.worker.send(Cmd::SetProvider(name, on));
    }
    if let Some((from, to)) = moved {
        if from < app.providers_local.len() && to < app.providers_local.len() {
            let row = app.providers_local.remove(from);
            app.providers_local.insert(to, row);
            // The payload has to follow the row to its new index, or the next
            // frame would think it is still being dragged from the old slot and
            // move it straight back.
            egui::DragAndDrop::set_payload(ui.ctx(), to);
            app.providers_reordering = true;
        }
    }

    // Saved once, when the button comes up. Writing on every hover would be a
    // file write per frame of a drag.
    if dropped && app.providers_reordering {
        app.providers_reordering = false;
        let order: Vec<String> = app.providers_local.iter().map(|p| p.name.clone()).collect();
        app.worker.send(Cmd::ReorderProviders(order));
    }
    // A drag abandoned outside the list (or one that changed nothing) must not
    // leave the window refusing the worker's snapshots for ever.
    if app.providers_reordering && ui.input(|i| i.pointer.any_released()) {
        app.providers_reordering = false;
        let order: Vec<String> = app.providers_local.iter().map(|p| p.name.clone()).collect();
        app.worker.send(Cmd::ReorderProviders(order));
    }
}

fn settings(app: &mut App, ui: &mut egui::Ui) {
    proxy_heading(app, ui, Cap::OwnProxy);
    proxy_field(app, ui, Cap::OwnProxy);
    ui.add_space(4.0);
    ui.separator();
    custom_dns_field(app, ui);
    ui.add_space(4.0);
    ui.separator();
    ui.add_space(4.0);
    egui::CollapsingHeader::new("Advanced network settings")
        .default_open(dev_open())
        .show(ui, |ui| advanced_network(app, ui));
}

fn proxy_configured(app: &App, cap: Cap) -> bool {
    cap == Cap::OwnProxy
        && app
            .status
            .as_ref()
            .is_some_and(|status| status.own_proxy_configured)
}

fn proxy_heading(app: &App, ui: &mut egui::Ui, _cap: Cap) {
    let colors = theme::palette(ui);
    let on = app
        .status
        .as_ref()
        .is_some_and(|status| status.own_proxy.is_on());
    let configured = proxy_configured(app, Cap::OwnProxy);
    let (text, color) = if on {
        ("Enabled", colors.ok)
    } else if configured {
        ("Disabled", colors.muted)
    } else {
        ("Not configured", colors.muted)
    };
    ui.horizontal(|ui| {
        section_title(ui, status::switch_text(Cap::OwnProxy).0);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(egui::RichText::new(text).size(12.0).color(color));
        });
    });
}

fn proxy_field(app: &mut App, ui: &mut egui::Ui, _cap: Cap) {
    let cap = Cap::OwnProxy;
    let enabled = !app.is_busy() && app.main_view.saving_proxy.is_none();
    let enabling = app.main_view.is_setting_up(cap);
    let step = Setup::OwnAddress;
    let color = theme::palette(ui);
    let label = ui.label(
        egui::RichText::new("Proxy address")
            .size(12.5)
            .color(color.muted),
    );
    let mut submitted = false;
    ui.horizontal(|ui| {
        let button_width = if enabling { 186.0 } else { 128.0 };
        let available = (ui.available_width() - button_width).max(80.0);
        let selected = app.main_view.setup == Some(step);
        let field = egui::TextEdit::singleline(&mut app.own_proxy_input)
            .hint_text("user:password@address:port")
            .desired_width(available)
            .margin(egui::Margin::symmetric(9, 7))
            .background_color(if selected { color.soft } else { color.sunken });
        let response = ui
            .add_enabled(enabled, field)
            .labelled_by(label.id)
            .on_hover_text("user:password@address:port or address:port");
        app.main_view.focus(step, &response);
        let can_save = enabled && ((!enabling) || !app.own_proxy_input.trim().is_empty());
        let save_text = if enabling { "Save and enable" } else { "Save" };
        let enter = response.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
        submitted = widgets::command(ui, widgets::CHECK, save_text, false, can_save).clicked()
            || (can_save && enter);
    });
    if submitted {
        app.main_view.saving_proxy = Some(cap);
        app.main_view.proxy_saved = None;
        app.worker.send(Cmd::SetOwnProxy {
            text: app.own_proxy_input.trim().to_string(),
            enable: enabling,
        });
    }
    if let Some((saved_cap, result)) = &app.main_view.proxy_saved {
        if *saved_cap == cap {
            let (text, ink) = match result {
                Ok(()) => ("Saved", color.ok),
                Err(error) => (error.as_str(), color.bad),
            };
            ui.label(egui::RichText::new(text).size(12.5).color(ink));
        }
    }
}

/// User DNS joins the existing provider pool.
fn custom_dns_field(app: &mut App, ui: &mut egui::Ui) {
    section_title(ui, "Custom DNS");
    let colors = theme::palette(ui);
    let enabled = !app.is_busy();
    let label = ui.label(
        egui::RichText::new("DNS address")
            .size(12.5)
            .color(colors.muted),
    );
    ui.horizontal(|ui| {
        let response = ui.add_enabled(
            enabled,
            egui::TextEdit::singleline(&mut app.custom_dns_input)
                .hint_text("IPv4, DoH, or DoT")
                .desired_width((ui.available_width() - 128.0).max(80.0))
                .margin(egui::Margin::symmetric(9, 7)),
        ).labelled_by(label.id).on_hover_text(
            "Separate multiple addresses with spaces. Examples: 77.88.8.8, https://dns.example.com/dns-query, tls://dns.example.com.",
        );
        let enter = response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if widgets::command(ui, widgets::CHECK, "Save", false, enabled).clicked() || (enabled && enter) {
            app.worker.send(Cmd::SetCustomDns(app.custom_dns_input.clone()));
        }
    });
}

fn cap_row(app: &mut App, ui: &mut egui::Ui, cap: Cap) {
    let (title, icon, setup) = match cap {
        Cap::ClientPatch => ("Unlock sign-in", widgets::KEY, None),
        Cap::Watchdog => ("Automatic patching", widgets::REFRESH, None),
        Cap::Dns => ("DNS-AI bypass", widgets::DNS, None),
        Cap::LocalProxy => ("Local proxy", widgets::SERVER, None),
        Cap::OwnProxy => ("Custom HTTP proxy", widgets::PROXY, Some(Setup::OwnAddress)),
        Cap::DnsRotation => (status::switch_text(cap).0, widgets::REFRESH, None),
    };
    let (_, hint) = status::switch_text(cap);
    let state = app
        .status
        .as_ref()
        .map(|s| s.get(cap))
        .unwrap_or(&State::Off);
    let mut on = state.is_on();
    let blocked = matches!(state, State::Blocked(_));
    let needs_admin_now = cap.needs_admin() && app.status.as_ref().is_some_and(|s| !s.admin);
    let enabled = app.status.is_some() && !app.is_busy() && !blocked && !needs_admin_now;
    let new_setup = setup.filter(|_| !on && !proxy_configured(app, cap));
    let colors = theme::palette(ui);
    let mut want_elevate = false;

    let flipped = widgets::switch_row(ui, &mut on, enabled, title, |ui| {
        control_label(ui, icon, title, hint);
        if needs_admin_now {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(
                        state
                            .note()
                            .unwrap_or("Administrator privileges are required"),
                    )
                    .size(12.0)
                    .color(colors.warn),
                );
                if ui
                    .link(
                        egui::RichText::new("Restart")
                            .size(12.0)
                            .color(colors.accent_text),
                    )
                    .on_hover_text("Restart as administrator")
                    .clicked()
                {
                    want_elevate = true;
                }
            });
        } else {
            let note = state.note().or(if new_setup.is_some() {
                Some("Not configured")
            } else {
                None
            });
            if let Some(note) = note {
                ui.label(egui::RichText::new(note).size(12.0).color(if blocked {
                    colors.warn
                } else {
                    colors.muted
                }));
            }
        }
    });
    if want_elevate {
        app.request_elevation();
    }
    if flipped {
        if let Some(step) = new_setup {
            app.main_view.begin_setup(step);
        } else {
            app.worker.send(Cmd::Set(cap, on));
        }
    }
}

/// One log line as it is drawn — and as it is copied, so what lands on the
/// clipboard is what was on screen.
fn log_line(level: Level, line: &str) -> String {
    if level == Level::Step {
        format!("— {line}")
    } else {
        line.to_string()
    }
}

fn journal_text(log: &[(Level, String)]) -> String {
    log.iter()
        .map(|(level, line)| log_line(*level, line))
        .collect::<Vec<_>>()
        .join("\n")
}

fn journal(app: &mut App, ui: &mut egui::Ui) {
    // Consume select-all/copy before egui's per-label selection sees the event.
    log_keys(app, ui);
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(Page::Log.label()).size(24.0).strong());
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            theme_toggle(app, ui);
            super::update_controls::update_button(app, ui);
            #[cfg(windows)]
            elevate_button(app, ui);
            if widgets::command(ui, widgets::COPY, "Copy log", false, !app.log.is_empty()).clicked()
            {
                let copied = crate::utils::set_clipboard_text(&journal_text(&app.log));
                app.main_view.log_copied = Some((Instant::now(), copied));
            }
            if let Some((at, copied)) = app.main_view.log_copied {
                let show_for = Duration::from_secs(4);
                if at.elapsed() < show_for {
                    let colors = theme::palette(ui);
                    let (text, color) = if copied {
                        ("Log copied", colors.ok)
                    } else {
                        ("Could not copy", colors.bad)
                    };
                    ui.label(egui::RichText::new(text).size(12.0).color(color));
                    ui.ctx()
                        .request_repaint_after(show_for.saturating_sub(at.elapsed()));
                }
            }
        });
    });
    ui.separator();
    egui::ScrollArea::vertical()
        .id_salt("journal-lines")
        .stick_to_bottom(true)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if app.log.is_empty() {
                widgets::hint(ui, "Empty");
            }
            let colors = theme::palette(ui);
            let fill = ui.visuals().selection.bg_fill;
            for (level, line) in &app.log {
                let color = match level {
                    Level::Ok => colors.ok,
                    Level::Warn => colors.warn,
                    Level::Err => colors.bad,
                    Level::Step => colors.text,
                    Level::Info => colors.muted,
                };
                let mut text = egui::RichText::new(log_line(*level, line))
                    .color(color)
                    .size(13.0);
                if *level == Level::Step {
                    text = text.strong();
                }
                if app.log_all_selected {
                    text = text.background_color(fill);
                }
                ui.label(text);
            }
        });
}

/// Ctrl+A over the journal, then Ctrl+C.
///
/// Both work on non-Latin keyboard layouts; this is intentional:
/// egui-winit resolves a key as `logical.or(physical)`, so with a non-Latin
/// layout, logical keys may not map to these shortcuts, so the *physical* A and C
/// are used instead. What this adds is the select-all, which egui has no notion
/// of across a pile of separate labels — so it is our own flag, drawn as a
/// selection behind every line and copied as one block.
fn log_keys(app: &mut App, ui: &mut egui::Ui) {
    // While a text field has the keyboard, Ctrl+A belongs to that field.
    let typing = ui.memory(|m| m.focused()).is_some();

    if !typing && ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::A)) {
        app.log_all_selected = !app.log.is_empty();
    }

    if app.log_all_selected {
        // Only while our own selection is up, so a selection made with the mouse
        // is still copied by egui's label machinery rather than overwritten with
        // the whole journal.
        let copy = ui.input_mut(|i| {
            let asked = i
                .events
                .iter()
                .any(|e| matches!(e, egui::Event::Copy | egui::Event::Cut));
            if asked {
                i.events
                    .retain(|e| !matches!(e, egui::Event::Copy | egui::Event::Cut));
            }
            asked
        });
        if copy {
            ui.ctx().copy_text(journal_text(&app.log));
        }
        // Any click, or Escape, gives the selection up — otherwise the next
        // Ctrl+C anywhere in the window would still copy the journal.
        let dismissed = ui.input(|i| i.pointer.any_pressed() || i.key_pressed(egui::Key::Escape));
        if dismissed {
            app.log_all_selected = false;
        }
    }
}

fn progress_message(app: &App) -> Option<&str> {
    #[cfg(windows)]
    {
        if app.startup.applying() {
            return Some("Applying the startup setting…");
        }
    }
    if let Some(message) = app.app_update.progress() {
        return Some(message);
    }
    if let Some(message) = app.busy.as_deref() {
        return Some(message);
    }
    app.main_view.saving_proxy.map(|cap| match cap {
        Cap::OwnProxy => "Checking the proxy…",
        _ => "Applying the setting…",
    })
}

fn footer(app: &mut App, ui: &mut egui::Ui) {
    let colors = theme::palette(ui);
    ui.horizontal(|ui| {
        let (label, color) = match app.status.as_ref() {
            Some(s) if s.relay_outdated => ("Service is outdated", colors.warn),
            Some(s) if s.relay_running => ("Service is running", colors.ok),
            Some(_) => ("Service is stopped", colors.muted),
            None => ("Checking the service…", colors.muted),
        };
        widgets::dot(ui, color);
        ui.label(egui::RichText::new(label).size(12.5).color(colors.muted));
        if app.main_view.page == Page::Overview {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if deactivation_button(ui, !app.is_busy()).clicked() {
                    app.main_view.confirm_deactivation = true;
                }
            });
        } else {
            ui.allocate_space(egui::vec2(0.0, 32.0));
        }
    });
}

fn deactivation_button(ui: &mut egui::Ui, enabled: bool) -> egui::Response {
    let colors = theme::palette(ui);
    ui.add_enabled(
        enabled,
        egui::Button::new(widgets::icon_text(
            widgets::POWER,
            "Full deactivation",
            colors.muted,
        ))
        .frame_when_inactive(false)
        .min_size(egui::vec2(0.0, 32.0)),
    )
    .on_hover_text("Remove patches, disable error 400 bypass, and remove background services")
}

fn deactivation_dialog(app: &mut App, ctx: &egui::Context) {
    if !app.main_view.confirm_deactivation {
        return;
    }
    let dialog = egui::Modal::new(egui::Id::new("confirm-deactivation")).show(ctx, |ui| {
        ui.set_max_width(420.0);
        section_title(ui, "Full deactivation");
        ui.label("Antigravity will be closed. Patches will be removed, the bypass disabled, and AI Unlocker background services and data deleted.");
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let confirm = widgets::command(ui, widgets::POWER, "Deactivate", false, !app.is_busy()).clicked();
            let cancel = ui.button("Cancel").clicked();
            (confirm, cancel)
        }).inner
    });
    let (confirm, cancel) = dialog.inner;
    if confirm {
        app.busy = Some("Full deactivation".into());
        app.worker.send(Cmd::Deactivate);
    }
    if confirm || cancel || dialog.should_close() {
        app.main_view.confirm_deactivation = false;
    }
}

/// The pencil dialog: type or paste a folder, we resolve it to an install root.
pub fn path_dialog(app: &mut App, ctx: &egui::Context) {
    let Some(mut text) = app.path_dialog.take() else {
        return;
    };
    let mut keep_open = true;
    let mut submit = false;

    egui::Window::new("Antigravity path")
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            ui.set_min_width(420.0);
            widgets::hint(
                ui,
                "Installation folder for Antigravity, the IDE, or CLI. You can enter a nested folder; \
                 the installation root will be detected automatically.",
            );
            ui.add_space(8.0);
            ui.add(
                egui::TextEdit::singleline(&mut text)
                    .desired_width(f32::INFINITY)
                    .hint_text("C:\\Users\\...\\Programs\\Antigravity"),
            );
            if let Some(err) = &app.path_dialog_error {
                ui.add_space(6.0);
                ui.label(
                    egui::RichText::new(err)
                        .color(theme::palette(ui).bad)
                        .size(12.5),
                );
            }
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if widgets::primary(ui, "Add", !text.trim().is_empty()).clicked() {
                    submit = true;
                }
                if widgets::ghost(ui, "Cancel").clicked() {
                    keep_open = false;
                }
            });
        });

    if submit {
        let cleaned = crate::clean_input_path(&text);
        match crate::ops::resolve_manual_path(std::path::Path::new(&cleaned)) {
            Some(root) => {
                app.worker.send(Cmd::AddPath(root));
                app.path_dialog_error = None;
                keep_open = false;
            }
            None => {
                app.path_dialog_error =
                    Some("No Antigravity installation was found at this path.".into());
            }
        }
    }

    if keep_open {
        app.path_dialog = Some(text);
    } else {
        app.path_dialog_error = None;
    }
}

#[cfg(test)]
mod vpn_exclusion_tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn copies_the_running_service_path_without_a_vpn_warning() {
        let relay_exe = PathBuf::from("custom-install").join("relay");
        let mut facts = status::Facts {
            relay_running: true,
            relay_exe: relay_exe.display().to_string(),
            ..Default::default()
        };
        assert_eq!(vpn_exclusion_path(&facts).unwrap(), relay_exe);

        facts.relay_uses_vpn = true;
        assert_eq!(vpn_exclusion_path(&facts).unwrap(), relay_exe);

        facts.relay_running = false;
        assert_eq!(
            vpn_exclusion_path(&facts).unwrap(),
            std::env::current_exe().unwrap()
        );
    }

    #[test]
    fn uses_the_installed_service_path_before_the_first_report() {
        let facts = status::Facts {
            relay_running: true,
            ..Default::default()
        };
        assert_eq!(
            vpn_exclusion_path(&facts).unwrap(),
            crate::background::installed_exe()
        );
    }
}

#[cfg(test)]
mod panel_tests {
    use super::*;

    #[test]
    fn page_navigation_contains_only_current_pages() {
        assert_eq!(Page::ALL.len(), 4);
        assert_eq!(Page::Overview.label(), "Overview");
        assert_eq!(Page::Integration.label(), "Integration");
        assert_eq!(Page::Settings.label(), "Settings");
        assert_eq!(Page::Log.label(), "Log");
    }

    #[test]
    fn only_custom_proxy_setup_is_available() {
        let mut state = ViewState::default();
        state.begin_setup(Setup::OwnAddress);
        assert_eq!(state.page, Page::Settings);
        assert!(state.is_setting_up(Cap::OwnProxy));
        assert!(!state.is_setting_up(Cap::Dns));
        state.saving_proxy = Some(Cap::OwnProxy);
        state.proxy_saved(Cap::OwnProxy, Ok(()));
        assert_eq!(state.page, Page::Overview);
        assert_eq!(state.saving_proxy, None);
    }
}
