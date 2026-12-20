use crate::i18n::Tr;
use crate::icons::{self, IconKind};
use crate::theme::{self, palette};
use crate::views;
use chrono::Utc;
use eframe::egui::{
    self, pos2, vec2, Align, Align2, Color32, ColorImage, CornerRadius, CursorIcon, Frame, Layout,
    Margin, Rect, RichText, Sense, Stroke, StrokeKind, TextureHandle, TextureOptions,
};
use ghost_core::autorun;
use ghost_core::extensions;
use ghost_core::installer;
use ghost_core::junk;
use ghost_core::leftovers;
use ghost_core::models::*;
use ghost_core::programs;
use ghost_core::shredder;
use ghost_core::store::AppDataStore;
use ghost_core::system_tools;
use ghost_core::tracer;
use ghost_core::tracks;
use ghost_core::updater::{self, ReleaseInfo, UpdateCheckOutcome};
use ghost_core::win32;
use ghost_core::winapps;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveTab {
    Programs,
    WinApps,
    Extensions,
    Traced,
    Autorun,
    Junk,
    Tracks,
    Evidence,
    Shredder,
    Tools,
    Backups,
    Settings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProgramSortColumn {
    Name,
    Publisher,
    Version,
    Size,
    InstallDate,
    Category,
    Arch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SizeFilter {
    Any,
    Over10Mb,
    Over100Mb,
    Over500Mb,
    Over1Gb,
    Unknown,
}

impl SizeFilter {
    pub fn label(&self, tr: Tr) -> &'static str {
        match self {
            SizeFilter::Any => tr.size_any(),
            SizeFilter::Over10Mb => tr.size_over_10mb(),
            SizeFilter::Over100Mb => tr.size_over_100mb(),
            SizeFilter::Over500Mb => tr.size_over_500mb(),
            SizeFilter::Over1Gb => tr.size_over_1gb(),
            SizeFilter::Unknown => tr.size_unknown(),
        }
    }

    pub fn matches_kb(&self, kb: u64) -> bool {
        match self {
            SizeFilter::Any => true,
            SizeFilter::Over10Mb => kb >= 10 * 1024,
            SizeFilter::Over100Mb => kb >= 100 * 1024,
            SizeFilter::Over500Mb => kb >= 500 * 1024,
            SizeFilter::Over1Gb => kb >= 1024 * 1024,
            SizeFilter::Unknown => kb == 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeftoverFilterTab {
    All,
    Registry,
    Files,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutorunSubTab {
    Startup,
    ScheduledTasks,
}

impl ActiveTab {
    pub fn title_and_subtitle(&self, tr: Tr) -> (&'static str, &'static str) {
        match self {
            ActiveTab::Programs => (tr.title_programs(), tr.sub_programs()),
            ActiveTab::WinApps => (tr.title_winapps(), tr.sub_winapps()),
            ActiveTab::Extensions => (tr.title_extensions(), tr.sub_extensions()),
            ActiveTab::Traced => (tr.title_traced(), tr.sub_traced()),
            ActiveTab::Autorun => (tr.title_autorun(), tr.sub_autorun()),
            ActiveTab::Junk => (tr.title_junk(), tr.sub_junk()),
            ActiveTab::Tracks => (tr.title_tracks(), tr.sub_tracks()),
            ActiveTab::Evidence => (tr.title_evidence(), tr.sub_evidence()),
            ActiveTab::Shredder => (tr.title_shredder(), tr.sub_shredder()),
            ActiveTab::Tools => (tr.title_tools(), tr.sub_tools()),
            ActiveTab::Backups => (tr.title_backups(), tr.sub_backups()),
            ActiveTab::Settings => (tr.title_settings(), tr.sub_settings()),
        }
    }
}

pub type ExtractedIconBatch = Vec<(String, Option<(u32, u32, Vec<u8>)>)>;

pub enum BgEvent {
    Status(String),
    ProgramsLoaded(Vec<InstalledProgram>),
    ProgramIconBatch(ExtractedIconBatch),
    WinAppsLoaded(Vec<WindowsAppPackage>),
    ExtensionsLoaded(Vec<BrowserExtension>),
    AutorunsLoaded(Vec<AutorunEntry>),
    ScheduledTasksLoaded(Vec<ScheduledTaskEntry>),
    JunkLoaded(JunkScanReport),
    TracksScanned(Vec<TrackCleanerItem>),
    LeftoversLoaded {
        scan_id: u64,
        items: Vec<LeftoverItem>,
    },
    UninstallerFinished {
        program: Box<InstalledProgram>,
        message: String,
    },
    TraceFinished(Result<TraceLog, String>),
    Progress(String, f32),
    OperationDone(String, OperationResult),
    LeftoversDeleted {
        delete_id: u64,
        result: OperationResult,
        remaining: Vec<LeftoverItem>,
    },
    SimpleToast(String),
    BrokenEntriesCleaned {
        removed: usize,
        failed: usize,
        message: String,
    },
    BatchUninstallDone {
        summary: String,
        leftovers: Vec<LeftoverItem>,
        count: usize,
    },
    UpdateChecked {
        silent: bool,
        result: Result<UpdateCheckOutcome, String>,
    },
    UpdateDownloadProgress(u64, u64),
    UpdateApplied(Result<(), String>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WizardPhase {
    Confirm,
    RunningUninstaller,
    ChooseScanMode,
}

pub struct UninstallWizardState {
    pub program: InstalledProgram,
    pub phase: WizardPhase,
    pub silent: bool,
    pub create_registry_backup: bool,
    pub create_restore_point: bool,
    pub scan_mode: ScanMode,
    pub opened_at: f64,
    pub uninstaller_result_msg: String,
}

pub struct LeftoverModalState {
    pub open: bool,
    pub opened_at: f64,
    pub program_name: String,
    pub publisher: String,
    pub install_location: String,
    pub registry_key_path: String,
    pub uninstall_string: String,
    pub scan_mode: ScanMode,
    pub send_to_recycle_bin: bool,
    pub preloaded_trace: bool,
    pub scanning: bool,
    pub deleting: bool,
    pub error_banner: Option<String>,
    pub items: Vec<LeftoverItem>,
    pub filter_text: String,
    pub kind_tab: LeftoverFilterTab,
}

impl Default for LeftoverModalState {
    fn default() -> Self {
        Self {
            open: false,
            opened_at: 0.0,
            program_name: String::new(),
            publisher: String::new(),
            install_location: String::new(),
            registry_key_path: String::new(),
            uninstall_string: String::new(),
            scan_mode: ScanMode::Moderate,
            send_to_recycle_bin: true,
            preloaded_trace: false,
            scanning: false,
            deleting: false,
            error_banner: None,
            items: Vec::new(),
            filter_text: String::new(),
            kind_tab: LeftoverFilterTab::All,
        }
    }
}

#[derive(Default)]
pub struct HunterState {
    pub active: bool,
    pub aiming: bool,
    pub locked_target: Option<HunterTargetInfo>,
}

pub struct GhostApp {
    pub store: AppDataStore,
    pub settings: AppSettings,
    pub is_admin: bool,
    pub tab: ActiveTab,
    pub busy: bool,
    pub status_text: String,
    pub alert_banner: Option<(String, bool)>,
    pub progress_pct: Option<f32>,
    pub win11_chrome_applied: bool,
    pub brand_icon_tex: Option<TextureHandle>,
    pub workspace_rect: Rect,

    // Channel for background tasks
    pub tx: mpsc::Sender<BgEvent>,
    pub rx: mpsc::Receiver<BgEvent>,

    // Module datasets
    pub programs: Vec<InstalledProgram>,
    pub program_icons: HashMap<String, Option<TextureHandle>>,
    pub program_search: String,
    pub program_category: String,
    pub program_size_filter: SizeFilter,
    pub program_arch_filter: String,
    pub program_sort_col: ProgramSortColumn,
    pub program_sort_asc: bool,
    pub program_grid_mode: bool,
    pub show_system_comp: bool,
    pub show_updates: bool,
    pub selected_program_idx: Option<usize>,
    pub program_last_click_vis: Option<usize>,
    pub forced_panel_open: bool,
    pub forced_name: String,
    pub forced_path: String,

    pub win_apps: Vec<WindowsAppPackage>,
    pub win_apps_loaded: bool,
    pub win_app_search: String,
    pub win_app_frameworks: bool,
    pub win_app_non_removable: bool,
    pub win_app_delete_data: bool,
    pub selected_winapp_idx: Option<usize>,

    pub extensions: Vec<BrowserExtension>,
    pub extensions_loaded: bool,
    pub ext_search: String,
    pub selected_ext_idx: Option<usize>,

    pub traces: Vec<TraceLog>,
    pub selected_trace_idx: Option<usize>,
    pub active_trace: Option<tracer::ActiveTraceSession>,
    pub manual_trace_name: String,

    pub autoruns: Vec<AutorunEntry>,
    pub autoruns_loaded: bool,
    pub autorun_search: String,
    pub selected_autorun_idx: Option<usize>,
    pub autorun_sub_tab: AutorunSubTab,
    pub scheduled_tasks: Vec<ScheduledTaskEntry>,
    pub scheduled_tasks_loaded: bool,
    pub task_search: String,
    pub selected_task_idx: Option<usize>,
    pub add_autorun_open: bool,
    pub add_autorun_opened_at: f64,
    pub add_autorun_name: String,
    pub add_autorun_exe: String,
    pub add_autorun_args: String,
    pub add_autorun_all_users: bool,

    pub junk_items: Vec<JunkFileItem>,
    pub junk_categories: Vec<JunkCategorySummary>,
    pub junk_category_filter: Option<String>,
    pub junk_loaded: bool,
    pub junk_permanent_delete: bool,
    pub junk_empty_recycle_bin: bool,
    pub junk_patterns_input: String,

    pub track_items: Vec<TrackCleanerItem>,
    pub tracks_category_filter: Option<TrackCategory>,
    pub tracks_close_browsers: bool,

    pub groups_modal_open: bool,
    pub groups_modal_opened_at: f64,
    pub new_group_input: String,

    pub drives: Vec<(String, u64, u64)>,
    pub selected_drive_idx: usize,
    pub evidence_max_mb: String,
    pub evidence_use_random: bool,
    pub evidence_running: bool,
    pub evidence_status: String,
    pub evidence_progress: f32,
    pub evidence_cancel: Arc<AtomicBool>,

    pub shred_queue: Vec<PathBuf>,
    pub shred_algo: ShredAlgorithm,
    pub shred_running: bool,
    pub shred_cancel: Arc<AtomicBool>,

    pub windows_tools: Vec<WindowsToolItem>,
    pub tools_category_filter: String,
    pub backups: Vec<BackupRecord>,
    pub history: Vec<UninstallHistoryEntry>,
    pub selected_backup_idx: Option<usize>,

    pub uninstall_wizard: Option<UninstallWizardState>,
    pub leftover_modal: LeftoverModalState,
    pub leftover_scan_seq: u64,
    pub leftover_delete_seq: u64,
    pub properties_program: Option<InstalledProgram>,
    pub properties_opened_at: f64,
    pub properties_note_buf: String,
    pub exclusions_reg_input: String,
    pub hunter: HunterState,
    pub confirm_dialog: Option<ConfirmAction>,
    pub confirm_opened_at: f64,
    pub confirm_was_open: bool,
    pub confirm_last_disc: Option<std::mem::Discriminant<ConfirmAction>>,

    // Native GitHub Auto-Updater state
    pub update_checking: bool,
    pub update_downloading: bool,
    pub update_download_pct: f32,
    pub update_status_text: String,
    pub available_update: Option<ReleaseInfo>,
    pub update_modal_open: bool,
    pub update_modal_opened_at: f64,

    pub startup_args_handled: bool,
    pub startup_args: Vec<String>,
}

pub enum ConfirmAction {
    BatchUninstall { programs: Vec<InstalledProgram> },
    RemoveBrokenEntry { program: InstalledProgram },
    CleanAllBrokenEntries { programs: Vec<InstalledProgram> },
    RemoveWinApp { app: WindowsAppPackage, delete_data: bool },
    BatchRemoveWinApps { apps: Vec<WindowsAppPackage>, delete_data: bool },
    RemoveExtension { ext: BrowserExtension },
    DeleteAutorun { entry: AutorunEntry },
    DeleteScheduledTask { task: ScheduledTaskEntry },
    CleanJunk,
    CleanTracks,
    DeleteLeftovers,
    StartEvidenceWipe,
    ExecuteShred,
    UninstallSelf,
}

impl GhostApp {
    pub fn tr(&self) -> Tr {
        Tr::new(self.settings.language)
    }

    pub fn new(startup_args: Vec<String>) -> Self {
        updater::cleanup_stale_update_file();
        let store = AppDataStore::new(None);
        let settings = store.load_settings();
        let tr = Tr::new(settings.language);
        let (tx, rx) = mpsc::channel();
        let is_admin = win32::is_administrator();
        let traces = store.load_all_traces();
        let backups = store.load_backups();
        let history = store.load_history();
        let junk_patterns_input = settings.custom_junk_patterns.join(", ");

        let mut app = Self {
            show_system_comp: settings.show_system_components,
            show_updates: settings.show_system_updates,
            store,
            settings,
            is_admin,
            tab: ActiveTab::Programs,
            busy: false,
            status_text: tr.status_ready().into(),
            alert_banner: None,
            progress_pct: None,
            win11_chrome_applied: false,
            brand_icon_tex: None,
            workspace_rect: Rect::NOTHING,
            tx,
            rx,
            programs: Vec::new(),
            program_icons: HashMap::new(),
            program_search: String::new(),
            program_category: "All Categories".into(),
            program_size_filter: SizeFilter::Any,
            program_arch_filter: "All Arch".into(),
            program_sort_col: ProgramSortColumn::Name,
            program_sort_asc: true,
            program_grid_mode: false,
            selected_program_idx: None,
            program_last_click_vis: None,
            forced_panel_open: false,
            forced_name: String::new(),
            forced_path: String::new(),
            win_apps: Vec::new(),
            win_apps_loaded: false,
            win_app_search: String::new(),
            win_app_frameworks: false,
            win_app_non_removable: false,
            win_app_delete_data: true,
            selected_winapp_idx: None,
            extensions: Vec::new(),
            extensions_loaded: false,
            ext_search: String::new(),
            selected_ext_idx: None,
            traces,
            selected_trace_idx: None,
            active_trace: None,
            manual_trace_name: String::new(),
            autoruns: Vec::new(),
            autoruns_loaded: false,
            autorun_search: String::new(),
            selected_autorun_idx: None,
            autorun_sub_tab: AutorunSubTab::Startup,
            scheduled_tasks: Vec::new(),
            scheduled_tasks_loaded: false,
            task_search: String::new(),
            selected_task_idx: None,
            add_autorun_open: false,
            add_autorun_opened_at: 0.0,
            add_autorun_name: String::new(),
            add_autorun_exe: String::new(),
            add_autorun_args: String::new(),
            add_autorun_all_users: false,
            junk_items: Vec::new(),
            junk_categories: Vec::new(),
            junk_category_filter: None,
            junk_loaded: false,
            junk_permanent_delete: true,
            junk_empty_recycle_bin: false,
            junk_patterns_input,
            track_items: tracks::build_tracks_catalog(),
            tracks_category_filter: None,
            tracks_close_browsers: false,
            groups_modal_open: false,
            groups_modal_opened_at: 0.0,
            new_group_input: String::new(),
            drives: win32::list_available_drives(),
            selected_drive_idx: 0,
            evidence_max_mb: "256".into(),
            evidence_use_random: false,
            evidence_running: false,
            evidence_status: tr.evidence_idle().into(),
            evidence_progress: 0.0,
            evidence_cancel: Arc::new(AtomicBool::new(false)),
            shred_queue: Vec::new(),
            shred_algo: ShredAlgorithm::DoD3Pass,
            shred_running: false,
            shred_cancel: Arc::new(AtomicBool::new(false)),
            windows_tools: system_tools::windows_tools_catalog(),
            tools_category_filter: "All".into(),
            backups,
            history,
            selected_backup_idx: None,
            uninstall_wizard: None,
            leftover_modal: LeftoverModalState::default(),
            leftover_scan_seq: 0,
            leftover_delete_seq: 0,
            properties_program: None,
            properties_opened_at: 0.0,
            properties_note_buf: String::new(),
            exclusions_reg_input: String::new(),
            hunter: HunterState::default(),
            confirm_dialog: None,
            confirm_opened_at: 0.0,
            confirm_was_open: false,
            confirm_last_disc: None,
            update_checking: false,
            update_downloading: false,
            update_download_pct: 0.0,
            update_status_text: tr.updates_up_to_date(updater::CURRENT_VERSION),
            available_update: None,
            update_modal_open: false,
            update_modal_opened_at: 0.0,
            startup_args_handled: false,
            startup_args,
        };

        app.spawn_load_programs();
        if app.settings.auto_check_updates {
            app.spawn_check_updates(true);
        }
        app
    }

    /// Fully isolated constructor for headless `egui::Context` tests:
    /// spawns NO background threads, performs NO network requests, and reads NO host registry/files.
    #[cfg(test)]
    pub fn new_for_headless_test(store_dir: PathBuf) -> Self {
        let store = AppDataStore::new(Some(store_dir));
        let settings = AppSettings::default();
        let tr = Tr::new(settings.language);
        let (tx, rx) = mpsc::channel();
        let junk_patterns_input = settings.custom_junk_patterns.join(", ");

        Self {
            show_system_comp: settings.show_system_components,
            show_updates: settings.show_system_updates,
            store,
            settings,
            is_admin: false,
            tab: ActiveTab::Programs,
            busy: false,
            status_text: tr.status_ready().into(),
            alert_banner: None,
            progress_pct: None,
            win11_chrome_applied: true,
            brand_icon_tex: None,
            workspace_rect: Rect::NOTHING,
            tx,
            rx,
            programs: Vec::new(),
            program_icons: HashMap::new(),
            program_search: String::new(),
            program_category: "All Categories".into(),
            program_size_filter: SizeFilter::Any,
            program_arch_filter: "All Arch".into(),
            program_sort_col: ProgramSortColumn::Name,
            program_sort_asc: true,
            program_grid_mode: false,
            selected_program_idx: None,
            program_last_click_vis: None,
            forced_panel_open: false,
            forced_name: String::new(),
            forced_path: String::new(),
            win_apps: Vec::new(),
            win_apps_loaded: false,
            win_app_search: String::new(),
            win_app_frameworks: false,
            win_app_non_removable: false,
            win_app_delete_data: true,
            selected_winapp_idx: None,
            extensions: Vec::new(),
            extensions_loaded: false,
            ext_search: String::new(),
            selected_ext_idx: None,
            traces: Vec::new(),
            selected_trace_idx: None,
            active_trace: None,
            manual_trace_name: String::new(),
            autoruns: Vec::new(),
            autoruns_loaded: false,
            autorun_search: String::new(),
            selected_autorun_idx: None,
            autorun_sub_tab: AutorunSubTab::Startup,
            scheduled_tasks: Vec::new(),
            scheduled_tasks_loaded: false,
            task_search: String::new(),
            selected_task_idx: None,
            add_autorun_open: false,
            add_autorun_opened_at: 0.0,
            add_autorun_name: String::new(),
            add_autorun_exe: String::new(),
            add_autorun_args: String::new(),
            add_autorun_all_users: false,
            junk_items: Vec::new(),
            junk_categories: Vec::new(),
            junk_category_filter: None,
            junk_loaded: false,
            junk_permanent_delete: true,
            junk_empty_recycle_bin: false,
            junk_patterns_input,
            track_items: Vec::new(),
            tracks_category_filter: None,
            tracks_close_browsers: false,
            groups_modal_open: false,
            groups_modal_opened_at: 0.0,
            new_group_input: String::new(),
            drives: Vec::new(),
            selected_drive_idx: 0,
            evidence_max_mb: "256".into(),
            evidence_use_random: false,
            evidence_running: false,
            evidence_status: tr.evidence_idle().into(),
            evidence_progress: 0.0,
            evidence_cancel: Arc::new(AtomicBool::new(false)),
            shred_queue: Vec::new(),
            shred_algo: ShredAlgorithm::DoD3Pass,
            shred_running: false,
            shred_cancel: Arc::new(AtomicBool::new(false)),
            windows_tools: Vec::new(),
            tools_category_filter: "All".into(),
            backups: Vec::new(),
            history: Vec::new(),
            selected_backup_idx: None,
            uninstall_wizard: None,
            leftover_modal: LeftoverModalState::default(),
            leftover_scan_seq: 0,
            leftover_delete_seq: 0,
            properties_program: None,
            properties_opened_at: 0.0,
            properties_note_buf: String::new(),
            exclusions_reg_input: String::new(),
            hunter: HunterState::default(),
            confirm_dialog: None,
            confirm_opened_at: 0.0,
            confirm_was_open: false,
            confirm_last_disc: None,
            update_checking: false,
            update_downloading: false,
            update_download_pct: 0.0,
            update_status_text: tr.updates_up_to_date(updater::CURRENT_VERSION),
            available_update: None,
            update_modal_open: false,
            update_modal_opened_at: 0.0,
            startup_args_handled: true,
            startup_args: Vec::new(),
        }
    }

    #[cfg(test)]
    pub(crate) fn update_headless(&mut self, ctx: &egui::Context) {
        self.render_frame(ctx);
    }

    pub fn spawn_check_updates(&mut self, silent: bool) {
        if self.update_checking || self.update_downloading {
            return;
        }
        self.update_checking = true;
        self.update_status_text = self.tr().updates_checking().into();
        if !silent {
            self.status_text = self.tr().updates_checking().into();
        }
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let result = updater::check_latest_release();
            let _ = tx.send(BgEvent::UpdateChecked { silent, result });
        });
    }

    pub fn spawn_download_and_apply_update(&mut self) {
        let Some(release) = self.available_update.clone() else {
            return;
        };
        if self.update_downloading {
            return;
        }
        self.update_downloading = true;
        self.update_download_pct = 0.0;
        self.status_text = self.tr().updates_downloading(0.0);
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let mut last_pct_step: u32 = 0;
            let res = updater::download_and_apply_update(&release, |done, total| {
                let pct_step = done
                    .saturating_mul(100)
                    .checked_div(total)
                    .map_or(0, |p| p.min(100) as u32);
                if pct_step != last_pct_step || done == total {
                    last_pct_step = pct_step;
                    let _ = tx.send(BgEvent::UpdateDownloadProgress(done, total));
                }
            });
            let _ = tx.send(BgEvent::UpdateApplied(res.map(|_| ())));
        });
    }

    pub fn refresh_active_tab(&mut self) {
        match self.tab {
            ActiveTab::Programs => self.spawn_load_programs(),
            ActiveTab::WinApps => self.spawn_load_winapps(),
            ActiveTab::Extensions => self.spawn_load_extensions(),
            ActiveTab::Traced => self.traces = self.store.load_all_traces(),
            ActiveTab::Autorun => match self.autorun_sub_tab {
                AutorunSubTab::Startup => self.spawn_load_autoruns(),
                AutorunSubTab::ScheduledTasks => self.spawn_load_scheduled_tasks(),
            },
            ActiveTab::Evidence => self.drives = win32::list_available_drives(),
            ActiveTab::Backups => {
                self.backups = self.store.load_backups();
                self.history = self.store.load_history();
            }
            _ => {}
        }
    }

    pub fn spawn_load_programs(&mut self) {
        self.busy = true;
        self.status_text = self.tr().status_scanning_programs().into();
        let tx = self.tx.clone();
        let store = self.store.clone();
        let sys = self.show_system_comp;
        let upd = self.show_updates;
        std::thread::spawn(move || {
            let list = programs::get_installed_programs(&store, sys, upd);
            let icon_jobs: Vec<(String, String, String, String, String)> = list
                .iter()
                .map(|p| {
                    (
                        p.registry_key_path.clone(),
                        p.display_name.clone(),
                        p.display_icon.clone(),
                        p.install_location.clone(),
                        p.uninstall_string.clone(),
                    )
                })
                .collect();
            let _ = tx.send(BgEvent::ProgramsLoaded(list));

            let shortcut_index = win32::build_start_menu_shortcut_index();
            let mut batch = Vec::with_capacity(20);
            for (key, name, icon, loc, uninst) in icon_jobs {
                let extracted =
                    win32::extract_program_icon_for_app(&name, &icon, &loc, &uninst, Some(&shortcut_index));
                batch.push((key, extracted));
                if batch.len() >= 20 {
                    let _ = tx.send(BgEvent::ProgramIconBatch(std::mem::take(&mut batch)));
                }
            }
            if !batch.is_empty() {
                let _ = tx.send(BgEvent::ProgramIconBatch(batch));
            }
        });
    }

    pub fn spawn_load_winapps(&mut self) {
        self.busy = true;
        self.status_text = self.tr().status_scanning_winapps().into();
        let tx = self.tx.clone();
        let fw = self.win_app_frameworks;
        let nr = self.win_app_non_removable;
        std::thread::spawn(move || {
            let apps = winapps::get_windows_apps(fw, nr);
            let _ = tx.send(BgEvent::WinAppsLoaded(apps));
        });
    }

    pub fn spawn_load_extensions(&mut self) {
        self.busy = true;
        self.status_text = self.tr().status_scanning_extensions().into();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let exts = extensions::scan_all_extensions();
            let _ = tx.send(BgEvent::ExtensionsLoaded(exts));
        });
    }

    pub fn spawn_load_autoruns(&mut self) {
        self.busy = true;
        self.status_text = self.tr().status_scanning_autoruns().into();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let entries = autorun::get_autorun_entries();
            let _ = tx.send(BgEvent::AutorunsLoaded(entries));
        });
    }

    pub fn spawn_load_scheduled_tasks(&mut self) {
        self.busy = true;
        self.status_text = self.tr().status_scanning_tasks().into();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let tasks = autorun::get_scheduled_tasks();
            let _ = tx.send(BgEvent::ScheduledTasksLoaded(tasks));
        });
    }

    pub fn start_manual_trace(&mut self) {
        if self.active_trace.is_some() {
            return;
        }
        let name = if self.manual_trace_name.trim().is_empty() {
            format!("Manual Trace {}", chrono::Local::now().format("%Y-%m-%d %H:%M"))
        } else {
            self.manual_trace_name.trim().to_string()
        };
        let session = tracer::begin_trace(&name, "Manual Session", None);
        self.status_text = self.tr().status_tracing_installer(&name);
        self.active_trace = Some(session);
    }

    pub fn stop_and_save_manual_trace(&mut self) {
        let Some(session) = self.active_trace.take() else {
            return;
        };
        let tr = self.tr();
        match tracer::finalize_trace(&self.store, session) {
            Ok(log) => {
                self.status_text = tr.status_trace_saved(&log.program_name, log.total_artifacts());
                self.traces = self.store.load_all_traces();
                self.manual_trace_name.clear();
            }
            Err(err) => {
                self.status_text = format!("Trace error: {err}");
            }
        }
    }

    pub fn cancel_manual_trace(&mut self) {
        self.active_trace = None;
        self.status_text = self.tr().status_trace_canceled().into();
    }

    pub fn assign_program_group(&mut self, program_name: String, group: Option<String>) {
        let tr = self.tr();
        match group {
            Some(g) => {
                let trimmed = g.trim().to_string();
                if trimmed.is_empty() {
                    return;
                }
                self.settings.custom_program_groups.insert(program_name.clone(), trimmed.clone());
                for p in &mut self.programs {
                    if p.display_name == program_name {
                        p.category = trimmed.clone();
                    }
                }
                self.status_text = tr.status_group_assigned(&program_name, &trimmed);
            }
            None => {
                self.settings.custom_program_groups.remove(&program_name);
                for p in &mut self.programs {
                    if p.display_name == program_name {
                        p.category = programs::classify_program(&p.display_name, &p.publisher, &p.install_location);
                    }
                }
                self.status_text = tr.status_group_assigned(&program_name, tr.ctx_group_auto());
            }
        }
        let _ = self.store.save_settings(&self.settings);
    }

    pub fn set_program_hidden(&mut self, program_name: String, hidden: bool) {
        let tr = self.tr();
        if hidden {
            if !self.settings.hidden_programs.iter().any(|h| h.eq_ignore_ascii_case(&program_name)) {
                self.settings.hidden_programs.push(program_name.clone());
            }
        } else {
            self.settings.hidden_programs.retain(|h| !h.eq_ignore_ascii_case(&program_name));
        }
        let _ = self.store.save_settings(&self.settings);
        self.status_text = tr.status_program_hidden(&program_name, hidden);
    }

    pub fn is_program_hidden(&self, program_name: &str) -> bool {
        self.settings
            .hidden_programs
            .iter()
            .any(|h| h.eq_ignore_ascii_case(program_name))
    }

    pub fn spawn_reset_winapp(&mut self, app: WindowsAppPackage) {
        self.busy = true;
        self.status_text = self.tr().status_resetting_winapp(&app.name);
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let (_, msg) = winapps::reset_windows_app(&app);
            let _ = tx.send(BgEvent::SimpleToast(msg));
        });
    }

    /// Returns `true` while a non-interruptible modal operation (leftover deletion, update
    /// download, running native uninstaller, or open confirmation dialog) is in flight.
    pub fn has_locked_primary_modal(&self) -> bool {
        self.leftover_modal.deleting
            || self.update_downloading
            || self
                .uninstall_wizard
                .as_ref()
                .is_some_and(|w| w.phase == WizardPhase::RunningUninstaller)
            || self.confirm_dialog.is_some()
    }

    /// Returns `true` if any modal dialog is currently visible.
    pub fn has_any_modal_open(&self) -> bool {
        self.confirm_dialog.is_some()
            || self.leftover_modal.open
            || self.uninstall_wizard.is_some()
            || self.properties_program.is_some()
            || self.groups_modal_open
            || self.add_autorun_open
            || self.update_modal_open
    }

    /// Dismiss any competing `Order::Middle` primary modal before opening a new one so two
    /// primary modals never stack or fight for focus.
    pub fn close_primary_modals(&mut self) {
        self.properties_program = None;
        self.properties_opened_at = 0.0;
        self.groups_modal_open = false;
        self.groups_modal_opened_at = 0.0;
        self.add_autorun_open = false;
        self.add_autorun_opened_at = 0.0;
        if !self.update_downloading {
            self.update_modal_open = false;
            self.update_modal_opened_at = 0.0;
        }
        if self
            .uninstall_wizard
            .as_ref()
            .is_some_and(|w| w.phase != WizardPhase::RunningUninstaller)
        {
            self.uninstall_wizard = None;
        }
        if self.leftover_modal.open && !self.leftover_modal.deleting {
            self.leftover_modal.open = false;
            self.leftover_modal.scanning = false;
            self.leftover_modal.opened_at = 0.0;
            self.leftover_modal.error_banner = None;
            self.leftover_scan_seq = self.leftover_scan_seq.wrapping_add(1);
        }
    }

    pub fn open_groups_modal(&mut self, opened_at: f64) {
        if self.has_locked_primary_modal() {
            return;
        }
        self.close_primary_modals();
        self.groups_modal_open = true;
        self.groups_modal_opened_at = opened_at;
    }

    pub fn open_add_autorun_modal(&mut self, opened_at: f64) {
        if self.has_locked_primary_modal() {
            return;
        }
        self.close_primary_modals();
        self.add_autorun_open = true;
        self.add_autorun_opened_at = opened_at;
    }

    pub fn open_update_modal(&mut self, opened_at: f64) {
        if self.has_locked_primary_modal() {
            return;
        }
        self.close_primary_modals();
        self.update_modal_open = true;
        self.update_modal_opened_at = opened_at;
    }

    pub fn open_program_properties(&mut self, program: InstalledProgram, opened_at: f64) {
        if self.has_locked_primary_modal() {
            return;
        }
        self.close_primary_modals();
        self.properties_note_buf = self
            .settings
            .program_notes
            .get(&program.display_name)
            .cloned()
            .unwrap_or_default();
        self.properties_program = Some(program);
        self.properties_opened_at = opened_at;
    }

    pub fn add_folder_exclusion(&mut self, path: String) {
        let trimmed = path.trim().to_string();
        if trimmed.is_empty() {
            return;
        }
        if !self
            .settings
            .custom_excluded_folders
            .iter()
            .any(|p| p.eq_ignore_ascii_case(&trimmed))
        {
            self.settings.custom_excluded_folders.push(trimmed.clone());
            let _ = self.store.save_settings(&self.settings);
        }
        self.status_text = self.tr().status_added_exclusion(&trimmed);
    }

    pub fn add_registry_exclusion(&mut self, path: String) {
        let trimmed = path.trim().to_string();
        if trimmed.is_empty() {
            return;
        }
        if !self
            .settings
            .custom_excluded_registry_paths
            .iter()
            .any(|p| p.eq_ignore_ascii_case(&trimmed))
        {
            self.settings.custom_excluded_registry_paths.push(trimmed.clone());
            let _ = self.store.save_settings(&self.settings);
        }
        self.status_text = self.tr().status_added_exclusion(&trimmed);
    }

    pub fn open_uninstall_wizard(&mut self, program: InstalledProgram, silent: bool, opened_at: f64) {
        if self.has_locked_primary_modal() {
            return;
        }
        self.close_primary_modals();
        self.uninstall_wizard = Some(UninstallWizardState {
            program,
            phase: WizardPhase::Confirm,
            silent,
            create_registry_backup: self.settings.create_registry_backup_before_uninstall,
            create_restore_point: self.settings.create_restore_point_before_uninstall && self.is_admin,
            scan_mode: self.settings.default_scan_mode,
            opened_at,
            uninstaller_result_msg: String::new(),
        });
    }

    pub fn spawn_scan_leftovers(
        &mut self,
        program_name: String,
        publisher: String,
        install_location: String,
        registry_key_path: String,
        mode: ScanMode,
    ) {
        self.spawn_scan_leftovers_full(
            program_name,
            publisher,
            install_location,
            registry_key_path,
            String::new(),
            mode,
            0.0,
        );
    }

    #[allow(clippy::too_many_arguments)]
    pub fn spawn_scan_leftovers_full(
        &mut self,
        program_name: String,
        publisher: String,
        install_location: String,
        registry_key_path: String,
        uninstall_string: String,
        mode: ScanMode,
        opened_at: f64,
    ) {
        if self.has_locked_primary_modal() {
            return;
        }
        self.close_primary_modals();
        self.leftover_scan_seq = self.leftover_scan_seq.wrapping_add(1);
        let scan_id = self.leftover_scan_seq;
        self.leftover_modal = LeftoverModalState {
            open: true,
            opened_at,
            program_name: program_name.clone(),
            publisher: publisher.clone(),
            install_location: install_location.clone(),
            registry_key_path: registry_key_path.clone(),
            uninstall_string: uninstall_string.clone(),
            scan_mode: mode,
            send_to_recycle_bin: self.settings.send_leftovers_to_recycle_bin,
            preloaded_trace: false,
            scanning: true,
            deleting: false,
            error_banner: None,
            items: Vec::new(),
            filter_text: String::new(),
            kind_tab: LeftoverFilterTab::All,
        };

        let tx = self.tx.clone();
        let ex_dirs = self.settings.custom_excluded_folders.clone();
        let ex_reg = self.settings.custom_excluded_registry_paths.clone();
        let other_programs = self.programs.clone();
        std::thread::spawn(move || {
            let items = leftovers::scan_leftovers_with_context(&leftovers::ScanContext {
                program_name,
                publisher: if publisher.is_empty() { None } else { Some(publisher) },
                install_location: if install_location.is_empty() { None } else { Some(install_location) },
                registry_key_path: if registry_key_path.is_empty() { None } else { Some(registry_key_path) },
                uninstall_string: if uninstall_string.is_empty() { None } else { Some(uninstall_string) },
                other_installed_programs: other_programs,
                mode,
                custom_excluded_folders: ex_dirs,
                custom_excluded_registry: ex_reg,
            });
            let _ = tx.send(BgEvent::LeftoversLoaded { scan_id, items });
        });
    }

    pub fn open_preloaded_trace_leftovers(&mut self, trace: &TraceLog) {
        if self.has_locked_primary_modal() {
            return;
        }
        let items = tracer::trace_to_leftovers(trace);
        if items.is_empty() {
            self.status_text = self.tr().status_traced_already_gone(&trace.program_name);
            return;
        }
        self.close_primary_modals();
        self.leftover_scan_seq = self.leftover_scan_seq.wrapping_add(1);
        self.leftover_modal = LeftoverModalState {
            open: true,
            opened_at: 0.0,
            program_name: trace.program_name.clone(),
            publisher: "Traced Install".into(),
            install_location: trace.installer_path.clone(),
            registry_key_path: String::new(),
            uninstall_string: String::new(),
            scan_mode: ScanMode::Safe,
            send_to_recycle_bin: self.settings.send_leftovers_to_recycle_bin,
            preloaded_trace: true,
            scanning: false,
            deleting: false,
            error_banner: None,
            items,
            filter_text: String::new(),
            kind_tab: LeftoverFilterTab::All,
        };
    }

    pub fn spawn_uninstall_program_with_options(
        &mut self,
        program: InstalledProgram,
        silent: bool,
        do_registry_backup: bool,
        do_restore_point: bool,
    ) {
        self.busy = true;
        self.status_text = self.tr().status_running_uninstaller(&program.display_name);
        let tx = self.tx.clone();
        let store = self.store.clone();
        let is_admin = self.is_admin;

        std::thread::spawn(move || {
            if do_restore_point && is_admin {
                let _ = tx.send(BgEvent::Status(format!(
                    "Creating System Restore Point for {}...",
                    program.display_name
                )));
                let _ = system_tools::create_restore_point(
                    &store,
                    &format!("Ghost Pre-Uninstall: {}", program.display_name),
                );
            }
            if do_registry_backup && !program.registry_key_path.is_empty() {
                let _ = tx.send(BgEvent::Status(format!(
                    "Backing up registry key for {}...",
                    program.display_name
                )));
                let _ = system_tools::export_registry_backup(
                    &store,
                    &program.registry_key_path,
                    &format!("UninstallKey_{}", program.display_name),
                );
            }

            let (_, _, msg) = programs::run_builtin_uninstaller(&program, silent);
            store.append_history(UninstallHistoryEntry {
                id: short_id(),
                timestamp_utc: Utc::now(),
                program_name: program.display_name.clone(),
                publisher: program.publisher.clone(),
                action_type: if silent { "Quick Uninstall".into() } else { "Uninstall".into() },
                leftovers_removed: 0,
                bytes_freed: 0,
                notes: msg.clone(),
            });

            let _ = tx.send(BgEvent::UninstallerFinished {
                program: Box::new(program),
                message: msg,
            });
        });
    }

    pub fn spawn_trace_installer(&mut self, installer_path: String) {
        self.busy = true;
        self.status_text = self.tr().status_tracing_installer(&installer_path);
        let tx = self.tx.clone();
        let store = self.store.clone();
        std::thread::spawn(move || {
            let res = tracer::run_installer_and_trace(&store, "", &installer_path);
            let _ = tx.send(BgEvent::TraceFinished(res));
        });
    }

    pub fn spawn_scan_junk(&mut self) {
        self.busy = true;
        self.status_text = self.tr().status_scanning_junk().into();
        let tx = self.tx.clone();
        let patterns: Vec<String> = self
            .junk_patterns_input
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        let excluded = self.settings.custom_excluded_folders.clone();
        std::thread::spawn(move || {
            let report = junk::scan_junk_report(&patterns, &[], &excluded);
            let _ = tx.send(BgEvent::JunkLoaded(report));
        });
    }

    pub fn spawn_scan_tracks(&mut self) {
        self.busy = true;
        self.status_text = self.tr().status_scanning_tracks().into();
        let tx = self.tx.clone();
        let mut items = self.track_items.clone();
        std::thread::spawn(move || {
            tracks::scan_tracks(&mut items);
            let _ = tx.send(BgEvent::TracksScanned(items));
        });
    }

    fn process_events(&mut self, ctx: &egui::Context) {
        let tr = self.tr();
        while let Ok(ev) = self.rx.try_recv() {
            match ev {
                BgEvent::Status(msg) => self.status_text = msg,
                BgEvent::ProgramsLoaded(list) => {
                    self.status_text = tr.status_loaded_programs(list.len());
                    self.programs = list;
                    self.selected_program_idx = None;
                    self.program_last_click_vis = None;
                    self.busy = false;
                }
                BgEvent::ProgramIconBatch(batch) => {
                    for (key, maybe_rgba) in batch {
                        let tex = maybe_rgba.map(|(w, h, rgba)| {
                            let img = ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba);
                            ctx.load_texture(format!("app_icon_{key}"), img, TextureOptions::LINEAR)
                        });
                        self.program_icons.insert(key, tex);
                    }
                }
                BgEvent::WinAppsLoaded(apps) => {
                    self.status_text = tr.status_loaded_winapps(apps.len());
                    self.win_apps = apps;
                    self.win_apps_loaded = true;
                    self.busy = false;
                }
                BgEvent::ExtensionsLoaded(exts) => {
                    self.status_text = tr.status_loaded_extensions(exts.len());
                    self.extensions = exts;
                    self.extensions_loaded = true;
                    self.busy = false;
                }
                BgEvent::AutorunsLoaded(entries) => {
                    self.status_text = tr.status_loaded_autoruns(entries.len());
                    self.autoruns = entries;
                    self.autoruns_loaded = true;
                    self.busy = false;
                }
                BgEvent::ScheduledTasksLoaded(tasks) => {
                    self.status_text = tr.status_loaded_tasks(tasks.len());
                    self.scheduled_tasks = tasks;
                    self.scheduled_tasks_loaded = true;
                    self.busy = false;
                }
                BgEvent::JunkLoaded(report) => {
                    self.status_text = tr.status_loaded_junk(report.total_files, &format_bytes(report.total_bytes));
                    self.junk_items = report.items;
                    self.junk_categories = report.categories;
                    self.junk_loaded = true;
                    self.busy = false;
                }
                BgEvent::TracksScanned(items) => {
                    let total: u64 = items.iter().map(|i| i.estimated_bytes).sum();
                    self.status_text = tr.status_loaded_tracks(&format_bytes(total));
                    self.track_items = items;
                    self.busy = false;
                }
                BgEvent::LeftoversLoaded { scan_id, items } => {
                    if scan_id == self.leftover_scan_seq && self.leftover_modal.open {
                        self.status_text = tr.status_loaded_leftovers(items.len());
                        self.leftover_modal.items = items;
                        self.leftover_modal.scanning = false;
                    }
                }
                BgEvent::UninstallerFinished { program, message } => {
                    self.busy = false;
                    self.status_text = message.clone();
                    self.history = self.store.load_history();
                    self.backups = self.store.load_backups();
                    if let Some(ref mut wiz) = self.uninstall_wizard {
                        wiz.phase = WizardPhase::ChooseScanMode;
                        wiz.uninstaller_result_msg = message;
                    } else {
                        let mode = self.settings.default_scan_mode;
                        self.spawn_scan_leftovers_full(
                            program.display_name,
                            program.publisher,
                            program.install_location,
                            program.registry_key_path,
                            program.uninstall_string,
                            mode,
                            ctx.input(|i| i.time),
                        );
                        self.spawn_load_programs();
                    }
                }
                BgEvent::TraceFinished(res) => {
                    self.busy = false;
                    match res {
                        Ok(log) => {
                            self.status_text = tr.status_trace_saved(&log.program_name, log.total_artifacts());
                            self.traces = self.store.load_all_traces();
                        }
                        Err(err) => self.status_text = format!("Trace error: {err}"),
                    }
                }
                BgEvent::Progress(msg, pct) => {
                    self.status_text = msg.clone();
                    self.progress_pct = Some(pct);
                    if self.evidence_running {
                        self.evidence_status = msg;
                        self.evidence_progress = pct;
                    }
                }
                BgEvent::OperationDone(kind, res) => {
                    self.busy = false;
                    self.progress_pct = None;
                    if kind == "Evidence" {
                        self.evidence_running = false;
                        self.evidence_status = res.message.clone();
                        self.evidence_progress = 0.0;
                    }
                    if kind == "Shred" {
                        self.shred_running = false;
                        self.shred_queue.clear();
                    }
                    if kind == "Leftovers" {
                        self.leftover_modal.deleting = false;
                        if res.items_failed > 0 {
                            self.leftover_modal.error_banner = Some(format_leftover_error(&res, tr));
                            self.alert_banner = Some((res.message.clone(), true));
                        } else {
                            self.leftover_modal.open = false;
                            self.leftover_modal.opened_at = 0.0;
                            self.leftover_modal.error_banner = None;
                            self.alert_banner = Some((res.message.clone(), false));
                            self.spawn_load_programs();
                        }
                    }
                    self.status_text = res.message;
                    self.history = self.store.load_history();
                    self.backups = self.store.load_backups();
                }
                BgEvent::LeftoversDeleted {
                    delete_id,
                    result,
                    remaining,
                } => {
                    self.busy = false;
                    self.progress_pct = None;
                    self.status_text = result.message.clone();
                    self.history = self.store.load_history();
                    self.backups = self.store.load_backups();
                    if delete_id != self.leftover_delete_seq {
                        if result.items_processed > 0 {
                            self.spawn_load_programs();
                        }
                        continue;
                    }
                    self.leftover_modal.deleting = false;
                    if result.items_failed > 0 {
                        self.leftover_modal.open = true;
                        self.leftover_modal.items = remaining;
                        self.leftover_modal.error_banner = Some(format_leftover_error(&result, tr));
                        self.alert_banner = Some((result.message, true));
                        if result.items_processed > 0 {
                            self.spawn_load_programs();
                        }
                    } else {
                        self.leftover_modal.open = false;
                        self.leftover_modal.opened_at = 0.0;
                        self.leftover_modal.error_banner = None;
                        self.leftover_modal.items.clear();
                        self.alert_banner = Some((result.message, false));
                        self.spawn_load_programs();
                    }
                }
                BgEvent::SimpleToast(msg) => {
                    self.busy = false;
                    self.status_text = msg;
                    self.backups = self.store.load_backups();
                    self.history = self.store.load_history();
                }
                BgEvent::BrokenEntriesCleaned {
                    removed,
                    failed,
                    message,
                } => {
                    self.busy = false;
                    self.status_text = message.clone();
                    self.alert_banner = Some((message, failed > 0));
                    self.backups = self.store.load_backups();
                    self.history = self.store.load_history();
                    if removed > 0 {
                        self.spawn_load_programs();
                    }
                }
                BgEvent::BatchUninstallDone {
                    summary,
                    leftovers: found,
                    count,
                } => {
                    self.busy = false;
                    self.status_text = summary;
                    self.backups = self.store.load_backups();
                    self.history = self.store.load_history();
                    if !found.is_empty() && !self.has_locked_primary_modal() {
                        self.close_primary_modals();
                        self.leftover_scan_seq = self.leftover_scan_seq.wrapping_add(1);
                        self.leftover_modal = LeftoverModalState {
                            open: true,
                            opened_at: ctx.input(|i| i.time),
                            program_name: format!("Batch ({count})"),
                            publisher: String::new(),
                            install_location: String::new(),
                            registry_key_path: String::new(),
                            uninstall_string: String::new(),
                            scan_mode: self.settings.default_scan_mode,
                            send_to_recycle_bin: self.settings.send_leftovers_to_recycle_bin,
                            preloaded_trace: true,
                            scanning: false,
                            deleting: false,
                            error_banner: None,
                            items: found,
                            filter_text: String::new(),
                            kind_tab: LeftoverFilterTab::All,
                        };
                    }
                    self.spawn_load_programs();
                }
                BgEvent::UpdateChecked { silent, result } => {
                    self.update_checking = false;
                    match result {
                        Ok(UpdateCheckOutcome::UpdateAvailable(rel)) => {
                            self.update_status_text = tr.updates_available_status(&rel.version);
                            self.status_text = tr.updates_available_status(&rel.version);
                            self.available_update = Some(rel);
                            if !silent && !self.has_locked_primary_modal() {
                                self.open_update_modal(ctx.input(|i| i.time));
                            }
                        }
                        Ok(UpdateCheckOutcome::UpToDate { current, .. }) => {
                            self.available_update = None;
                            self.update_status_text = tr.updates_up_to_date(&current);
                            if !silent {
                                self.status_text = tr.updates_up_to_date(&current);
                            }
                        }
                        Ok(UpdateCheckOutcome::NoReleaseYet) => {
                            self.available_update = None;
                            self.update_status_text = tr.updates_no_release_yet().into();
                            if !silent {
                                self.status_text = tr.updates_no_release_yet().into();
                            }
                        }
                        Err(err) => {
                            self.update_status_text = tr.updates_failed(&err);
                            if !silent {
                                self.status_text = tr.updates_failed(&err);
                            }
                        }
                    }
                }
                BgEvent::UpdateDownloadProgress(done, total) => {
                    let pct = if total > 0 {
                        ((done as f64 / total as f64) * 100.0).clamp(0.0, 100.0) as f32
                    } else {
                        0.0
                    };
                    self.update_download_pct = pct;
                    self.status_text = tr.updates_downloading(pct);
                }
                BgEvent::UpdateApplied(res) => {
                    self.update_downloading = false;
                    match res {
                        Ok(()) => {
                            self.status_text = tr.updates_applying().into();
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                        Err(err) => {
                            self.update_status_text = tr.updates_failed(&err);
                            self.status_text = tr.updates_failed(&err);
                        }
                    }
                }
            }
            ctx.request_repaint();
        }
    }

    fn handle_startup_args_once(&mut self) {
        if self.startup_args_handled || self.startup_args.is_empty() {
            return;
        }
        self.startup_args_handled = true;
        let flag = self.startup_args[0].to_lowercase();
        let target = self.startup_args.get(1).cloned().unwrap_or_default();

        match flag.as_str() {
            "--hunter" => self.hunter.active = true,
            "--shred" if !target.is_empty() => {
                self.tab = ActiveTab::Shredder;
                self.shred_queue.push(PathBuf::from(&target));
                self.status_text = self.tr().status_explorer_shred_queued(&target);
            }
            "--force-uninstall" if !target.is_empty() => {
                let p = PathBuf::from(&target);
                let name = p
                    .file_name()
                    .map(|s| s.to_string_lossy().to_string())
                    .unwrap_or_else(|| target.clone());
                let dir = if p.is_dir() {
                    target
                } else {
                    p.parent().map(|d| d.to_string_lossy().to_string()).unwrap_or_default()
                };
                self.spawn_scan_leftovers(name, String::new(), dir, String::new(), self.settings.default_scan_mode);
            }
            "--trace" if !target.is_empty() => {
                self.tab = ActiveTab::Traced;
                self.spawn_trace_installer(target);
            }
            "--uninstall-self" => {
                self.confirm_dialog = Some(ConfirmAction::UninstallSelf);
            }
            _ => {}
        }
    }

    fn handle_dropped_files(&mut self, ctx: &egui::Context) {
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|f| f.path.clone())
                .collect()
        });
        if dropped.is_empty() || self.has_locked_primary_modal() {
            return;
        }
        if self.tab == ActiveTab::Shredder {
            for p in dropped {
                if !self.shred_queue.contains(&p) {
                    self.shred_queue.push(p);
                }
            }
            self.status_text = self.tr().status_queued_shred(self.shred_queue.len());
        } else if self.tab == ActiveTab::Traced {
            if let Some(first) = dropped.first() {
                self.spawn_trace_installer(first.to_string_lossy().to_string());
            }
        } else if !self.has_any_modal_open() {
            if let Some(first) = dropped.first() {
                let name = first.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                let dir = if first.is_dir() {
                    first.to_string_lossy().to_string()
                } else {
                    first.parent().map(|p| p.to_string_lossy().to_string()).unwrap_or_default()
                };
                self.spawn_scan_leftovers(name, String::new(), dir, String::new(), self.settings.default_scan_mode);
            }
        }
    }

    fn active_metric_pill(&self) -> String {
        let tr = self.tr();
        match self.tab {
            ActiveTab::Programs => {
                let total_kb: u64 = self.programs.iter().map(|p| p.estimated_size_kb).sum();
                tr.metric_programs(self.programs.len(), &format_bytes(total_kb.saturating_mul(1024)))
            }
            ActiveTab::WinApps => tr.metric_packages(self.win_apps.len()),
            ActiveTab::Extensions => tr.metric_extensions(self.extensions.len()),
            ActiveTab::Traced => tr.metric_traces(self.traces.len()),
            ActiveTab::Autorun => tr.metric_entries(self.autoruns.len()),
            ActiveTab::Junk => {
                let bytes: u64 = self.junk_items.iter().filter(|i| i.selected).map(|i| i.size_bytes).sum();
                tr.metric_junk(self.junk_items.len(), &format_bytes(bytes))
            }
            ActiveTab::Tracks => tr.metric_categories(self.track_items.len()),
            ActiveTab::Evidence => tr.metric_free_space_wiper().into(),
            ActiveTab::Shredder => tr.metric_queued(self.shred_queue.len()),
            ActiveTab::Tools => tr.metric_tools(self.windows_tools.len()),
            ActiveTab::Backups => tr.metric_backups(self.backups.len(), self.history.len()),
            ActiveTab::Settings => tr.metric_portable_rust().into(),
        }
    }

    pub fn execute_confirmed_action(&mut self, action: ConfirmAction) {
        let tr = self.tr();
        match action {
            ConfirmAction::BatchUninstall { programs } => {
                self.busy = true;
                let count = programs.len();
                self.status_text = tr.status_batch_running(count);
                let tx = self.tx.clone();
                let store = self.store.clone();
                let lang = self.settings.language;
                let scan_mode = self.settings.default_scan_mode;
                let ex_dirs = self.settings.custom_excluded_folders.clone();
                let ex_reg = self.settings.custom_excluded_registry_paths.clone();
                let all_programs = self.programs.clone();
                let do_backup = self.settings.create_registry_backup_before_uninstall;
                std::thread::spawn(move || {
                    let tr_bg = Tr::new(lang);
                    let mut ok_count = 0usize;
                    let mut fail_count = 0usize;
                    let mut aggregated_leftovers = Vec::new();
                    let mut seen_paths = std::collections::HashSet::new();

                    for (i, p) in programs.iter().enumerate() {
                        let step_pct = ((i as f32) / (count.max(1) as f32)) * 100.0;
                        let _ = tx.send(BgEvent::Progress(
                            format!("[{}/{}] {}", i + 1, count, tr_bg.status_running_uninstaller(&p.display_name)),
                            step_pct,
                        ));
                        let (ok, msg) = if p.is_broken_entry {
                            programs::remove_uninstall_entry_only(&store, p)
                        } else {
                            if do_backup && !p.registry_key_path.is_empty() {
                                let _ = system_tools::export_registry_backup(
                                    &store,
                                    &p.registry_key_path,
                                    &format!("BatchUninstall_{}", p.display_name),
                                );
                            }
                            let (run_ok, _, run_msg) = programs::run_builtin_uninstaller(p, true);
                            (run_ok, run_msg)
                        };
                        if ok { ok_count += 1; } else { fail_count += 1; }

                        let found = leftovers::scan_leftovers_with_context(&leftovers::ScanContext {
                            program_name: p.display_name.clone(),
                            publisher: (!p.publisher.is_empty()).then(|| p.publisher.clone()),
                            install_location: (!p.install_location.is_empty()).then(|| p.install_location.clone()),
                            registry_key_path: (!p.registry_key_path.is_empty()).then(|| p.registry_key_path.clone()),
                            uninstall_string: (!p.uninstall_string.is_empty()).then(|| p.uninstall_string.clone()),
                            other_installed_programs: all_programs.clone(),
                            mode: scan_mode,
                            custom_excluded_folders: ex_dirs.clone(),
                            custom_excluded_registry: ex_reg.clone(),
                        });
                        for item in found {
                            if seen_paths.insert(item.path.to_lowercase()) {
                                aggregated_leftovers.push(item);
                            }
                        }

                        if !p.is_broken_entry {
                            store.append_history(UninstallHistoryEntry {
                                id: short_id(),
                                timestamp_utc: Utc::now(),
                                program_name: p.display_name.clone(),
                                publisher: p.publisher.clone(),
                                action_type: "Batch Uninstall".into(),
                                leftovers_removed: 0,
                                bytes_freed: 0,
                                notes: msg,
                            });
                        }
                    }
                    let summary = if aggregated_leftovers.is_empty() {
                        tr_bg.status_batch_finished(ok_count, fail_count)
                    } else {
                        tr_bg.status_batch_leftovers_summary(ok_count, fail_count, aggregated_leftovers.len())
                    };
                    let _ = tx.send(BgEvent::BatchUninstallDone {
                        summary,
                        leftovers: aggregated_leftovers,
                        count,
                    });
                });
            }
            ConfirmAction::RemoveBrokenEntry { program } => {
                self.busy = true;
                self.alert_banner = None;
                self.status_text = tr.status_removing_broken(1);
                let tx = self.tx.clone();
                let store = self.store.clone();
                std::thread::spawn(move || {
                    let (ok, msg) = programs::remove_uninstall_entry_only(&store, &program);
                    let _ = tx.send(BgEvent::BrokenEntriesCleaned {
                        removed: usize::from(ok),
                        failed: usize::from(!ok),
                        message: msg,
                    });
                });
            }
            ConfirmAction::CleanAllBrokenEntries { programs } => {
                self.busy = true;
                self.alert_banner = None;
                self.status_text = tr.status_removing_broken(programs.len());
                let tx = self.tx.clone();
                let store = self.store.clone();
                std::thread::spawn(move || {
                    let (removed, failed, msg) = programs::remove_broken_entries_batch(&store, &programs);
                    let _ = tx.send(BgEvent::BrokenEntriesCleaned {
                        removed,
                        failed,
                        message: msg,
                    });
                });
            }
            ConfirmAction::RemoveWinApp { app, delete_data } => {
                self.busy = true;
                self.status_text = tr.status_removing_winapp(&app.name);
                let tx = self.tx.clone();
                let store = self.store.clone();
                let fw = self.win_app_frameworks;
                let nr = self.win_app_non_removable;
                std::thread::spawn(move || {
                    let (ok, msg) = winapps::remove_windows_app(&app, delete_data);
                    if ok {
                        store.append_history(UninstallHistoryEntry {
                            id: short_id(),
                            timestamp_utc: Utc::now(),
                            program_name: app.name,
                            publisher: app.publisher,
                            action_type: "Windows App Removal".into(),
                            leftovers_removed: 1,
                            bytes_freed: 0,
                            notes: msg.clone(),
                        });
                    }
                    let _ = tx.send(BgEvent::SimpleToast(msg));
                    let refreshed = winapps::get_windows_apps(fw, nr);
                    let _ = tx.send(BgEvent::WinAppsLoaded(refreshed));
                });
            }
            ConfirmAction::BatchRemoveWinApps { apps, delete_data } => {
                self.busy = true;
                self.status_text = tr.status_batch_running(apps.len());
                let tx = self.tx.clone();
                let store = self.store.clone();
                let fw = self.win_app_frameworks;
                let nr = self.win_app_non_removable;
                std::thread::spawn(move || {
                    let (ok_c, _fail_c, msg) = winapps::remove_windows_apps_batch(&apps, delete_data);
                    if ok_c > 0 {
                        store.append_history(UninstallHistoryEntry {
                            id: short_id(),
                            timestamp_utc: Utc::now(),
                            program_name: format!("Batch Windows Apps ({ok_c})"),
                            publisher: "Microsoft Store / Appx".into(),
                            action_type: "Batch Windows App Removal".into(),
                            leftovers_removed: ok_c,
                            bytes_freed: 0,
                            notes: msg.clone(),
                        });
                    }
                    let _ = tx.send(BgEvent::SimpleToast(msg));
                    let refreshed = winapps::get_windows_apps(fw, nr);
                    let _ = tx.send(BgEvent::WinAppsLoaded(refreshed));
                });
            }
            ConfirmAction::RemoveExtension { ext } => {
                let res = extensions::remove_extension(&ext, self.settings.send_leftovers_to_recycle_bin);
                self.status_text = res.message.clone();
                if res.success {
                    self.store.append_history(UninstallHistoryEntry {
                        id: short_id(),
                        timestamp_utc: Utc::now(),
                        program_name: format!("{} ({})", ext.name, ext.browser),
                        publisher: ext.browser,
                        action_type: "Extension Removal".into(),
                        leftovers_removed: 1,
                        bytes_freed: 0,
                        notes: res.message,
                    });
                    self.history = self.store.load_history();
                    self.spawn_load_extensions();
                }
            }
            ConfirmAction::DeleteAutorun { entry } => {
                let (ok, msg) = autorun::delete_entry(&entry);
                self.status_text = msg;
                if ok {
                    self.spawn_load_autoruns();
                }
            }
            ConfirmAction::DeleteScheduledTask { task } => {
                let (ok, msg) = autorun::delete_scheduled_task(&task.task_path, &task.task_name);
                self.status_text = msg;
                if ok {
                    self.selected_task_idx = None;
                    self.spawn_load_scheduled_tasks();
                }
            }
            ConfirmAction::CleanJunk => {
                self.busy = true;
                self.status_text = tr.status_cleaning_junk().into();
                let mut items = self.junk_items.clone();
                let send_to_recycle = !self.junk_permanent_delete;
                let empty_bin = self.junk_empty_recycle_bin;
                let tx = self.tx.clone();
                let store = self.store.clone();
                std::thread::spawn(move || {
                    let res = junk::clean_junk_files_with_progress(
                        &items,
                        send_to_recycle,
                        empty_bin,
                        |msg, pct| {
                            let _ = tx.send(BgEvent::Progress(msg, pct));
                        },
                    );
                    store.append_history(UninstallHistoryEntry {
                        id: short_id(),
                        timestamp_utc: Utc::now(),
                        program_name: "Windows Temp & Junk Cleaner".into(),
                        publisher: String::new(),
                        action_type: "Junk Cleanup".into(),
                        leftovers_removed: res.items_processed,
                        bytes_freed: res.bytes_freed,
                        notes: res.message.clone(),
                    });
                    items.retain(|i| std::path::Path::new(&i.path).exists());
                    let remaining_report = junk::build_report_from_items(items);
                    let _ = tx.send(BgEvent::JunkLoaded(remaining_report));
                    let _ = tx.send(BgEvent::OperationDone("Junk".into(), res));
                });
            }
            ConfirmAction::CleanTracks => {
                self.busy = true;
                self.status_text = tr.status_cleaning_tracks().into();
                let mut items = self.track_items.clone();
                let close_browsers = self.tracks_close_browsers;
                let tx = self.tx.clone();
                let store = self.store.clone();
                std::thread::spawn(move || {
                    if close_browsers {
                        let _ = tracks::close_running_browsers_for_tracks(&items);
                    }
                    let res = tracks::clean_selected_tracks(&mut items);
                    store.append_history(UninstallHistoryEntry {
                        id: short_id(),
                        timestamp_utc: Utc::now(),
                        program_name: "Tracks Cleaner".into(),
                        publisher: String::new(),
                        action_type: "Privacy Cleanup".into(),
                        leftovers_removed: res.items_processed,
                        bytes_freed: res.bytes_freed,
                        notes: res.message.clone(),
                    });
                    let _ = tx.send(BgEvent::TracksScanned(items));
                    let _ = tx.send(BgEvent::OperationDone("Tracks".into(), res));
                });
            }
            ConfirmAction::DeleteLeftovers => {
                let items = self.leftover_modal.items.clone();
                let prog_name = self.leftover_modal.program_name.clone();
                let pub_name = self.leftover_modal.publisher.clone();
                let use_recycle = self.leftover_modal.send_to_recycle_bin;
                let auto_backup = self.settings.create_registry_backup_before_uninstall;
                let ex_dirs = self.settings.custom_excluded_folders.clone();
                let ex_reg = self.settings.custom_excluded_registry_paths.clone();
                let tx = self.tx.clone();
                let store = self.store.clone();
                self.busy = true;
                self.leftover_modal.deleting = true;
                self.leftover_modal.error_banner = None;
                self.leftover_delete_seq = self.leftover_delete_seq.wrapping_add(1);
                let delete_id = self.leftover_delete_seq;
                self.status_text = tr.status_cleaning_leftovers(&prog_name);

                std::thread::spawn(move || {
                    if auto_backup {
                        let mut seen_reg = std::collections::HashSet::new();
                        let reg_keys: Vec<String> = items
                            .iter()
                            .filter(|i| i.selected)
                            .filter_map(|i| match i.kind {
                                LeftoverKind::RegistryKey => Some(i.path.clone()),
                                LeftoverKind::RegistryValue => {
                                    i.path.rsplit_once("::").map(|(k, _)| k.to_string())
                                }
                                LeftoverKind::File | LeftoverKind::Folder => None,
                            })
                            .filter(|k| seen_reg.insert(k.to_ascii_lowercase()))
                            .collect();
                        if !reg_keys.is_empty() {
                            let _ = system_tools::export_multiple_registry_backups(
                                &store,
                                &reg_keys,
                                &format!("PreClean_{prog_name}"),
                            );
                        }
                    }
                    let res = leftovers::delete_leftovers_with_exclusions(
                        &items,
                        use_recycle,
                        true,
                        &ex_dirs,
                        &ex_reg,
                    );
                    store.append_history(UninstallHistoryEntry {
                        id: short_id(),
                        timestamp_utc: Utc::now(),
                        program_name: prog_name,
                        publisher: pub_name,
                        action_type: "Leftover Cleanup".into(),
                        leftovers_removed: res.items_processed,
                        bytes_freed: res.bytes_freed,
                        notes: res.message.clone(),
                    });
                    let remaining = retain_failed_or_unselected_leftovers(items, &res);
                    let _ = tx.send(BgEvent::LeftoversDeleted {
                        delete_id,
                        result: res,
                        remaining,
                    });
                });
            }
            ConfirmAction::StartEvidenceWipe => {
                if let Some((drive_root, _, _)) = self.drives.get(self.selected_drive_idx).cloned() {
                    let max_mb = self.evidence_max_mb.trim().parse::<u64>().ok().filter(|&m| m > 0);
                    let use_rand = self.evidence_use_random;
                    self.evidence_cancel.store(false, Ordering::Relaxed);
                    let cancel = Arc::clone(&self.evidence_cancel);
                    self.evidence_running = true;
                    self.busy = true;
                    let tx = self.tx.clone();
                    std::thread::spawn(move || {
                        let res = shredder::wipe_free_space(&drive_root, max_mb, use_rand, &cancel, |msg, pct| {
                            let _ = tx.send(BgEvent::Progress(msg, pct));
                        });
                        let _ = tx.send(BgEvent::OperationDone("Evidence".into(), res));
                    });
                }
            }
            ConfirmAction::ExecuteShred => {
                let paths = self.shred_queue.clone();
                let algo = self.shred_algo;
                self.shred_cancel.store(false, Ordering::Relaxed);
                let cancel = Arc::clone(&self.shred_cancel);
                self.shred_running = true;
                self.busy = true;
                let tx = self.tx.clone();
                let store = self.store.clone();
                std::thread::spawn(move || {
                    let res = shredder::shred_paths(&paths, algo, Some(&cancel), |msg, pct| {
                        let _ = tx.send(BgEvent::Progress(msg, pct));
                    });
                    store.append_history(UninstallHistoryEntry {
                        id: short_id(),
                        timestamp_utc: Utc::now(),
                        program_name: "Unrecoverable Delete".into(),
                        publisher: String::new(),
                        action_type: format!("Shred ({})", algo.label()),
                        leftovers_removed: res.items_processed,
                        bytes_freed: res.bytes_freed,
                        notes: res.message.clone(),
                    });
                    let _ = tx.send(BgEvent::OperationDone("Shred".into(), res));
                });
            }
            ConfirmAction::UninstallSelf => match installer::uninstall_self() {
                Ok(msg) => {
                    self.status_text = msg;
                    std::process::exit(0);
                }
                Err(err) => {
                    self.status_text = err;
                }
            },
        }
    }
}

