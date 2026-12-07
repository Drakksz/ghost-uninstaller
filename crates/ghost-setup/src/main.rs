#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui::{
    self, pos2, vec2, Align, Align2, Color32, ColorImage, CornerRadius, CursorIcon, FontData,
    FontDefinitions, FontFamily, FontId, Frame, Layout, Margin, Rect, RichText, Sense, Stroke,
    StrokeKind, TextureHandle, TextureOptions, Visuals,
};
use flate2::read::ZlibDecoder;
use ghost_core::installer;
use ghost_core::models::Language;
use ghost_core::system_tools;
use ghost_core::win32;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::Command;
use std::sync::{mpsc, Arc};

const WINDOW_TITLE: &str = "Ghost Uninstaller Setup";
const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
const GHOST_ICON_RGBA: &[u8] = include_bytes!("../../ghost-ui/assets/ghost_icon_64.rgba");
const LICENSE_TXT: &str = include_str!("../../../LICENSE");
const NOTICE_TXT: &str = include_str!("../../../NOTICE.md");
const README_TXT: &str = include_str!("../../../README.md");
const PAYLOAD_ZLIB: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/ghost_payload.zlib"));

const BG_VOID: Color32 = Color32::from_rgb(9, 9, 14);
const BG_SURFACE: Color32 = Color32::from_rgb(21, 21, 32);
const BG_ELEVATED: Color32 = Color32::from_rgb(29, 28, 43);
const BG_INPUT: Color32 = Color32::from_rgb(17, 17, 26);
const BG_HOVER: Color32 = Color32::from_rgb(43, 27, 46);
const BORDER_SUBTLE: Color32 = Color32::from_rgb(43, 37, 56);
const BORDER_WINE: Color32 = Color32::from_rgb(138, 30, 64);
const ACCENT_WINE: Color32 = Color32::from_rgb(164, 24, 58);
const ACCENT_WINE_BRIGHT: Color32 = Color32::from_rgb(205, 34, 76);
const ACCENT_WINE_SOFT: Color32 = Color32::from_rgb(244, 114, 148);
const TEXT_PRIMARY: Color32 = Color32::from_rgb(243, 241, 248);
const TEXT_SECONDARY: Color32 = Color32::from_rgb(168, 162, 188);
const TEXT_MUTED: Color32 = Color32::from_rgb(116, 110, 136);
const SUCCESS: Color32 = Color32::from_rgb(16, 185, 129);
const DANGER: Color32 = Color32::from_rgb(220, 30, 75);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    Configure,
    Installing,
    Finished,
    Error,
}

enum InstallMsg {
    Progress(f32, String),
    Done(PathBuf),
    Failed(String),
}

struct SetupApp {
    lang: Language,
    stage: Stage,
    install_dir: String,
    create_desktop_shortcut: bool,
    create_start_menu: bool,
    register_uninstall: bool,
    enable_context_menu: bool,
    launch_after: bool,
    progress: f32,
    status_line: String,
    error_text: String,
    installed_exe: Option<PathBuf>,
    win11_chrome_applied: bool,
    logo_tex: Option<TextureHandle>,
    opened_at: f64,
    tx: mpsc::Sender<InstallMsg>,
    rx: mpsc::Receiver<InstallMsg>,
}

impl SetupApp {
    fn new() -> Self {
        let (tx, rx) = mpsc::channel();
        let default_dir = installer::default_install_dir(false)
            .to_string_lossy()
            .to_string();
        Self {
            lang: Language::PtBr,
            stage: Stage::Configure,
            install_dir: default_dir,
            create_desktop_shortcut: true,
            create_start_menu: true,
            register_uninstall: true,
            enable_context_menu: false,
            launch_after: true,
            progress: 0.0,
            status_line: String::new(),
            error_text: String::new(),
            installed_exe: None,
            win11_chrome_applied: false,
            logo_tex: None,
            opened_at: 0.0,
            tx,
            rx,
        }
    }

    fn pick<'a>(&self, en: &'a str, pt: &'a str) -> &'a str {
        match self.lang {
            Language::En => en,
            Language::PtBr => pt,
        }
    }