impl eframe::App for GhostApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.render_frame(ctx);
    }
}

impl GhostApp {
    fn render_frame(&mut self, ctx: &egui::Context) {
        if !self.win11_chrome_applied {
            self.win11_chrome_applied = win32::apply_win11_chrome_by_title(crate::WINDOW_TITLE);
        }
        if self.brand_icon_tex.is_none() {
            let img = ColorImage::from_rgba_unmultiplied([64, 64], crate::GHOST_ICON_RGBA);
            self.brand_icon_tex = Some(ctx.load_texture("ghost_brand_icon", img, TextureOptions::LINEAR));
        }

        self.handle_startup_args_once();
        self.process_events(ctx);
        self.handle_dropped_files(ctx);

        if self.busy
            || self.leftover_modal.scanning
            || self.hunter.aiming
            || self.update_checking
            || self.update_downloading
            || self.program_icons.len() < self.programs.len()
        {
            ctx.request_repaint_after(std::time::Duration::from_millis(60));
        }

        // Global keyboard shortcuts (F5 refresh, Escape closes top modal)
        if ctx.input(|i| i.key_pressed(egui::Key::F5)) && !self.busy {
            self.refresh_active_tab();
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape))
            && !ctx.memory(|m| m.any_popup_open())
        {
            if self.confirm_dialog.is_some() {
                self.confirm_dialog = None;
                self.confirm_was_open = false;
                self.confirm_opened_at = 0.0;
                self.confirm_last_disc = None;
            } else if self.add_autorun_open {
                self.add_autorun_open = false;
                self.add_autorun_opened_at = 0.0;
            } else if self.groups_modal_open {
                self.groups_modal_open = false;
                self.groups_modal_opened_at = 0.0;
            } else if self.properties_program.is_some() {
                self.properties_program = None;
                self.properties_opened_at = 0.0;
            } else if self.update_modal_open && !self.update_downloading {
                self.update_modal_open = false;
                self.update_modal_opened_at = 0.0;
            } else if self.leftover_modal.open
                && !self.leftover_modal.scanning
                && !self.leftover_modal.deleting
                && !self.busy
            {
                self.leftover_modal.open = false;
                self.leftover_modal.opened_at = 0.0;
                self.leftover_modal.error_banner = None;
                self.leftover_scan_seq = self.leftover_scan_seq.wrapping_add(1);
            } else if let Some(ref w) = self.uninstall_wizard {
                if w.phase != WizardPhase::RunningUninstaller {
                    self.uninstall_wizard = None;
                }
            }
        }

        let tr = self.tr();

        // Floating always-on-top Hunter Mode viewport
        views::hunter_viewport::show_hunter_viewport(self, ctx);

        // Left Win11 Fluent Navigation Sidebar
        egui::SidePanel::left("ghost_sidebar")
            .resizable(false)
            .exact_width(248.0)
            .frame(
                Frame::new()
                    .fill(palette::BG_SIDEBAR)
                    .stroke(Stroke::new(1.0, palette::BORDER_SUBTLE))
                    .inner_margin(Margin::same(12)),
            )
            .show(ctx, |ui| {
                // Brand Header with real embedded Obsidian Wine-Red Ghost icon
                ui.horizontal(|ui| {
                    if let Some(ref tex) = self.brand_icon_tex {
                        ui.add(egui::Image::new(tex).fit_to_exact_size(vec2(40.0, 40.0)));
                    }
                    ui.add_space(6.0);
                    ui.vertical(|ui| {
                        ui.label(RichText::new("GHOST").size(16.5).strong().color(Color32::WHITE));
                        ui.label(RichText::new(tr.brand_subtitle()).size(10.5).color(palette::ACCENT_WINE_SOFT));
                    });
                });

                ui.add_space(10.0);
                ui.separator();
                ui.add_space(6.0);

                // Bottom pinned actions
                egui::TopBottomPanel::bottom("sidebar_bottom")
                    .frame(Frame::NONE)
                    .show_inside(ui, |ui| {
                        ui.separator();
                        ui.add_space(8.0);
                        let hunter_label = if self.hunter.active {
                            tr.close_hunter_mode()
                        } else {
                            tr.launch_hunter_mode()
                        };
                        if sidebar_action_button(
                            ui,
                            IconKind::Hunter,
                            hunter_label,
                            palette::ACCENT_WINE,
                            palette::ACCENT_WINE_BRIGHT,
                            Color32::WHITE,
                        )
                        .clicked()
                        {
                            self.hunter.active = !self.hunter.active;
                            if !self.hunter.active {
                                self.hunter.aiming = false;
                            }
                        }
                        ui.add_space(6.0);
                        if self.is_admin {
                            ui.horizontal(|ui| {
                                theme::pill_badge_with_icon(ui, IconKind::Shield, tr.admin_active(), palette::SUCCESS);
                            });
                        } else if sidebar_action_button(
                            ui,
                            IconKind::Shield,
                            tr.elevate_uac(),
                            palette::BG_ELEVATED,
                            palette::BORDER_SUBTLE,
                            palette::WARNING,
                        )
                        .clicked()
                        {
                            if win32::restart_elevated("") {
                                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                            } else {
                                self.status_text = tr.uac_canceled().into();
                            }
                        }
                    });

                // Navigation items (100% crisp vector icons, zero Unicode tofu boxes)
                egui::ScrollArea::vertical().show(ui, |ui| {
                    self.nav_section(
                        ui,
                        tr.sec_uninstaller(),
                        &[
                            (ActiveTab::Programs, IconKind::Programs, tr.nav_programs()),
                            (ActiveTab::WinApps, IconKind::WinApps, tr.nav_winapps()),
                            (ActiveTab::Extensions, IconKind::Extensions, tr.nav_extensions()),
                            (ActiveTab::Traced, IconKind::Tracer, tr.nav_traced()),
                        ],
                    );
                    self.nav_section(
                        ui,
                        tr.sec_clean_privacy(),
                        &[
                            (ActiveTab::Autorun, IconKind::Autorun, tr.nav_autorun()),
                            (ActiveTab::Junk, IconKind::Junk, tr.nav_junk()),
                            (ActiveTab::Tracks, IconKind::Tracks, tr.nav_tracks()),
                            (ActiveTab::Evidence, IconKind::Evidence, tr.nav_evidence()),
                            (ActiveTab::Shredder, IconKind::Shredder, tr.nav_shredder()),
                        ],
                    );
                    self.nav_section(
                        ui,
                        tr.sec_system(),
                        &[
                            (ActiveTab::Tools, IconKind::Tools, tr.nav_tools()),
                            (ActiveTab::Backups, IconKind::Backups, tr.nav_backups()),
                            (ActiveTab::Settings, IconKind::Settings, tr.nav_settings()),
                        ],
                    );
                });
            });