    fn start_install(&mut self) {
        self.stage = Stage::Installing;
        self.progress = 0.05;
        self.status_line = self
            .pick("Preparing installation directory...", "Preparando pasta de instalação...")
            .to_string();

        let dir = PathBuf::from(self.install_dir.trim());
        let mk_desktop = self.create_desktop_shortcut;
        let mk_start = self.create_start_menu;
        let reg_app = self.register_uninstall;
        let ctx_menu = self.enable_context_menu;
        let is_pt = matches!(self.lang, Language::PtBr);
        let tx = self.tx.clone();

        std::thread::spawn(move || {
            let msg = |en: &str, pt: &str| if is_pt { pt.to_string() } else { en.to_string() };

            if PAYLOAD_ZLIB.is_empty() {
                let _ = tx.send(InstallMsg::Failed(msg(
                    "Setup binary was compiled without an embedded release payload.",
                    "Instalador compilado sem o payload release embutido.",
                )));
                return;
            }

            if let Err(e) = fs::create_dir_all(&dir) {
                let _ = tx.send(InstallMsg::Failed(format!(
                    "{}: {e}",
                    msg("Could not create installation folder", "Não foi possível criar a pasta")
                )));
                return;
            }

            let _ = tx.send(InstallMsg::Progress(
                0.20,
                msg("Extracting Ghost Uninstaller executable...", "Extraindo executável do Ghost Uninstaller..."),
            ));

            let mut decoder = ZlibDecoder::new(PAYLOAD_ZLIB);
            let mut exe_bytes = Vec::with_capacity(4 * 1024 * 1024);
            if let Err(e) = decoder.read_to_end(&mut exe_bytes) {
                let _ = tx.send(InstallMsg::Failed(format!("Decompression error: {e}")));
                return;
            }

            let exe_path = dir.join("ghost-uninstaller.exe");
            let write_res = File::create(&exe_path).and_then(|mut f| f.write_all(&exe_bytes));
            if let Err(e) = write_res {
                let _ = tx.send(InstallMsg::Failed(format!(
                    "{}: {e}",
                    msg(
                        "Failed writing ghost-uninstaller.exe (close any running instance first)",
                        "Falha ao gravar ghost-uninstaller.exe (feche o programa se estiver aberto)"
                    )
                )));
                return;
            }

            let _ = tx.send(InstallMsg::Progress(
                0.50,
                msg("Writing MIT license & legal notices...", "Gravando licença MIT e avisos legais..."),
            ));
            let _ = fs::write(dir.join("LICENSE"), LICENSE_TXT);
            let _ = fs::write(dir.join("NOTICE.md"), NOTICE_TXT);
            let _ = fs::write(dir.join("README.md"), README_TXT);

            if mk_desktop {
                let _ = tx.send(InstallMsg::Progress(
                    0.65,
                    msg("Creating Desktop shortcut...", "Criando atalho na Área de Trabalho..."),
                ));
                if let Ok(profile) = std::env::var("USERPROFILE") {
                    let lnk = PathBuf::from(profile).join(r"Desktop\Ghost Uninstaller.lnk");
                    let _ = installer::create_shortcut(
                        &lnk,
                        &exe_path,
                        &dir,
                        "Ghost Uninstaller — Obsidian Dark Windows Uninstaller",
                    );
                }
            }

            if mk_start {
                let _ = tx.send(InstallMsg::Progress(
                    0.78,
                    msg("Creating Start Menu shortcut...", "Criando atalho no Menu Iniciar..."),
                ));
                if let Ok(appdata) = std::env::var("APPDATA") {
                    let sm_dir = PathBuf::from(appdata).join(r"Microsoft\Windows\Start Menu\Programs\Ghost Uninstaller");
                    let _ = fs::create_dir_all(&sm_dir);
                    let lnk = sm_dir.join("Ghost Uninstaller.lnk");
                    let _ = installer::create_shortcut(
                        &lnk,
                        &exe_path,
                        &dir,
                        "Ghost Uninstaller — Obsidian Dark Windows Uninstaller",
                    );
                }
            }

            if reg_app {
                let _ = tx.send(InstallMsg::Progress(
                    0.88,
                    msg("Registering in Windows Installed Apps...", "Registrando nos Programas Instalados do Windows..."),
                ));
                let _ = installer::register_installed_app(&dir, &exe_path, APP_VERSION, false);
            }

            if ctx_menu {
                let _ = tx.send(InstallMsg::Progress(
                    0.95,
                    msg("Enabling Explorer context menu...", "Ativando menu de contexto do Explorer..."),
                ));
                let _ = system_tools::set_shell_context_menu(true, &exe_path.to_string_lossy());
            }

            let _ = tx.send(InstallMsg::Progress(
                1.0,
                msg("Installation complete!", "Instalação concluída!"),
            ));
            let _ = tx.send(InstallMsg::Done(exe_path));
        });
    }
}