        // Bottom Telemetry Status Bar
        egui::TopBottomPanel::bottom("ghost_footer")
            .exact_height(34.0)
            .frame(
                Frame::new()
                    .fill(palette::BG_SIDEBAR)
                    .stroke(Stroke::new(1.0, palette::BORDER_SUBTLE))
                    .inner_margin(Margin::symmetric(14, 7)),
            )
            .show(ctx, |ui| {
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    if self.busy {
                        ui.add(egui::Spinner::new().size(14.0).color(palette::ACCENT_WINE_BRIGHT));
                    }
                    ui.label(RichText::new(&self.status_text).color(palette::TEXT_SECONDARY).size(12.0));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if let Some(pct) = self.progress_pct {
                            ui.add(egui::ProgressBar::new((pct / 100.0).clamp(0.0, 1.0)).desired_width(170.0).show_percentage());
                        } else {
                            ui.label(RichText::new(tr.footer_copyright()).size(11.0).color(palette::TEXT_MUTED));
                        }
                    });
                });
            });

        // Top Header Bar (with Live EN | PT-BR Switcher & Refresh Button)
        egui::TopBottomPanel::top("ghost_header")
            .exact_height(66.0)
            .frame(
                Frame::new()
                    .fill(palette::BG_SIDEBAR)
                    .stroke(Stroke::new(1.0, palette::BORDER_SUBTLE))
                    .inner_margin(Margin::symmetric(20, 10)),
            )
            .show(ctx, |ui| {
                let (title, subtitle) = self.tab.title_and_subtitle(tr);
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.vertical(|ui| {
                        ui.label(RichText::new(title).size(18.5).strong().color(Color32::WHITE));
                        ui.label(RichText::new(subtitle).size(12.0).color(palette::TEXT_SECONDARY));
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if theme::icon_button(ui, IconKind::Refresh, tr.refresh(), Some(palette::ACCENT_WINE_SOFT)).clicked() {
                            self.refresh_active_tab();
                        }
                        if theme::language_switcher(ui, &mut self.settings.language) {
                            let new_tr = self.tr();
                            let _ = self.store.save_settings(&self.settings);
                            self.status_text = new_tr.status_language_changed().into();
                            if !self.evidence_running {
                                self.evidence_status = new_tr.evidence_idle().into();
                            }
                        }
                        if let Some(ref rel) = self.available_update {
                            let badge_lbl = tr.updates_available_badge(&rel.version);
                            if theme::primary_icon_button(ui, IconKind::QuickBolt, &badge_lbl).clicked() {
                                self.open_update_modal(ctx.input(|i| i.time));
                            }
                        }
                        theme::pill_badge(ui, &self.active_metric_pill(), palette::ACCENT_WINE_SOFT);
                    });
                });
            });

        // Main Workspace Canvas
        egui::CentralPanel::default()
            .frame(Frame::new().fill(palette::BG_VOID).inner_margin(Margin::same(16)))
            .show(ctx, |ui| {
                self.workspace_rect = ui.max_rect();
                if let Some((msg, is_error)) = self.alert_banner.clone() {
                    let mut dismiss = false;
                    let accent = if is_error { palette::DANGER } else { palette::SUCCESS };
                    let fill = Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 26);
                    let stroke = Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 140);
                    Frame::new()
                        .fill(fill)
                        .stroke(Stroke::new(1.0, stroke))
                        .corner_radius(CornerRadius::same(9))
                        .inner_margin(Margin::symmetric(12, 6))
                        .show(ui, |ui| {
                            theme::aligned_row(ui, 26.0, |ui| {
                                icons::paint_icon(
                                    ui,
                                    if is_error { IconKind::Warning } else { IconKind::Check },
                                    15.0,
                                    accent,
                                );
                                ui.add(
                                    egui::Label::new(RichText::new(&msg).size(12.5).color(Color32::WHITE)).truncate(),
                                )
                                .on_hover_text(&msg);
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if theme::small_icon_button(ui, IconKind::Close, palette::TEXT_SECONDARY).clicked() {
                                        dismiss = true;
                                    }
                                });
                            });
                        });
                    ui.add_space(8.0);
                    if dismiss {
                        self.alert_banner = None;
                    }
                }
                match self.tab {
                    ActiveTab::Programs => views::programs_view::show(self, ui),
                    ActiveTab::WinApps => views::apps_ext_view::show_winapps(self, ui),
                    ActiveTab::Extensions => views::apps_ext_view::show_extensions(self, ui),
                    ActiveTab::Traced => views::tracer_autorun_view::show_traced(self, ui),
                    ActiveTab::Autorun => views::tracer_autorun_view::show_autorun(self, ui),
                    ActiveTab::Junk => views::cleaners_view::show_junk(self, ui),
                    ActiveTab::Tracks => views::cleaners_view::show_tracks(self, ui),
                    ActiveTab::Evidence => views::privacy_shred_view::show_evidence(self, ui),
                    ActiveTab::Shredder => views::privacy_shred_view::show_shredder(self, ui),
                    ActiveTab::Tools => views::tools_backup_settings_view::show_tools(self, ui),
                    ActiveTab::Backups => views::tools_backup_settings_view::show_backups(self, ui),
                    ActiveTab::Settings => views::tools_backup_settings_view::show_settings(self, ui),
                }
            });

        // Synchronize confirm-modal transition timer BEFORE any base modal computes its scrim.
        self.sync_confirm_modal_state(ctx);

        // Revo-style 3-Step Uninstall Wizard (with Win11 Fluent motion)
        views::uninstall_wizard::show(self, ctx);

        // Compact Full-Width Leftover Review Modal (with Win11 Fluent motion)
        views::leftover_modal::show(self, ctx);

        // Program Properties & Personal Notes Modal (with Win11 Fluent motion)
        self.show_properties_modal(ctx);

        // Custom Program Groups Manager Modal (with Win11 Fluent motion)
        self.show_groups_modal(ctx);

        // Add Startup Entry Modal (with Win11 Fluent motion)
        self.show_add_autorun_modal(ctx);

        // GitHub Auto-Updater Modal (with Win11 Fluent motion)
        self.show_update_modal(ctx);

        // Safety Confirmation Dialog (with Win11 Fluent motion)
        self.show_confirm_modal(ctx);
    }
}

impl GhostApp {
    fn nav_section(&mut self, ui: &mut egui::Ui, heading: &str, items: &[(ActiveTab, IconKind, &str)]) {
        ui.add_space(6.0);
        ui.label(RichText::new(heading).size(10.5).strong().color(palette::TEXT_MUTED));
        ui.add_space(3.0);

        for &(tab, icon, label) in items {
            let active = self.tab == tab;
            let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::click());
            let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
            let hovered = resp.hovered();
            let p = ui.painter();

            let bg = if active {
                palette::BG_SELECTED
            } else if hovered {
                palette::BG_HOVER
            } else {
                Color32::TRANSPARENT
            };
            p.rect_filled(rect, CornerRadius::same(8), bg);
            if active {
                p.rect_stroke(
                    rect,
                    CornerRadius::same(8),
                    Stroke::new(1.0, Color32::from_rgb(122, 26, 58)),
                    StrokeKind::Inside,
                );
                let pill = Rect::from_min_max(
                    pos2(rect.left() + 3.0, rect.top() + 8.0),
                    pos2(rect.left() + 6.5, rect.bottom() - 8.0),
                );
                p.rect_filled(pill, CornerRadius::same(2), palette::ACCENT_WINE_BRIGHT);
            }

            let icon_col = if active {
                palette::ACCENT_WINE_SOFT
            } else if hovered {
                Color32::WHITE
            } else {
                palette::TEXT_MUTED
            };
            let icon_rect = Rect::from_center_size(pos2(rect.left() + 22.0, rect.center().y), vec2(15.0, 15.0));
            icons::paint_icon_in_rect(p, icon_rect, icon, icon_col);

            let text_col = if active {
                Color32::WHITE
            } else if hovered {
                palette::TEXT_PRIMARY
            } else {
                palette::TEXT_SECONDARY
            };
            p.text(
                pos2(rect.left() + 38.0, rect.center().y),
                Align2::LEFT_CENTER,
                label,
                egui::FontId::proportional(13.0),
                text_col,
            );

            if resp.clicked() {
                self.tab = tab;
                match tab {
                    ActiveTab::WinApps if !self.win_apps_loaded => self.spawn_load_winapps(),
                    ActiveTab::Extensions if !self.extensions_loaded => self.spawn_load_extensions(),
                    ActiveTab::Autorun if !self.autoruns_loaded => self.spawn_load_autoruns(),
                    ActiveTab::Junk if !self.junk_loaded => self.spawn_scan_junk(),
                    ActiveTab::Traced => self.traces = self.store.load_all_traces(),
                    ActiveTab::Backups => {
                        self.backups = self.store.load_backups();
                        self.history = self.store.load_history();
                    }
                    _ => {}
                }
            }
        }
    }

    fn sync_confirm_modal_state(&mut self, ctx: &egui::Context) {
        if let Some(ref pending) = self.confirm_dialog {
            let disc = std::mem::discriminant(pending);
            if !self.confirm_was_open || self.confirm_last_disc != Some(disc) {
                self.confirm_opened_at = ctx.input(|i| i.time);
                self.confirm_was_open = true;
                self.confirm_last_disc = Some(disc);
                ctx.memory_mut(|m| m.close_popup());
            }
        } else {
            self.confirm_was_open = false;
            self.confirm_opened_at = 0.0;
            self.confirm_last_disc = None;
        }
    }

    pub fn confirm_overlay_eased(&self, ctx: &egui::Context) -> f32 {
        if self.confirm_dialog.is_some() && self.confirm_opened_at > 0.0 {
            theme::modal_motion_progress(ctx, self.confirm_opened_at)
        } else {
            0.0
        }
    }

    fn show_properties_modal(&mut self, ctx: &egui::Context) {
        let Some(prog) = self.properties_program.clone() else {
            return;
        };
        if self.properties_opened_at <= 0.0 {
            self.properties_opened_at = ctx.input(|i| i.time);
        }

        let tr = self.tr();
        let eased = theme::modal_motion_progress(ctx, self.properties_opened_at);
        let backdrop_alpha = theme::modal_backdrop_alpha(eased, self.confirm_overlay_eased(ctx));
        let screen = ctx.screen_rect();
        let modal_w = (screen.width() - 100.0).clamp(500.0, 620.0);
        let title = tr.props_modal_title(&prog.display_name);
        let icon_tex = self.program_icons.get(&prog.registry_key_path).and_then(|o| o.as_ref()).cloned();
        let confirm_open = self.confirm_dialog.is_some();

        let mut close_clicked = false;
        let mut save_note = false;
        let mut open_reg = false;
        let mut open_dir = false;
        let mut open_web = false;
        let mut search_web = false;

        let modal_resp = theme::show_modal_dialog(
            ctx,
            theme::ModalConfig {
                id_salt: "ghost_program_properties_modal",
                title: &title,
                order: egui::Order::Middle,
                width: modal_w,
                fixed_height: None,
                anchor_rect: Some(self.workspace_rect),
                eased_t: eased,
                backdrop_alpha,
                closable: true,
                close_enabled: !confirm_open,
                accent_stroke: None,
            },
            |ui| {
                let inner_w = ui.available_width().max(460.0);
                ui.add_space(2.0);

                // Identity header
                Frame::new()
                    .fill(palette::BG_ELEVATED)
                    .stroke(Stroke::new(1.0, palette::BORDER_STRONG))
                    .corner_radius(CornerRadius::same(9))
                    .inner_margin(Margin::same(10))
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        theme::aligned_row(ui, 40.0, |ui| {
                            if let Some(ref tex) = icon_tex {
                                ui.add(egui::Image::new(tex).fit_to_exact_size(vec2(34.0, 34.0)));
                            } else {
                                theme::paint_fallback_app_icon(ui, prog.display_name.chars().next().unwrap_or('A'), 34.0);
                            }
                            ui.add_space(6.0);
                            ui.vertical(|ui| {
                                ui.horizontal(|ui| {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(&prog.display_name).strong().size(14.5).color(Color32::WHITE),
                                        )
                                        .truncate(),
                                    );
                                    if prog.is_broken_entry {
                                        theme::pill_badge(ui, tr.badge_broken(), palette::WARNING);
                                    }
                                });
                                let subtitle = format!(
                                    "{} • {} • {}",
                                    if prog.publisher.is_empty() { "—" } else { &prog.publisher },
                                    prog.size_display(),
                                    prog.arch_display()
                                );
                                ui.label(RichText::new(subtitle).size(11.5).color(palette::TEXT_SECONDARY));
                            });
                        });
                    });

                ui.add_space(8.0);

                // Metadata grid (compact read-only row height so modal fits comfortably at 1040x660)
                theme::card_frame().inner_margin(Margin::same(10)).show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.spacing_mut().interact_size.y = 18.0;
                    egui::Grid::new("props_meta_grid")
                        .num_columns(2)
                        .spacing([12.0, 4.0])
                        .show(ui, |ui| {
                            // Account for card_frame margins (22px) + widest PT-BR label (~165px) + gap (12px)
                            let val_w = (inner_w - 205.0).max(240.0);
                            let rows: [(&str, &str); 9] = [
                                (tr.props_field_publisher(), if prog.publisher.is_empty() { "—" } else { &prog.publisher }),
                                (tr.props_field_version(), if prog.version.is_empty() { "—" } else { &prog.version }),
                                (tr.props_field_install_date(), prog.install_date.as_deref().unwrap_or("—")),
                                (tr.props_field_size(), &prog.size_display()),
                                (tr.props_field_location(), if prog.install_location.is_empty() { "—" } else { &prog.install_location }),
                                (tr.props_field_uninstall(), if prog.uninstall_string.is_empty() { "—" } else { &prog.uninstall_string }),
                                (tr.props_field_modify(), if prog.modify_path.is_empty() { "—" } else { &prog.modify_path }),
                                (tr.props_field_registry(), if prog.registry_key_path.is_empty() { "—" } else { &prog.registry_key_path }),
                                (tr.props_field_website(), if prog.url_info_about.is_empty() { "—" } else { &prog.url_info_about }),
                            ];
                            for (lbl, val) in rows {
                                ui.label(RichText::new(lbl).size(11.5).color(palette::TEXT_MUTED));
                                ui.allocate_ui(vec2(val_w, 18.0), |ui| {
                                    let resp = ui.add(
                                        egui::Label::new(RichText::new(val).size(11.5).color(palette::TEXT_PRIMARY))
                                            .truncate(),
                                    );
                                    if val != "—" {
                                        resp.on_hover_text(val);
                                    }
                                });
                                ui.end_row();
                            }
                        });
                });

                ui.add_space(8.0);

                // Personal Note editor
                theme::card_frame().inner_margin(Margin::same(10)).show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.label(RichText::new(tr.props_field_notes()).strong().size(12.0).color(palette::ACCENT_WINE_SOFT));
                    ui.add_space(4.0);
                    theme::aligned_row(ui, theme::CONTROL_HEIGHT, |ui| {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if theme::violet_icon_button(ui, IconKind::Check, tr.props_btn_save_note()).clicked() {
                                save_note = true;
                            }
                            let edit_w = ui.available_width().max(180.0);
                            ui.add(
                                egui::TextEdit::singleline(&mut self.properties_note_buf)
                                    .hint_text(tr.props_notes_hint())
                                    .desired_width(edit_w)
                                    .min_size(vec2(edit_w, theme::CONTROL_HEIGHT))
                                    .vertical_align(Align::Center),
                            );
                        });
                    });
                });

                let has_quick_links = !prog.registry_key_path.is_empty()
                    || !prog.install_location.is_empty()
                    || !prog.url_info_about.is_empty();
                if has_quick_links {
                    ui.add_space(8.0);
                    theme::aligned_row(ui, theme::CONTROL_HEIGHT, |ui| {
                        if !prog.registry_key_path.is_empty()
                            && theme::icon_button(ui, IconKind::Tools, tr.ctx_open_in_regedit(), Some(palette::ACCENT_VIOLET_SOFT)).clicked()
                        {
                            open_reg = true;
                        }
                        if !prog.install_location.is_empty()
                            && theme::icon_button(ui, IconKind::Folder, tr.open_folder(), None).clicked()
                        {
                            open_dir = true;
                        }
                        if !prog.url_info_about.is_empty()
                            && theme::icon_button(ui, IconKind::ExternalLink, tr.ctx_open_website(), None).clicked()
                        {
                            open_web = true;
                        }
                    });
                }

                ui.add_space(8.0);
                theme::aligned_row(ui, theme::CONTROL_HEIGHT, |ui| {
                    if theme::secondary_button(ui, tr.ctx_search_online()).clicked() {
                        search_web = true;
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if theme::secondary_button(ui, tr.btn_close()).clicked() {
                            close_clicked = true;
                        }
                    });
                });
            },
        );

        if modal_resp.close_clicked || close_clicked {
            self.properties_program = None;
            self.properties_opened_at = 0.0;
        }
        if save_note {
            let trimmed = self.properties_note_buf.trim().to_string();
            if trimmed.is_empty() {
                self.settings.program_notes.remove(&prog.display_name);
            } else {
                self.settings.program_notes.insert(prog.display_name.clone(), trimmed);
            }
            let _ = self.store.save_settings(&self.settings);
            self.status_text = tr.status_note_saved(&prog.display_name);
        }
        if open_reg {
            let (_, msg) = system_tools::open_in_regedit(&prog.registry_key_path);
            self.status_text = msg;
        }
        if open_dir {
            system_tools::open_in_explorer(&prog.install_location, false);
        }
        if open_web {
            system_tools::open_url(&prog.url_info_about);
        }
        if search_web {
            system_tools::open_web_search(&prog.display_name);
        }
    }

    fn show_groups_modal(&mut self, ctx: &egui::Context) {
        if !self.groups_modal_open {
            return;
        }
        if self.groups_modal_opened_at <= 0.0 {
            self.groups_modal_opened_at = ctx.input(|i| i.time);
        }
        let tr = self.tr();
        let eased = theme::modal_motion_progress(ctx, self.groups_modal_opened_at);
        let backdrop_alpha = theme::modal_backdrop_alpha(eased, self.confirm_overlay_eased(ctx));
        let screen = ctx.screen_rect();
        let modal_w = (screen.width() - 120.0).clamp(420.0, 500.0);
        let confirm_open = self.confirm_dialog.is_some();

        let mut close_clicked = false;
        let mut add_group = false;
        let mut remove_group: Option<String> = None;

        let modal_resp = theme::show_modal_dialog(
            ctx,
            theme::ModalConfig {
                id_salt: "ghost_groups_manager_modal",
                title: tr.groups_modal_title(),
                order: egui::Order::Middle,
                width: modal_w,
                fixed_height: None,
                anchor_rect: Some(self.workspace_rect),
                eased_t: eased,
                backdrop_alpha,
                closable: true,
                close_enabled: !confirm_open,
                accent_stroke: None,
            },
            |ui| {
                ui.add_space(2.0);
                ui.label(RichText::new(tr.groups_desc()).size(12.0).color(palette::TEXT_SECONDARY));
                ui.add_space(8.0);

                theme::aligned_row(ui, theme::CONTROL_HEIGHT, |ui| {
                    let edit_w = (ui.available_width() - 96.0).max(180.0);
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut self.new_group_input)
                            .hint_text(tr.groups_new_hint())
                            .desired_width(edit_w)
                            .min_size(vec2(edit_w, theme::CONTROL_HEIGHT))
                            .vertical_align(Align::Center),
                    );
                    if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        add_group = true;
                    }
                    if theme::primary_icon_button(ui, IconKind::Plus, tr.exclusions_btn_add()).clicked() {
                        add_group = true;
                    }
                });

                ui.add_space(8.0);
                theme::card_frame().inner_margin(Margin::same(10)).show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    if self.settings.custom_group_names.is_empty() {
                        ui.label(RichText::new(tr.groups_empty()).size(12.0).color(palette::TEXT_MUTED));
                    } else {
                        egui::ScrollArea::vertical().max_height(190.0).show(ui, |ui| {
                            let groups = self.settings.custom_group_names.clone();
                            for grp in groups {
                                let count = self
                                    .settings
                                    .custom_program_groups
                                    .values()
                                    .filter(|v| v.eq_ignore_ascii_case(&grp))
                                    .count();
                                theme::aligned_row(ui, 28.0, |ui| {
                                    ui.label(RichText::new(&grp).strong().color(Color32::WHITE));
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if theme::small_icon_button(ui, IconKind::Close, palette::DANGER).clicked() {
                                            remove_group = Some(grp.clone());
                                        }
                                        theme::pill_badge(
                                            ui,
                                            &tr.groups_members_count(count),
                                            palette::ACCENT_VIOLET_SOFT,
                                        );
                                    });
                                });
                            }
                        });
                    }
                });

                ui.add_space(10.0);
                theme::aligned_row(ui, theme::CONTROL_HEIGHT, |ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if theme::secondary_button(ui, tr.btn_close()).clicked() {
                            close_clicked = true;
                        }
                    });
                });
            },
        );

        if modal_resp.close_clicked || close_clicked {
            self.groups_modal_open = false;
            self.groups_modal_opened_at = 0.0;
        }
        if add_group {
            let trimmed = self.new_group_input.trim().to_string();
            if !trimmed.is_empty()
                && !self
                    .settings
                    .custom_group_names
                    .iter()
                    .any(|g| g.eq_ignore_ascii_case(&trimmed))
            {
                self.settings.custom_group_names.push(trimmed);
                let _ = self.store.save_settings(&self.settings);
                self.new_group_input.clear();
            }
        }
        if let Some(grp) = remove_group {
            self.settings.custom_group_names.retain(|g| !g.eq_ignore_ascii_case(&grp));
            self.settings.custom_program_groups.retain(|_, v| !v.eq_ignore_ascii_case(&grp));
            for p in &mut self.programs {
                if p.category.eq_ignore_ascii_case(&grp) {
                    p.category = programs::classify_program(&p.display_name, &p.publisher, &p.install_location);
                }
            }
            if self.program_category.eq_ignore_ascii_case(&grp) {
                self.program_category = "All Categories".into();
            }
            let _ = self.store.save_settings(&self.settings);
        }
    }

    fn show_add_autorun_modal(&mut self, ctx: &egui::Context) {
        if !self.add_autorun_open {
            return;
        }
        if self.add_autorun_opened_at <= 0.0 {
            self.add_autorun_opened_at = ctx.input(|i| i.time);
        }
        let tr = self.tr();
        let eased = theme::modal_motion_progress(ctx, self.add_autorun_opened_at);
        let backdrop_alpha = theme::modal_backdrop_alpha(eased, self.confirm_overlay_eased(ctx));
        let screen = ctx.screen_rect();
        let modal_w = (screen.width() - 120.0).clamp(440.0, 520.0);
        let confirm_open = self.confirm_dialog.is_some();

        let mut cancel = false;
        let mut submit = false;

        let modal_resp = theme::show_modal_dialog(
            ctx,
            theme::ModalConfig {
                id_salt: "ghost_add_autorun_modal",
                title: tr.add_autorun_modal_title(),
                order: egui::Order::Middle,
                width: modal_w,
                fixed_height: None,
                anchor_rect: Some(self.workspace_rect),
                eased_t: eased,
                backdrop_alpha,
                closable: true,
                close_enabled: !confirm_open,
                accent_stroke: None,
            },
            |ui| {
                let inner_w = ui.available_width().max(380.0);
                ui.add_space(2.0);

                ui.label(RichText::new(tr.add_autorun_name_label()).size(12.0).color(palette::TEXT_SECONDARY));
                ui.add(
                    egui::TextEdit::singleline(&mut self.add_autorun_name)
                        .desired_width(inner_w)
                        .min_size(vec2(inner_w, theme::CONTROL_HEIGHT))
                        .vertical_align(Align::Center),
                );
                ui.add_space(8.0);

                ui.label(RichText::new(tr.add_autorun_exe_label()).size(12.0).color(palette::TEXT_SECONDARY));
                theme::aligned_row(ui, theme::CONTROL_HEIGHT, |ui| {
                    let edit_w = (ui.available_width() - 96.0).max(180.0);
                    ui.add(
                        egui::TextEdit::singleline(&mut self.add_autorun_exe)
                            .desired_width(edit_w)
                            .min_size(vec2(edit_w, theme::CONTROL_HEIGHT))
                            .vertical_align(Align::Center),
                    );
                    if theme::icon_button(ui, IconKind::Folder, tr.browse(), None).clicked() {
                        if let Some(file) = rfd::FileDialog::new()
                            .add_filter("Executables", &["exe", "bat", "cmd", "lnk"])
                            .pick_file()
                        {
                            self.add_autorun_exe = file.to_string_lossy().to_string();
                            if self.add_autorun_name.trim().is_empty() {
                                self.add_autorun_name = file
                                    .file_stem()
                                    .map(|s| s.to_string_lossy().to_string())
                                    .unwrap_or_default();
                            }
                        }
                    }
                });
                ui.add_space(8.0);

                ui.label(RichText::new(tr.add_autorun_args_label()).size(12.0).color(palette::TEXT_SECONDARY));
                ui.add(
                    egui::TextEdit::singleline(&mut self.add_autorun_args)
                        .desired_width(inner_w)
                        .min_size(vec2(inner_w, theme::CONTROL_HEIGHT))
                        .vertical_align(Align::Center),
                );
                ui.add_space(8.0);

                ui.add_enabled_ui(self.is_admin, |ui| {
                    theme::fluent_checkbox(ui, &mut self.add_autorun_all_users, tr.add_autorun_all_users());
                });

                ui.add_space(12.0);
                theme::aligned_row(ui, theme::CONTROL_HEIGHT, |ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let can_add = !self.add_autorun_name.trim().is_empty()
                            && !self.add_autorun_exe.trim().is_empty();
                        ui.add_enabled_ui(can_add, |ui| {
                            if theme::primary_icon_button(ui, IconKind::Plus, tr.exclusions_btn_add()).clicked() {
                                submit = true;
                            }
                        });
                        if theme::secondary_button(ui, tr.btn_cancel()).clicked() {
                            cancel = true;
                        }
                    });
                });
            },
        );

        if modal_resp.close_clicked || cancel {
            self.add_autorun_open = false;
            self.add_autorun_opened_at = 0.0;
        }
        if submit {
            let exe = self.add_autorun_exe.trim().trim_matches('"');
            let args = self.add_autorun_args.trim();
            let cmd = if args.is_empty() {
                format!("\"{exe}\"")
            } else {
                format!("\"{exe}\" {args}")
            };
            let (ok, msg) = autorun::add_autorun_entry(
                self.add_autorun_name.trim(),
                &cmd,
                self.add_autorun_all_users && self.is_admin,
            );
            self.status_text = msg;
            if ok {
                self.add_autorun_name.clear();
                self.add_autorun_exe.clear();
                self.add_autorun_args.clear();
                self.add_autorun_open = false;
                self.add_autorun_opened_at = 0.0;
                self.spawn_load_autoruns();
            }
        }
    }

    fn show_update_modal(&mut self, ctx: &egui::Context) {
        if !self.update_modal_open {
            return;
        }
        let Some(rel) = self.available_update.clone() else {
            self.update_modal_open = false;
            self.update_modal_opened_at = 0.0;
            return;
        };
        if self.update_modal_opened_at <= 0.0 {
            self.update_modal_opened_at = ctx.input(|i| i.time);
        }

        let tr = self.tr();
        let eased = theme::modal_motion_progress(ctx, self.update_modal_opened_at);
        let backdrop_alpha = theme::modal_backdrop_alpha(eased, self.confirm_overlay_eased(ctx));
        let screen = ctx.screen_rect();
        let modal_w = (screen.width() - 120.0).clamp(480.0, 560.0);
        let title = tr.updates_modal_title(&rel.version);
        let confirm_open = self.confirm_dialog.is_some();

        let mut close_clicked = false;
        let mut install_clicked = false;
        let mut github_clicked = false;

        let modal_resp = theme::show_modal_dialog(
            ctx,
            theme::ModalConfig {
                id_salt: "ghost_auto_update_modal",
                title: &title,
                order: egui::Order::Middle,
                width: modal_w,
                fixed_height: None,
                anchor_rect: Some(self.workspace_rect),
                eased_t: eased,
                backdrop_alpha,
                closable: true,
                close_enabled: !self.update_downloading && !confirm_open,
                accent_stroke: None,
            },
            |ui| {
                ui.add_space(2.0);

                // Version & size transition banner
                Frame::new()
                    .fill(palette::BG_ELEVATED)
                    .stroke(Stroke::new(1.0, palette::BORDER_WINE_GLOW))
                    .corner_radius(CornerRadius::same(9))
                    .inner_margin(Margin::same(10))
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        theme::aligned_row(ui, 26.0, |ui| {
                            icons::paint_icon(ui, IconKind::QuickBolt, 16.0, palette::ACCENT_WINE_SOFT);
                            let sz = if rel.asset_size_bytes > 0 {
                                format_bytes(rel.asset_size_bytes)
                            } else {
                                "~3.7 MB".into()
                            };
                            ui.label(
                                RichText::new(tr.updates_version_transition(updater::CURRENT_VERSION, &rel.version, &sz))
                                    .strong()
                                    .size(13.0)
                                    .color(Color32::WHITE),
                            );
                        });
                        ui.add_space(4.0);
                        ui.label(RichText::new(tr.updates_sha256_note()).size(11.5).color(palette::TEXT_SECONDARY));
                    });

                ui.add_space(8.0);

                // Scrollable release notes card
                theme::card_frame().inner_margin(Margin::same(10)).show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    egui::ScrollArea::vertical().max_height(180.0).show(ui, |ui| {
                        let notes = if rel.notes.trim().is_empty() {
                            tr.updates_notes_empty()
                        } else {
                            rel.notes.trim()
                        };
                        ui.label(RichText::new(notes).size(12.0).color(palette::TEXT_PRIMARY));
                    });
                });

                if self.update_downloading {
                    ui.add_space(8.0);
                    theme::aligned_row(ui, 24.0, |ui| {
                        ui.add(egui::Spinner::new().size(14.0).color(palette::ACCENT_WINE_BRIGHT));
                        ui.label(
                            RichText::new(tr.updates_downloading(self.update_download_pct))
                                .size(12.0)
                                .color(palette::ACCENT_WINE_SOFT),
                        );
                    });
                    ui.add(
                        egui::ProgressBar::new((self.update_download_pct / 100.0).clamp(0.0, 1.0))
                            .desired_width(ui.available_width())
                            .show_percentage(),
                    );
                }

                ui.add_space(10.0);
                theme::aligned_row(ui, theme::CONTROL_HEIGHT, |ui| {
                    if theme::icon_button(ui, IconKind::ExternalLink, tr.updates_btn_release_notes(), None).clicked() {
                        github_clicked = true;
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.add_enabled_ui(!self.update_downloading, |ui| {
                            if theme::primary_icon_button(ui, IconKind::QuickBolt, tr.updates_btn_install()).clicked() {
                                install_clicked = true;
                            }
                            if theme::secondary_button(ui, tr.updates_btn_later()).clicked() {
                                close_clicked = true;
                            }
                        });
                    });
                });
            },
        );

        if (modal_resp.close_clicked || close_clicked) && !self.update_downloading {
            self.update_modal_open = false;
            self.update_modal_opened_at = 0.0;
        }
        if github_clicked {
            use std::os::windows::process::CommandExt;
            let _ = std::process::Command::new("cmd")
                .args(["/C", "start", "", &rel.html_url])
                .creation_flags(win32::CREATE_NO_WINDOW)
                .spawn();
        }
        if install_clicked {
            self.spawn_download_and_apply_update();
        }
    }

    fn show_confirm_modal(&mut self, ctx: &egui::Context) {
        let Some(ref pending) = self.confirm_dialog else {
            return;
        };

        let eased = theme::modal_motion_progress(ctx, self.confirm_opened_at);
        let backdrop_alpha = theme::modal_backdrop_alpha(eased, 0.0);
        let screen = ctx.screen_rect();
        let anchor = if self.workspace_rect.is_finite()
            && self.workspace_rect.width() > 200.0
            && self.workspace_rect.height() > 160.0
        {
            self.workspace_rect
        } else {
            screen
        };
        let modal_w = (anchor.width() - 80.0).clamp(380.0, 460.0);

        let tr = self.tr();
        let (title, body, danger) = match pending {
            ConfirmAction::BatchUninstall { programs } => (
                tr.confirm_batch_title(),
                tr.confirm_batch_body(programs.len()),
                true,
            ),
            ConfirmAction::RemoveBrokenEntry { program } => {
                let needs_uac = !self.is_admin
                    && program.registry_key_path.to_ascii_uppercase().starts_with("HKLM\\");
                (
                    tr.confirm_remove_broken_title(),
                    tr.confirm_remove_broken_body(&program.display_name, needs_uac),
                    true,
                )
            }
            ConfirmAction::CleanAllBrokenEntries { programs } => {
                let needs_uac = !self.is_admin
                    && programs
                        .iter()
                        .any(|p| p.registry_key_path.to_ascii_uppercase().starts_with("HKLM\\"));
                (
                    tr.confirm_clean_all_broken_title(),
                    tr.confirm_clean_all_broken_body(programs.len(), needs_uac),
                    true,
                )
            }
            ConfirmAction::RemoveWinApp { app, .. } => (
                tr.confirm_winapp_title(),
                tr.confirm_winapp_body(&app.name, &app.package_full_name),
                true,
            ),
            ConfirmAction::BatchRemoveWinApps { apps, .. } => (
                tr.confirm_batch_winapps_title(),
                tr.confirm_batch_winapps_body(apps.len()),
                true,
            ),
            ConfirmAction::RemoveExtension { ext } => (
                tr.confirm_ext_title(),
                tr.confirm_ext_body(&ext.name, &ext.browser, &ext.profile),
                true,
            ),
            ConfirmAction::DeleteAutorun { entry } => (
                tr.confirm_autorun_title(),
                tr.confirm_autorun_body(&entry.name),
                true,
            ),
            ConfirmAction::DeleteScheduledTask { task } => (
                tr.confirm_delete_task_title(),
                tr.confirm_delete_task_body(&task.task_name),
                true,
            ),
            ConfirmAction::CleanJunk => {
                let count = self.junk_items.iter().filter(|i| i.selected).count();
                let bytes: u64 = self.junk_items.iter().filter(|i| i.selected).map(|i| i.size_bytes).sum();
                (
                    tr.confirm_junk_title(),
                    tr.confirm_junk_body_detailed(
                        count,
                        &format_bytes(bytes),
                        self.junk_permanent_delete,
                        self.junk_empty_recycle_bin,
                    ),
                    true,
                )
            }
            ConfirmAction::CleanTracks => {
                let count = self.track_items.iter().filter(|i| i.selected).count();
                (tr.confirm_tracks_title(), tr.confirm_tracks_body(count), true)
            }
            ConfirmAction::DeleteLeftovers => {
                let mut reg_count = 0usize;
                let mut fs_count = 0usize;
                let mut needs_uac = false;
                for item in self.leftover_modal.items.iter().filter(|i| i.selected) {
                    match item.kind {
                        LeftoverKind::RegistryKey | LeftoverKind::RegistryValue => {
                            reg_count += 1;
                        }
                        LeftoverKind::File | LeftoverKind::Folder => {
                            fs_count += 1;
                        }
                    }
                    if !self.is_admin && leftovers::leftover_requires_elevation(item) {
                        needs_uac = true;
                    }
                }
                (
                    tr.confirm_leftovers_title(),
                    tr.confirm_leftovers_body_detailed(
                        reg_count,
                        fs_count,
                        self.leftover_modal.send_to_recycle_bin,
                        needs_uac,
                    ),
                    true,
                )
            }
            ConfirmAction::StartEvidenceWipe => (
                tr.confirm_evidence_title(),
                tr.confirm_evidence_body().to_string(),
                true,
            ),
            ConfirmAction::ExecuteShred => (
                tr.confirm_shred_title(),
                tr.confirm_shred_body(self.shred_queue.len(), self.shred_algo),
                true,
            ),
            ConfirmAction::UninstallSelf => (
                tr.confirm_uninstall_self_title(),
                tr.confirm_uninstall_self_body().to_string(),
                true,
            ),
        };

        let mut confirmed = false;
        let mut canceled = false;

        theme::show_modal_dialog(
            ctx,
            theme::ModalConfig {
                id_salt: "ghost_confirm_modal",
                title,
                order: egui::Order::Foreground,
                width: modal_w,
                fixed_height: None,
                anchor_rect: Some(self.workspace_rect),
                eased_t: eased,
                backdrop_alpha,
                closable: false,
                close_enabled: false,
                accent_stroke: danger.then_some(palette::ACCENT_WINE_BRIGHT),
            },
            |ui| {
                ui.add_space(6.0);
                ui.horizontal_top(|ui| {
                    if danger {
                        icons::paint_icon(ui, IconKind::Warning, 22.0, palette::ACCENT_WINE_BRIGHT);
                        ui.add_space(6.0);
                    }
                    ui.add(egui::Label::new(RichText::new(body).color(palette::TEXT_PRIMARY)).wrap());
                });
                ui.add_space(18.0);
                theme::aligned_row(ui, theme::CONTROL_HEIGHT, |ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let go = if danger {
                            theme::danger_button(ui, tr.btn_confirm())
                        } else {
                            theme::primary_button(ui, tr.btn_proceed())
                        };
                        if go.clicked() {
                            confirmed = true;
                        }
                        if theme::secondary_button(ui, tr.btn_cancel()).clicked() {
                            canceled = true;
                        }
                    });
                });
            },
        );

        if confirmed {
            if let Some(action) = self.confirm_dialog.take() {
                self.confirm_was_open = false;
                self.confirm_opened_at = 0.0;
                self.confirm_last_disc = None;
                self.execute_confirmed_action(action);
            }
        } else if canceled {
            self.confirm_dialog = None;
            self.confirm_was_open = false;
            self.confirm_opened_at = 0.0;
            self.confirm_last_disc = None;
        }
    }
}