impl eframe::App for SetupApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if !self.win11_chrome_applied {
            self.win11_chrome_applied = win32::apply_win11_chrome_by_title(WINDOW_TITLE);
        }
        if self.opened_at <= 0.0 {
            self.opened_at = ctx.input(|i| i.time);
        }
        if self.logo_tex.is_none() {
            let img = ColorImage::from_rgba_unmultiplied([64, 64], GHOST_ICON_RGBA);
            self.logo_tex = Some(ctx.load_texture("setup_ghost_logo", img, TextureOptions::LINEAR));
        }

        while let Ok(ev) = self.rx.try_recv() {
            match ev {
                InstallMsg::Progress(p, s) => {
                    self.progress = p;
                    self.status_line = s;
                }
                InstallMsg::Done(exe) => {
                    self.progress = 1.0;
                    self.installed_exe = Some(exe);
                    self.stage = Stage::Finished;
                }
                InstallMsg::Failed(err) => {
                    self.error_text = err;
                    self.stage = Stage::Error;
                }
            }
            ctx.request_repaint();
        }
        if self.stage == Stage::Installing {
            ctx.request_repaint_after(std::time::Duration::from_millis(40));
        }

        let raw_t = ((ctx.input(|i| i.time) - self.opened_at) / 0.22).clamp(0.0, 1.0) as f32;
        if raw_t < 1.0 {
            ctx.request_repaint();
        }
        let eased = 1.0 - (1.0 - raw_t).powi(3);

        egui::CentralPanel::default()
            .frame(Frame::new().fill(BG_VOID).inner_margin(Margin::same(18)))
            .show(ctx, |ui| {
                ui.multiply_opacity(0.35 + 0.65 * eased);

                // Wine-Red animated accent strip
                let (bar_rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 3.0), Sense::hover());
                let p = ui.painter();
                p.rect_filled(bar_rect, CornerRadius::same(2), Color32::from_rgba_unmultiplied(164, 24, 58, 38));
                let fill_w = bar_rect.width() * eased;
                p.rect_filled(
                    Rect::from_min_max(
                        pos2(bar_rect.center().x - fill_w * 0.5, bar_rect.top()),
                        pos2(bar_rect.center().x + fill_w * 0.5, bar_rect.bottom()),
                    ),
                    CornerRadius::same(2),
                    ACCENT_WINE_BRIGHT,
                );
                ui.add_space(12.0);

                // Header with logo + title + EN | PT-BR switcher
                ui.allocate_ui_with_layout(
                    vec2(ui.available_width(), 48.0),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                        if let Some(ref tex) = self.logo_tex {
                            ui.add(egui::Image::new(tex).fit_to_exact_size(vec2(44.0, 44.0)));
                        }
                        ui.add_space(8.0);
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new(format!("Ghost Uninstaller v{APP_VERSION}"))
                                    .size(18.0)
                                    .strong()
                                    .color(Color32::WHITE),
                            );
                            ui.label(
                                RichText::new(self.pick(
                                    "Windows 11 Obsidian Dark Installer • MIT Open Source",
                                    "Instalador Windows 11 Obsidian Dark • Código Aberto MIT",
                                ))
                                .size(11.5)
                                .color(ACCENT_WINE_SOFT),
                            );
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            paint_lang_switch(ui, &mut self.lang);
                        });
                    },
                );

                ui.add_space(12.0);

                match self.stage {
                    Stage::Configure => {
                        Frame::new()
                            .fill(BG_SURFACE)
                            .stroke(Stroke::new(1.0, BORDER_SUBTLE))
                            .corner_radius(CornerRadius::same(10))
                            .inner_margin(Margin::same(14))
                            .show(ui, |ui| {
                                ui.set_min_width(ui.available_width());
                                ui.label(
                                    RichText::new(self.pick("Destination Folder:", "Pasta de Instalação:"))
                                        .size(12.5)
                                        .strong()
                                        .color(TEXT_PRIMARY),
                                );
                                ui.add_space(4.0);
                                ui.allocate_ui_with_layout(
                                    vec2(ui.available_width(), 30.0),
                                    Layout::left_to_right(Align::Center),
                                    |ui| {
                                        let edit_w = (ui.available_width() - 96.0).max(200.0);
                                        ui.add(
                                            egui::TextEdit::singleline(&mut self.install_dir)
                                                .desired_width(edit_w)
                                                .min_size(vec2(edit_w, 30.0))
                                                .vertical_align(Align::Center),
                                        );
                                        if setup_btn(ui, self.pick("Browse...", "Procurar..."), false).clicked() {
                                            if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                                                self.install_dir = folder.to_string_lossy().to_string();
                                            }
                                        }
                                    },
                                );

                                ui.add_space(12.0);
                                ui.label(
                                    RichText::new(self.pick("Installation Options:", "Opções de Instalação:"))
                                        .size(12.5)
                                        .strong()
                                        .color(TEXT_PRIMARY),
                                );
                                ui.add_space(4.0);

                                let lang = self.lang;
                                let t = |en: &'static str, pt: &'static str| -> &'static str {
                                    match lang {
                                        Language::En => en,
                                        Language::PtBr => pt,
                                    }
                                };
                                setup_checkbox(
                                    ui,
                                    &mut self.create_desktop_shortcut,
                                    t("Create Desktop shortcut", "Criar atalho na Área de Trabalho"),
                                );
                                setup_checkbox(
                                    ui,
                                    &mut self.create_start_menu,
                                    t("Create Start Menu shortcut", "Criar atalho no Menu Iniciar"),
                                );
                                setup_checkbox(
                                    ui,
                                    &mut self.register_uninstall,
                                    t(
                                        "Register in Windows Installed Apps (clean uninstaller)",
                                        "Registrar em Programas Instalados do Windows",
                                    ),
                                );
                                setup_checkbox(
                                    ui,
                                    &mut self.enable_context_menu,
                                    t(
                                        "Add Explorer right-click menu (Force Scan / Shred / Trace)",
                                        "Adicionar menu de contexto no Explorer (Forçar / Triturar / Rastrear)",
                                    ),
                                );
                                setup_checkbox(
                                    ui,
                                    &mut self.launch_after,
                                    t(
                                        "Launch Ghost Uninstaller after installation",
                                        "Abrir Ghost Uninstaller ao finalizar",
                                    ),
                                );
                            });

                        ui.add_space(14.0);
                        ui.allocate_ui_with_layout(
                            vec2(ui.available_width(), 32.0),
                            Layout::left_to_right(Align::Center),
                            |ui| {
                                ui.label(
                                    RichText::new(self.pick(
                                        "Clean-room Rust • Zero telemetry • Auto-Updater built in",
                                        "Rust puro • Zero telemetria • Auto-Updater integrado",
                                    ))
                                    .size(11.0)
                                    .color(TEXT_MUTED),
                                );
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if setup_btn(ui, self.pick("Install", "Instalar"), true).clicked() {
                                        self.start_install();
                                    }
                                    if setup_btn(ui, self.pick("Cancel", "Cancelar"), false).clicked() {
                                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                                    }
                                });
                            },
                        );
                    }

                    Stage::Installing => {
                        Frame::new()
                            .fill(BG_SURFACE)
                            .stroke(Stroke::new(1.0, BORDER_WINE))
                            .corner_radius(CornerRadius::same(10))
                            .inner_margin(Margin::same(18))
                            .show(ui, |ui| {
                                ui.set_min_width(ui.available_width());
                                ui.allocate_ui_with_layout(
                                    vec2(ui.available_width(), 26.0),
                                    Layout::left_to_right(Align::Center),
                                    |ui| {
                                        ui.add(egui::Spinner::new().size(16.0).color(ACCENT_WINE_BRIGHT));
                                        ui.add_space(6.0);
                                        ui.label(
                                            RichText::new(self.pick(
                                                "Installing Ghost Uninstaller...",
                                                "Instalando Ghost Uninstaller...",
                                            ))
                                            .size(14.0)
                                            .strong()
                                            .color(Color32::WHITE),
                                        );
                                    },
                                );
                                ui.add_space(12.0);
                                ui.add(
                                    egui::ProgressBar::new(self.progress.clamp(0.0, 1.0))
                                        .desired_width(ui.available_width())
                                        .show_percentage(),
                                );
                                ui.add_space(8.0);
                                ui.label(RichText::new(&self.status_line).size(12.0).color(TEXT_SECONDARY));
                            });
                    }

                    Stage::Finished => {
                        Frame::new()
                            .fill(BG_SURFACE)
                            .stroke(Stroke::new(1.0, Color32::from_rgba_unmultiplied(16, 185, 129, 110)))
                            .corner_radius(CornerRadius::same(10))
                            .inner_margin(Margin::same(18))
                            .show(ui, |ui| {
                                ui.set_min_width(ui.available_width());
                                ui.label(
                                    RichText::new(self.pick(
                                        "Ghost Uninstaller is ready!",
                                        "Ghost Uninstaller instalado com sucesso!",
                                    ))
                                    .size(15.5)
                                    .strong()
                                    .color(SUCCESS),
                                );
                                ui.add_space(8.0);
                                ui.label(
                                    RichText::new(format!(
                                        "{} {}",
                                        self.pick("Installed to:", "Instalado em:"),
                                        self.install_dir
                                    ))
                                    .size(12.0)
                                    .color(TEXT_SECONDARY),
                                );
                                ui.add_space(6.0);
                                ui.label(
                                    RichText::new(self.pick(
                                        "Automatic GitHub updates (SHA-256 verified) are active out of the box.",
                                        "Atualizações automáticas via GitHub (verificadas por SHA-256) já estão ativas.",
                                    ))
                                    .size(11.5)
                                    .color(TEXT_MUTED),
                                );
                            });

                        ui.add_space(16.0);
                        ui.allocate_ui_with_layout(
                            vec2(ui.available_width(), 32.0),
                            Layout::left_to_right(Align::Center),
                            |ui| {
                                if setup_btn(ui, self.pick("Open Folder", "Abrir Pasta"), false).clicked() {
                                    system_tools::open_in_explorer(&self.install_dir, false);
                                }
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    let finish_lbl = if self.launch_after {
                                        self.pick("Launch & Finish", "Abrir e Concluir")
                                    } else {
                                        self.pick("Finish", "Concluir")
                                    };
                                    if setup_btn(ui, finish_lbl, true).clicked() {
                                        if self.launch_after {
                                            if let Some(ref exe) = self.installed_exe {
                                                let _ = Command::new(exe).spawn();
                                            }
                                        }
                                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                                    }
                                });
                            },
                        );
                    }

                    Stage::Error => {
                        Frame::new()
                            .fill(BG_SURFACE)
                            .stroke(Stroke::new(1.0, DANGER))
                            .corner_radius(CornerRadius::same(10))
                            .inner_margin(Margin::same(16))
                            .show(ui, |ui| {
                                ui.set_min_width(ui.available_width());
                                ui.label(
                                    RichText::new(self.pick("Installation Failed", "Falha na Instalação"))
                                        .size(14.5)
                                        .strong()
                                        .color(DANGER),
                                );
                                ui.add_space(6.0);
                                ui.label(RichText::new(&self.error_text).size(12.0).color(TEXT_PRIMARY));
                            });
                        ui.add_space(14.0);
                        ui.allocate_ui_with_layout(
                            vec2(ui.available_width(), 32.0),
                            Layout::right_to_left(Align::Center),
                            |ui| {
                                if setup_btn(ui, self.pick("Try Again", "Tentar Novamente"), true).clicked() {
                                    self.stage = Stage::Configure;
                                }
                                if setup_btn(ui, self.pick("Close", "Fechar"), false).clicked() {
                                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                                }
                            },
                        );
                    }
                }
            });
    }
}