fn format_leftover_error(res: &OperationResult, tr: Tr) -> String {
    match res.errors.first() {
        Some(first_err) => format!("{} — {} {}", res.message, tr.leftovers_error_prefix(), first_err),
        None => res.message.clone(),
    }
}

fn error_mentions_path(err_lower: &str, path_lower: &str) -> bool {
    let Some(pos) = err_lower.find(path_lower) else {
        return false;
    };
    let after = err_lower.as_bytes().get(pos + path_lower.len()).copied();
    matches!(
        after,
        None | Some(b' ') | Some(b'(') | Some(b')') | Some(b';') | Some(b',') | Some(b'\n') | Some(b'\r')
    )
}

fn retain_failed_or_unselected_leftovers(
    items: Vec<LeftoverItem>,
    res: &OperationResult,
) -> Vec<LeftoverItem> {
    if res.items_failed == 0 {
        return Vec::new();
    }
    if !res.failed_paths.is_empty() {
        let failed_set: std::collections::HashSet<String> = res
            .failed_paths
            .iter()
            .map(|p| p.trim().to_ascii_lowercase())
            .collect();
        return items
            .into_iter()
            .filter(|it| {
                !it.selected || failed_set.contains(&it.path.trim().to_ascii_lowercase())
            })
            .collect();
    }
    let lower_errors: Vec<String> = res.errors.iter().map(|e| e.to_ascii_lowercase()).collect();
    let matched_any = items.iter().any(|it| {
        if !it.selected {
            return false;
        }
        let lp = it.path.to_ascii_lowercase();
        lower_errors.iter().any(|e| error_mentions_path(e, &lp))
    });
    items
        .into_iter()
        .filter(|it| {
            if !it.selected {
                return true;
            }
            if matched_any {
                let lp = it.path.to_ascii_lowercase();
                lower_errors.iter().any(|e| error_mentions_path(e, &lp))
            } else {
                match it.kind {
                    LeftoverKind::File | LeftoverKind::Folder => {
                        std::path::Path::new(&it.path).exists()
                    }
                    LeftoverKind::RegistryKey | LeftoverKind::RegistryValue => true,
                }
            }
        })
        .collect()
}

fn sidebar_action_button(
    ui: &mut egui::Ui,
    icon: IconKind,
    label: &str,
    fill: Color32,
    border: Color32,
    text_col: Color32,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::click());
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let bg = if resp.hovered() {
            if fill == palette::ACCENT_WINE {
                palette::ACCENT_WINE_BRIGHT
            } else {
                palette::BG_HOVER
            }
        } else {
            fill
        };
        p.rect_filled(rect, CornerRadius::same(8), bg);
        p.rect_stroke(rect, CornerRadius::same(8), Stroke::new(1.0, border), StrokeKind::Inside);

        let galley = p.layout_no_wrap(label.to_owned(), egui::FontId::proportional(12.5), Color32::PLACEHOLDER);
        let content_w = 14.0 + 7.0 + galley.size().x;
        let x0 = rect.center().x - content_w * 0.5;
        let icon_rect = Rect::from_min_size(pos2(x0, rect.center().y - 7.0), vec2(14.0, 14.0));
        icons::paint_icon_in_rect(p, icon_rect, icon, text_col);
        p.galley_with_override_text_color(
            pos2(x0 + 21.0, rect.center().y - galley.size().y * 0.5),
            galley,
            text_col,
        );
    }
    resp
}