fn setup_btn(ui: &mut egui::Ui, label: &str, primary: bool) -> egui::Response {
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), FontId::proportional(12.5), Color32::WHITE);
    let w = (galley.size().x + 26.0).max(84.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 30.0), Sense::click());
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let bg = if primary {
            if resp.hovered() { ACCENT_WINE_BRIGHT } else { ACCENT_WINE }
        } else if resp.hovered() {
            BG_HOVER
        } else {
            BG_ELEVATED
        };
        let border = if primary || resp.hovered() {
            ACCENT_WINE_BRIGHT
        } else {
            BORDER_SUBTLE
        };
        p.rect_filled(rect, CornerRadius::same(8), bg);
        p.rect_stroke(rect, CornerRadius::same(8), Stroke::new(1.0, border), StrokeKind::Inside);
        p.galley_with_override_text_color(
            pos2(rect.center().x - galley.size().x * 0.5, rect.center().y - galley.size().y * 0.5),
            galley,
            if primary || resp.hovered() { Color32::WHITE } else { TEXT_PRIMARY },
        );
    }
    resp
}

fn setup_checkbox(ui: &mut egui::Ui, checked: &mut bool, label: &str) {
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), FontId::proportional(12.5), TEXT_PRIMARY);
    let (rect, resp) = ui.allocate_exact_size(vec2(17.0 + 8.0 + galley.size().x + 4.0, 26.0), Sense::click());
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    if resp.clicked() {
        *checked = !*checked;
    }
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let box_rect = Rect::from_min_size(pos2(rect.left(), rect.center().y - 8.5), vec2(17.0, 17.0));
        let fill = if *checked { ACCENT_WINE } else { BG_INPUT };
        let stroke = if *checked || resp.hovered() { ACCENT_WINE_BRIGHT } else { BORDER_SUBTLE };
        p.rect_filled(box_rect, CornerRadius::same(4), fill);
        p.rect_stroke(box_rect, CornerRadius::same(4), Stroke::new(1.0, stroke), StrokeKind::Inside);
        if *checked {
            let c = box_rect.center();
            p.line_segment(
                [pos2(c.x - 4.0, c.y + 0.3), pos2(c.x - 1.0, c.y + 3.5)],
                Stroke::new(2.0, Color32::WHITE),
            );
            p.line_segment(
                [pos2(c.x - 1.0, c.y + 3.5), pos2(c.x + 4.5, c.y - 3.2)],
                Stroke::new(2.0, Color32::WHITE),
            );
        }
        p.galley_with_override_text_color(
            pos2(box_rect.right() + 8.0, rect.center().y - galley.size().y * 0.5),
            galley,
            TEXT_PRIMARY,
        );
    }
}

fn paint_lang_switch(ui: &mut egui::Ui, lang: &mut Language) {
    let (rect, resp) = ui.allocate_exact_size(vec2(96.0, 26.0), Sense::click());
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    if resp.clicked() {
        *lang = match *lang {
            Language::En => Language::PtBr,
            Language::PtBr => Language::En,
        };
    }
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        p.rect_filled(rect, CornerRadius::same(8), BG_ELEVATED);
        p.rect_stroke(rect, CornerRadius::same(8), Stroke::new(1.0, BORDER_SUBTLE), StrokeKind::Inside);
        let mid = rect.left() + 42.0;
        let en_rect = Rect::from_min_max(pos2(rect.left() + 2.0, rect.top() + 2.0), pos2(mid, rect.bottom() - 2.0));
        let pt_rect = Rect::from_min_max(pos2(mid + 2.0, rect.top() + 2.0), pos2(rect.right() - 2.0, rect.bottom() - 2.0));
        let active_r = if *lang == Language::En { en_rect } else { pt_rect };
        p.rect_filled(active_r, CornerRadius::same(6), ACCENT_WINE);
        p.text(
            en_rect.center(),
            Align2::CENTER_CENTER,
            "EN",
            FontId::proportional(11.0),
            if *lang == Language::En { Color32::WHITE } else { TEXT_SECONDARY },
        );
        p.text(
            pt_rect.center(),
            Align2::CENTER_CENTER,
            "PT-BR",
            FontId::proportional(11.0),
            if *lang == Language::PtBr { Color32::WHITE } else { TEXT_SECONDARY },
        );
    }
}

fn install_fonts_and_theme(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    if let Ok(bytes) = fs::read(r"C:\Windows\Fonts\segoeui.ttf") {
        fonts.font_data.insert("segoe_ui".into(), Arc::new(FontData::from_owned(bytes)));
        if let Some(prop) = fonts.families.get_mut(&FontFamily::Proportional) {
            prop.insert(0, "segoe_ui".into());
        }
    }
    ctx.set_fonts(fonts);

    let mut visuals = Visuals::dark();
    visuals.override_text_color = Some(TEXT_PRIMARY);
    visuals.panel_fill = BG_VOID;
    visuals.window_fill = BG_SURFACE;
    visuals.extreme_bg_color = BG_INPUT;
    visuals.selection.bg_fill = Color32::from_rgb(56, 20, 36);
    visuals.selection.stroke = Stroke::new(1.0, ACCENT_WINE_BRIGHT);
    ctx.set_visuals(visuals);
}

fn main() -> eframe::Result<()> {
    let icon = egui::IconData {
        rgba: GHOST_ICON_RGBA.to_vec(),
        width: 64,
        height: 64,
    };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(WINDOW_TITLE)
            .with_inner_size([540.0, 415.0])
            .with_resizable(false)
            .with_maximize_button(false)
            .with_icon(Arc::new(icon)),
        ..Default::default()
    };
    eframe::run_native(
        WINDOW_TITLE,
        options,
        Box::new(|cc| {
            install_fonts_and_theme(&cc.egui_ctx);
            Ok(Box::new(SetupApp::new()))
        }),
    )
}
