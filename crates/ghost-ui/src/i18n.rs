use ghost_core::models::{
    ConfidenceLevel, Language, LeftoverKind, ScanMode, ShredAlgorithm, TrackCategory,
};

/// Bilingual localization catalog for Ghost Uninstaller (`Language::En` & `Language::PtBr`).
///
/// Every user-visible string across navigation, toolbars, tables, modals, Hunter Mode,
/// Windows Tools, settings, and confirmation dialogs is centralized here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tr(pub Language);

#[allow(dead_code)]
impl Tr {
    #[inline]
    pub const fn new(lang: Language) -> Self {
        Self(lang)
    }

    #[inline]
    pub const fn is_pt(&self) -> bool {
        matches!(self.0, Language::PtBr)
    }

    #[inline]
    fn pick(&self, en: &'static str, pt: &'static str) -> &'static str {
        match self.0 {
            Language::En => en,
            Language::PtBr => pt,
        }
    }

    // -------------------------------------------------------------------------
    // Global Brand, Chrome, Header & Footer
    // -------------------------------------------------------------------------

    pub fn brand_subtitle(&self) -> &'static str {
        self.pick("UNINSTALLER • WIN11", "DESINSTALADOR • WIN11")
    }

    pub fn footer_copyright(&self) -> &'static str {
        self.pick(
            concat!("Ghost Uninstaller v", env!("CARGO_PKG_VERSION"), " • MIT Open Source"),
            concat!("Ghost Uninstaller v", env!("CARGO_PKG_VERSION"), " • Código Aberto MIT"),
        )
    }

    pub fn status_ready(&self) -> &'static str {
        self.pick("Ready.", "Pronto.")
    }

    pub fn refresh(&self) -> &'static str {
        self.pick("Refresh", "Atualizar")
    }

    pub fn admin_active(&self) -> &'static str {
        self.pick("Administrator Active", "Administrador Ativo")
    }

    pub fn elevate_uac(&self) -> &'static str {
        self.pick("Standard User • Elevate UAC", "Usuário Padrão • Elevar UAC")
    }

    pub fn uac_canceled(&self) -> &'static str {
        self.pick("UAC elevation canceled.", "Elevação UAC cancelada.")
    }

    pub fn launch_hunter_mode(&self) -> &'static str {
        self.pick("Launch Hunter Mode", "Iniciar Modo Caçador")
    }

    pub fn close_hunter_mode(&self) -> &'static str {
        self.pick("Close Hunter Mode", "Fechar Modo Caçador")
    }

    // -------------------------------------------------------------------------
    // Sidebar Sections & All 12 Navigation Tabs
    // -------------------------------------------------------------------------

    pub fn sec_uninstaller(&self) -> &'static str {
        self.pick("UNINSTALLER", "DESINSTALADOR")
    }

    pub fn sec_clean_privacy(&self) -> &'static str {
        self.pick("CLEAN & PRIVACY", "LIMPEZA E PRIVACIDADE")
    }

    pub fn sec_system(&self) -> &'static str {
        self.pick("SYSTEM", "SISTEMA")
    }

    pub fn nav_programs(&self) -> &'static str {
        self.pick("All Programs", "Todos os Programas")
    }

    pub fn nav_winapps(&self) -> &'static str {
        self.pick("Windows Apps", "Apps do Windows")
    }

    pub fn nav_extensions(&self) -> &'static str {
        self.pick("Browser Extensions", "Extensões")
    }

    pub fn nav_traced(&self) -> &'static str {
        self.pick("Traced Programs", "Programas Rastreados")
    }

    pub fn nav_autorun(&self) -> &'static str {
        self.pick("Autorun Manager", "Inicialização")
    }

    pub fn nav_junk(&self) -> &'static str {
        self.pick("Junk Files Cleaner", "Arquivos Inúteis")
    }

    pub fn nav_tracks(&self) -> &'static str {
        self.pick("Tracks Cleaner", "Limpeza de Rastros")
    }

    pub fn nav_evidence(&self) -> &'static str {
        self.pick("Evidence Remover", "Limpar Espaço Livre")
    }

    pub fn nav_shredder(&self) -> &'static str {
        self.pick("Unrecoverable Delete", "Triturar Arquivos")
    }

    pub fn nav_tools(&self) -> &'static str {
        self.pick("Windows Tools", "Ferramentas Windows")
    }

    pub fn nav_backups(&self) -> &'static str {
        self.pick("Backups & History", "Backups e Histórico")
    }

    pub fn nav_settings(&self) -> &'static str {
        self.pick("Settings", "Configurações")
    }

    // Tab Titles & Subtitles

    pub fn title_programs(&self) -> &'static str {
        self.pick("All Programs", "Todos os Programas")
    }

    pub fn sub_programs(&self) -> &'static str {
        self.pick(
            "Uninstall Win32/MSI apps, inspect icons & sizes, and sweep residual traces.",
            "Desinstale apps Win32/MSI, inspecione ícones e tamanhos e remova vestígios residuais.",
        )
    }

    pub fn title_winapps(&self) -> &'static str {
        self.pick("Windows Apps (UWP / MSIX)", "Apps do Windows (UWP / MSIX)")
    }

    pub fn sub_winapps(&self) -> &'static str {
        self.pick(
            "Inspect and remove Microsoft Store and pre-installed Appx packages.",
            "Inspecione e remova pacotes Appx pré-instalados e da Microsoft Store.",
        )
    }

    pub fn title_extensions(&self) -> &'static str {
        self.pick("Browser Extensions", "Extensões de Navegador")
    }

    pub fn sub_extensions(&self) -> &'static str {
        self.pick(
            "Audit and remove extensions across Chrome, Edge, Brave, Opera, Vivaldi, and Firefox.",
            "Audite e remova extensões do Chrome, Edge, Brave, Opera, Vivaldi e Firefox.",
        )
    }

    pub fn title_traced(&self) -> &'static str {
        self.pick("Traced Programs", "Programas Rastreados")
    }

    pub fn sub_traced(&self) -> &'static str {
        self.pick(
            "User-mode pre/post Registry & FS snapshot installation monitor — zero kernel drivers.",
            "Monitor de instalação em modo usuário (snapshot de Registro e disco) — sem drivers de kernel.",
        )
    }

    pub fn title_autorun(&self) -> &'static str {
        self.pick("Autorun Manager", "Gerenciador de Inicialização")
    }

    pub fn sub_autorun(&self) -> &'static str {
        self.pick(
            "Manage Windows startup registry keys and folders natively via StartupApproved.",
            "Gerencie chaves de Registro e pastas de inicialização nativamente via StartupApproved.",
        )
    }

    pub fn title_junk(&self) -> &'static str {
        self.pick("Junk Files Cleaner", "Limpeza de Arquivos Inúteis")
    }

    pub fn sub_junk(&self) -> &'static str {
        self.pick(
            "Find and wipe temporary clutter, crash dumps, shader caches, and update caches.",
            "Encontre e limpe temporários, dumps de falha, caches de shader e atualizações.",
        )
    }

    pub fn title_tracks(&self) -> &'static str {
        self.pick("Tracks Cleaner", "Limpeza de Rastros")
    }

    pub fn sub_tracks(&self) -> &'static str {
        self.pick(
            "Erase Windows history, browser caches, and Microsoft Office MRU traces.",
            "Apague histórico do Windows, caches de navegadores e rastros recentes do Microsoft Office.",
        )
    }

    pub fn title_evidence(&self) -> &'static str {
        self.pick("Evidence Remover", "Removedor de Evidências")
    }

    pub fn sub_evidence(&self) -> &'static str {
        self.pick(
            "Overwrite unallocated free disk space so previously deleted files stay unrecoverable.",
            "Sobrescreva o espaço livre não alocado do disco para impedir recuperação de arquivos excluídos.",
        )
    }

    pub fn title_shredder(&self) -> &'static str {
        self.pick("Unrecoverable Delete", "Exclusão Irrecuperável")
    }

    pub fn sub_shredder(&self) -> &'static str {
        self.pick(
            "Destroy sensitive files and folders using 1-pass Zero or DoD 3/7-pass overwrite.",
            "Destrua arquivos e pastas sensíveis com sobrescrita Zero (1 passo) ou DoD 3/7 passos.",
        )
    }

    pub fn title_tools(&self) -> &'static str {
        self.pick("Windows Tools", "Ferramentas do Windows")
    }

    pub fn sub_tools(&self) -> &'static str {
        self.pick(
            "Windows 11 launchpad for 18 essential system, security, and diagnostic utilities.",
            "Painel rápido do Windows 11 com 18 utilitários essenciais de sistema, segurança e diagnóstico.",
        )
    }

    pub fn title_backups(&self) -> &'static str {
        self.pick("Backups & History", "Backups e Histórico")
    }

    pub fn sub_backups(&self) -> &'static str {
        self.pick(
            "Manage Registry .reg backups, System Restore points, and cleanup audit history.",
            "Gerencie backups .reg do Registro, pontos de restauração e histórico de limpezas.",
        )
    }

    pub fn title_settings(&self) -> &'static str {
        self.pick("Settings", "Configurações")
    }

    pub fn sub_settings(&self) -> &'static str {
        self.pick(
            "Configure language, portable storage, scan defaults, safety backups, and Explorer integration.",
            "Configure idioma, armazenamento portátil, padrões de varredura, backups e menu de contexto.",
        )
    }

    // -------------------------------------------------------------------------
    // Header Metric Pills
    // -------------------------------------------------------------------------

    pub fn metric_programs(&self, count: usize, size: &str) -> String {
        match self.0 {
            Language::En => format!("{count} programs • {size}"),
            Language::PtBr => format!("{count} programas • {size}"),
        }
    }

    pub fn metric_packages(&self, count: usize) -> String {
        match self.0 {
            Language::En => format!("{count} packages"),
            Language::PtBr => format!("{count} pacotes"),
        }
    }

    pub fn metric_extensions(&self, count: usize) -> String {
        match self.0 {
            Language::En => format!("{count} extensions"),
            Language::PtBr => format!("{count} extensões"),
        }
    }

    pub fn metric_traces(&self, count: usize) -> String {
        match self.0 {
            Language::En => format!("{count} traces"),
            Language::PtBr => format!("{count} rastreios"),
        }
    }

    pub fn metric_entries(&self, count: usize) -> String {
        match self.0 {
            Language::En => format!("{count} entries"),
            Language::PtBr => format!("{count} entradas"),
        }
    }

    pub fn metric_junk(&self, count: usize, size: &str) -> String {
        match self.0 {
            Language::En => format!("{count} files • {size}"),
            Language::PtBr => format!("{count} arquivos • {size}"),
        }
    }

    pub fn metric_categories(&self, count: usize) -> String {
        match self.0 {
            Language::En => format!("{count} categories"),
            Language::PtBr => format!("{count} categorias"),
        }
    }

    pub fn metric_free_space_wiper(&self) -> &'static str {
        self.pick("Free-Space Wiper", "Limpeza de Espaço Livre")
    }

    pub fn metric_queued(&self, count: usize) -> String {
        match self.0 {
            Language::En => format!("{count} queued"),
            Language::PtBr => format!("{count} na fila"),
        }
    }

    pub fn metric_tools(&self, count: usize) -> String {
        match self.0 {
            Language::En => format!("{count} tools"),
            Language::PtBr => format!("{count} ferramentas"),
        }
    }

    pub fn metric_backups(&self, backups: usize, logs: usize) -> String {
        match self.0 {
            Language::En => format!("{backups} backups • {logs} logs"),
            Language::PtBr => format!("{backups} backups • {logs} registros"),
        }
    }

    pub fn metric_portable_rust(&self) -> &'static str {
        self.pick("Portable Rust", "Rust Portátil")
    }

    // -------------------------------------------------------------------------
    // All Programs View (Ribbon, Filters, Columns, Context Menu, Inspector)
    // -------------------------------------------------------------------------

    pub fn ribbon_uninstall(&self) -> &'static str {
        self.pick("Uninstall", "Desinstalar")
    }

    pub fn ribbon_quick_batch(&self) -> &'static str {
        self.pick("Quick / Batch", "Rápido / Lote")
    }

    pub fn ribbon_forced_scan(&self) -> &'static str {
        self.pick("Forced Scan", "Forçar Busca")
    }

    pub fn ribbon_hunter_mode(&self) -> &'static str {
        self.pick("Hunter Mode", "Modo Caçador")
    }

    pub fn ribbon_export_html(&self) -> &'static str {
        self.pick("Export HTML", "Exportar HTML")
    }

    pub fn ribbon_export_csv(&self) -> &'static str {
        self.pick("Export CSV", "Exportar CSV")
    }

    pub fn ribbon_details(&self) -> &'static str {
        self.pick("Details", "Detalhes")
    }

    pub fn ribbon_icons(&self) -> &'static str {
        self.pick("Icons", "Ícones")
    }

    pub fn search_programs_hint(&self) -> &'static str {
        self.pick(
            "Search by name, publisher, or path...",
            "Buscar por nome, editor ou caminho...",
        )
    }

    /// Translate a canonical program category key (`"All Categories"`, `"Games"`, etc.).
    pub fn program_category(&self, key: &str) -> &'static str {
        match (self.0, key) {
            (Language::PtBr, "All Categories") => "Todas Categorias",
            (Language::PtBr, "Recently Installed") => "Recém-Instalados",
            (Language::PtBr, "Broken Entries") => "Entradas Quebradas",
            (Language::PtBr, "Hidden Programs") => "Programas Ocultos",
            (Language::PtBr, "Games") => "Jogos",
            (Language::PtBr, "Internet") => "Internet",
            (Language::PtBr, "Multimedia") => "Multimídia",
            (Language::PtBr, "Development") => "Desenvolvimento",
            (Language::PtBr, "Utilities") => "Utilitários",
            (Language::PtBr, "Other") => "Outros",
            (_, "All Categories") => "All Categories",
            (_, "Recently Installed") => "Recently Installed",
            (_, "Broken Entries") => "Broken Entries",
            (_, "Hidden Programs") => "Hidden Programs",
            (_, "Games") => "Games",
            (_, "Internet") => "Internet",
            (_, "Multimedia") => "Multimedia",
            (_, "Development") => "Development",
            (_, "Utilities") => "Utilities",
            _ => self.pick("Other", "Outros"),
        }
    }

    pub fn size_any(&self) -> &'static str {
        self.pick("Any Size", "Qualquer Tamanho")
    }

    pub fn size_over_10mb(&self) -> &'static str {
        "> 10 MB"
    }

    pub fn size_over_100mb(&self) -> &'static str {
        "> 100 MB"
    }

    pub fn size_over_500mb(&self) -> &'static str {
        "> 500 MB"
    }

    pub fn size_over_1gb(&self) -> &'static str {
        "> 1 GB"
    }

    pub fn size_unknown(&self) -> &'static str {
        self.pick("Unknown Size", "Tamanho Desc.")
    }

    pub fn arch_all(&self) -> &'static str {
        self.pick("All Arch", "Todas Arq.")
    }

    pub fn arch_display(&self, key: &str) -> &'static str {
        match key {
            "x64" => "x64",
            "x86" => "x86",
            _ => self.arch_all(),
        }
    }

    pub fn chk_system(&self) -> &'static str {
        self.pick("System", "Sistema")
    }

    pub fn chk_updates(&self) -> &'static str {
        self.pick("Updates", "Atualizações")
    }

    pub fn reset_filters(&self) -> &'static str {
        self.pick("Reset Filters", "Limpar Filtros")
    }

    pub fn col_program_name(&self) -> &'static str {
        self.pick("Program Name", "Nome do Programa")
    }

    pub fn col_publisher(&self) -> &'static str {
        self.pick("Publisher", "Editor")
    }

    pub fn col_version(&self) -> &'static str {
        self.pick("Version", "Versão")
    }

    pub fn col_size(&self) -> &'static str {
        self.pick("Size", "Tamanho")
    }

    pub fn col_installed(&self) -> &'static str {
        self.pick("Installed", "Instalado")
    }

    pub fn col_category(&self) -> &'static str {
        self.pick("Category", "Categoria")
    }

    pub fn col_arch(&self) -> &'static str {
        self.pick("Arch", "Arq.")
    }

    pub fn ctx_uninstall_deep(&self) -> &'static str {
        self.pick("Uninstall + Deep Leftover Scan", "Desinstalar + Varredura Profunda")
    }

    pub fn ctx_quick_uninstall(&self) -> &'static str {
        self.pick("Quick / Silent Uninstall", "Desinstalação Rápida / Silenciosa")
    }

    pub fn ctx_scan_leftovers_only(&self) -> &'static str {
        self.pick("Scan Leftovers Only (Forced)", "Buscar Apenas Resíduos (Forçado)")
    }

    pub fn ctx_open_install_folder(&self) -> &'static str {
        self.pick("Open Install Folder", "Abrir Pasta de Instalação")
    }

    pub fn ctx_copy_reg_path(&self) -> &'static str {
        self.pick("Copy Registry Key Path", "Copiar Caminho do Registro")
    }

    pub fn forced_uninstall_label(&self) -> &'static str {
        self.pick("Forced Uninstall:", "Desinstalação Forçada:")
    }

    pub fn forced_name_hint(&self) -> &'static str {
        self.pick("Program name (e.g. BrokenApp)", "Nome do programa (ex.: AppQuebrado)")
    }

    pub fn forced_path_hint(&self) -> &'static str {
        self.pick("Optional folder path", "Pasta opcional do programa")
    }

    pub fn browse(&self) -> &'static str {
        self.pick("Browse...", "Procurar...")
    }

    pub fn scan_leftovers(&self) -> &'static str {
        self.pick("Scan Leftovers", "Buscar Resíduos")
    }

    pub fn open_folder(&self) -> &'static str {
        self.pick("Open Folder", "Abrir Pasta")
    }

    pub fn copy_reg(&self) -> &'static str {
        self.pick("Copy Reg", "Copiar Reg")
    }

    pub fn path_prefix(&self) -> &'static str {
        self.pick("Path:", "Pasta:")
    }

    pub fn reg_prefix(&self) -> &'static str {
        "Reg:"
    }

    pub fn select_program_first(&self) -> &'static str {
        self.pick("Select a program first.", "Selecione um programa primeiro.")
    }

    pub fn select_programs_batch(&self) -> &'static str {
        self.pick(
            "Check or select programs for Quick/Batch Uninstall.",
            "Marque ou selecione programas para Desinstalação Rápida ou em Lote.",
        )
    }

    pub fn copied_reg_path(&self, reg: &str) -> String {
        match self.0 {
            Language::En => format!("Copied registry path: {reg}"),
            Language::PtBr => format!("Caminho do Registro copiado: {reg}"),
        }
    }

    pub fn exported_programs(&self, count: usize, path: &str) -> String {
        match self.0 {
            Language::En => format!("Exported {count} program(s) to {path}"),
            Language::PtBr => format!("{count} programa(s) exportado(s) para {path}"),
        }
    }

    pub fn export_failed(&self, err: &str) -> String {
        match self.0 {
            Language::En => format!("Export failed: {err}"),
            Language::PtBr => format!("Falha ao exportar: {err}"),
        }
    }

    // -------------------------------------------------------------------------
    // Windows Apps & Browser Extensions
    // -------------------------------------------------------------------------

    pub fn btn_uninstall_winapp(&self) -> &'static str {
        self.pick("Uninstall Selected App", "Desinstalar App Selecionado")
    }

    pub fn chk_delete_appdata(&self) -> &'static str {
        self.pick("Delete package AppData", "Apagar AppData do pacote")
    }

    pub fn chk_show_frameworks(&self) -> &'static str {
        self.pick("Show Frameworks", "Mostrar Frameworks")
    }

    pub fn chk_show_non_removable(&self) -> &'static str {
        self.pick("Show Non-Removable", "Mostrar Não-Removíveis")
    }

    pub fn search_winapps_hint(&self) -> &'static str {
        self.pick("Search Windows Apps...", "Buscar Apps do Windows...")
    }

    pub fn col_app_name(&self) -> &'static str {
        self.pick("App Name", "Nome do App")
    }

    pub fn col_signature(&self) -> &'static str {
        self.pick("Signature", "Assinatura")
    }

    pub fn col_package_full_name(&self) -> &'static str {
        self.pick("Package Full Name", "Nome Completo do Pacote")
    }

    pub fn btn_remove_ext(&self) -> &'static str {
        self.pick("Remove Selected Extension", "Remover Extensão Selecionada")
    }

    pub fn btn_open_ext_folder(&self) -> &'static str {
        self.pick("Open Extension Folder", "Abrir Pasta da Extensão")
    }

    pub fn search_ext_hint(&self) -> &'static str {
        self.pick(
            "Filter by browser or extension...",
            "Filtrar por navegador ou extensão...",
        )
    }

    pub fn col_browser(&self) -> &'static str {
        self.pick("Browser", "Navegador")
    }

    pub fn col_profile(&self) -> &'static str {
        self.pick("Profile", "Perfil")
    }

    pub fn col_ext_name(&self) -> &'static str {
        self.pick("Extension Name", "Nome da Extensão")
    }

    pub fn col_description(&self) -> &'static str {
        self.pick("Description", "Descrição")
    }

    pub fn col_id(&self) -> &'static str {
        "ID"
    }

    // -------------------------------------------------------------------------
    // Traced Programs & Autorun Manager
    // -------------------------------------------------------------------------

    pub fn tracer_banner_title(&self) -> &'static str {
        self.pick(
            "Pure User-Mode Installation Tracer",
            "Rastreador de Instalação em Modo Usuário",
        )
    }

    pub fn tracer_banner_desc(&self) -> &'static str {
        self.pick(
            "Captures pre/post Registry & Filesystem snapshots + live ReadDirectoryChangesW events while installers run — zero unsigned kernel drivers required.",
            "Captura snapshots pré/pós do Registro e sistema de arquivos + eventos ReadDirectoryChangesW ao vivo — sem drivers de kernel não assinados.",
        )
    }

    pub fn btn_install_trace(&self) -> &'static str {
        self.pick("Install & Trace Executable", "Instalar e Rastrear Executável")
    }

    pub fn btn_traced_uninstall(&self) -> &'static str {
        self.pick("Traced Uninstall", "Desinstalar Rastreado")
    }

    pub fn btn_delete_trace(&self) -> &'static str {
        self.pick("Delete Trace", "Excluir Rastreio")
    }

    pub fn filter_installers(&self) -> &'static str {
        self.pick("Installers", "Instaladores")
    }

    pub fn col_captured_at(&self) -> &'static str {
        self.pick("Captured At", "Capturado em")
    }

    pub fn col_files(&self) -> &'static str {
        self.pick("Files", "Arquivos")
    }

    pub fn col_folders(&self) -> &'static str {
        self.pick("Folders", "Pastas")
    }

    pub fn col_reg_keys(&self) -> &'static str {
        self.pick("Reg Keys", "Chaves Reg")
    }

    pub fn col_installer_path(&self) -> &'static str {
        self.pick("Installer Path", "Caminho do Instalador")
    }

    pub fn deleted_trace(&self, name: &str) -> String {
        match self.0 {
            Language::En => format!("Deleted trace '{name}'."),
            Language::PtBr => format!("Rastreio '{name}' excluído."),
        }
    }

    pub fn btn_enable_disable(&self) -> &'static str {
        self.pick("Enable / Disable", "Ativar / Desativar")
    }

    pub fn btn_delete_entry(&self) -> &'static str {
        self.pick("Delete Entry", "Excluir Entrada")
    }

    pub fn btn_open_file_location(&self) -> &'static str {
        self.pick("Open File Location", "Abrir Local do Arquivo")
    }

    pub fn search_autorun_hint(&self) -> &'static str {
        self.pick("Search startup items...", "Buscar itens de inicialização...")
    }

    pub fn col_status(&self) -> &'static str {
        "Status"
    }

    pub fn col_startup_name(&self) -> &'static str {
        self.pick("Startup Name", "Nome na Inicialização")
    }

    pub fn col_location(&self) -> &'static str {
        self.pick("Location", "Local")
    }

    pub fn col_command(&self) -> &'static str {
        self.pick("Command", "Comando")
    }

    pub fn status_enabled(&self) -> &'static str {
        self.pick("Enabled", "Ativado")
    }

    pub fn status_disabled(&self) -> &'static str {
        self.pick("Disabled", "Desativado")
    }

    // -------------------------------------------------------------------------
    // Junk Files Cleaner & Tracks Cleaner
    // -------------------------------------------------------------------------

    pub fn btn_scan_junk(&self) -> &'static str {
        self.pick("Scan Junk Files", "Buscar Arquivos Inúteis")
    }

    pub fn btn_clean_selected(&self) -> &'static str {
        self.pick("Clean Selected", "Limpar Selecionados")
    }

    pub fn btn_select_all(&self) -> &'static str {
        self.pick("Select All", "Selecionar Tudo")
    }

    pub fn btn_select_none(&self) -> &'static str {
        self.pick("Select None", "Desmarcar Tudo")
    }

    pub fn patterns_label(&self) -> &'static str {
        self.pick("Patterns:", "Padrões:")
    }

    pub fn col_del(&self) -> &'static str {
        self.pick("Del", "Sel")
    }

    pub fn col_file_path(&self) -> &'static str {
        self.pick("File Path", "Caminho do Arquivo")
    }

    pub fn col_modified(&self) -> &'static str {
        self.pick("Modified", "Modificado")
    }

    pub fn btn_analyze_tracks(&self) -> &'static str {
        self.pick("Analyze Privacy Tracks", "Analisar Rastros de Privacidade")
    }

    pub fn btn_clean_tracks(&self) -> &'static str {
        self.pick("Clean Selected Tracks", "Limpar Rastros Selecionados")
    }

    pub fn tracks_summary_hint(&self) -> &'static str {
        self.pick(
            "Windows History • Chrome / Edge / Brave / Firefox • Microsoft Office MRU",
            "Histórico do Windows • Chrome / Edge / Brave / Firefox • Microsoft Office MRU",
        )
    }

    pub fn col_clean(&self) -> &'static str {
        self.pick("Clean", "Limpar")
    }

    pub fn col_group(&self) -> &'static str {
        self.pick("Group", "Grupo")
    }

    pub fn col_track_item(&self) -> &'static str {
        self.pick("Track Item", "Item de Rastro")
    }

    pub fn col_detected(&self) -> &'static str {
        self.pick("Detected", "Detectado")
    }

    pub fn track_category(&self, cat: TrackCategory) -> &'static str {
        match (self.0, cat) {
            (Language::PtBr, TrackCategory::Windows) => "Windows",
            (Language::PtBr, TrackCategory::Browser) => "Navegador",
            (Language::PtBr, TrackCategory::Office) => "Office",
            (Language::En, TrackCategory::Windows) => "Windows",
            (Language::En, TrackCategory::Browser) => "Browser",
            (Language::En, TrackCategory::Office) => "Office",
        }
    }

    // -------------------------------------------------------------------------
    // Evidence Remover & Unrecoverable Delete (Shredder)
    // -------------------------------------------------------------------------

    pub fn evidence_card_title(&self) -> &'static str {
        self.pick(
            "Evidence Remover — Free Space Wiper",
            "Removedor de Evidências — Limpeza de Espaço Livre",
        )
    }

    pub fn evidence_card_desc(&self) -> &'static str {
        self.pick(
            "Overwrites unallocated free disk sectors so previously deleted files cannot be recovered. Active files remain completely untouched.",
            "Sobrescreve setores livres não alocados do disco para que arquivos já excluídos não possam ser recuperados. Arquivos ativos permanecem intactos.",
        )
    }

    pub fn target_drive(&self) -> &'static str {
        self.pick("Target Drive:", "Unidade de Destino:")
    }

    pub fn no_drives(&self) -> &'static str {
        self.pick("No drives detected", "Nenhuma unidade detectada")
    }

    pub fn drive_label(&self, root: &str, free: &str, total: &str) -> String {
        match self.0 {
            Language::En => format!("{root} — {free} free / {total} total"),
            Language::PtBr => format!("{root} — {free} livres / {total} total"),
        }
    }

    pub fn max_wipe_mb(&self) -> &'static str {
        self.pick("Max Wipe Size (MB):", "Tamanho Máx. (MB):")
    }

    pub fn max_wipe_hint(&self) -> &'static str {
        self.pick(
            "(0 = all free space minus 256 MB safety reserve)",
            "(0 = todo o espaço livre menos 256 MB de reserva de segurança)",
        )
    }

    pub fn chk_csprng(&self) -> &'static str {
        self.pick(
            "Overwrite with cryptographic random bytes (CSPRNG) instead of zero-fill",
            "Sobrescrever com bytes aleatórios criptográficos (CSPRNG) em vez de zeros",
        )
    }

    pub fn btn_start_wipe(&self) -> &'static str {
        self.pick("Start Free Space Wipe", "Iniciar Limpeza de Espaço Livre")
    }

    pub fn btn_cancel_wipe(&self) -> &'static str {
        self.pick("Cancel Wipe", "Cancelar Limpeza")
    }

    pub fn evidence_idle(&self) -> &'static str {
        self.pick(
            "Idle. Select target drive and wipe size.",
            "Aguardando. Selecione a unidade de destino e o tamanho da limpeza.",
        )
    }

    pub fn evidence_canceling(&self) -> &'static str {
        self.pick(
            "Canceling wipe & removing temporary blocks...",
            "Cancelando limpeza e removendo blocos temporários...",
        )
    }

    pub fn shredder_card_title(&self) -> &'static str {
        self.pick(
            "Unrecoverable Delete — Cryptographic Shredder",
            "Exclusão Irrecuperável — Triturador Criptográfico",
        )
    }

    pub fn shredder_card_desc(&self) -> &'static str {
        self.pick(
            "Drag & drop files or folders directly into this window, or use the buttons to queue targets for permanent multi-pass destruction.",
            "Arraste e solte arquivos ou pastas nesta janela, ou use os botões para enfileirar alvos para destruição permanente em múltiplos passos.",
        )
    }

    pub fn btn_add_files(&self) -> &'static str {
        self.pick("Add Files", "Adicionar Arquivos")
    }

    pub fn btn_add_folder(&self) -> &'static str {
        self.pick("Add Folder", "Adicionar Pasta")
    }

    pub fn btn_clear_queue(&self) -> &'static str {
        self.pick("Clear Queue", "Limpar Fila")
    }

    pub fn shred_dropzone_hint(&self) -> &'static str {
        self.pick(
            "Drop files or folders here to queue for unrecoverable destruction",
            "Solte arquivos ou pastas aqui para destruição irrecuperável",
        )
    }

    pub fn tag_folder(&self) -> &'static str {
        self.pick("[FOLDER]", "[PASTA]")
    }

    pub fn tag_file(&self) -> &'static str {
        self.pick("[FILE]", "[ARQUIVO]")
    }

    pub fn overwrite_algorithm(&self) -> &'static str {
        self.pick("Overwrite Algorithm:", "Algoritmo de Sobrescrita:")
    }

    pub fn shred_algo_label(&self, algo: ShredAlgorithm) -> &'static str {
        match (self.0, algo) {
            (Language::En, ShredAlgorithm::SingleZero) => "1-Pass Zero Fill (Fast)",
            (Language::En, ShredAlgorithm::DoD3Pass) => "3-Pass DoD 5220.22-M (E)",
            (Language::En, ShredAlgorithm::DoD7Pass) => "7-Pass DoD 5220.22-M (ECE)",
            (Language::PtBr, ShredAlgorithm::SingleZero) => "1 Passo com Zeros (Rápido)",
            (Language::PtBr, ShredAlgorithm::DoD3Pass) => "3 Passos DoD 5220.22-M (E)",
            (Language::PtBr, ShredAlgorithm::DoD7Pass) => "7 Passos DoD 5220.22-M (ECE)",
        }
    }

    pub fn btn_shred_permanently(&self) -> &'static str {
        self.pick("Shred Permanently", "Triturar Permanentemente")
    }

    // -------------------------------------------------------------------------
    // Windows Tools (Categories + All 18 Localized Tool Names & Descriptions)
    // -------------------------------------------------------------------------

    pub fn tool_cat(&self, cat: &str) -> &'static str {
        match (self.0, cat) {
            (Language::PtBr, "All") => "Todas",
            (Language::PtBr, "Diagnostics") => "Diagnóstico",
            (Language::PtBr, "System") => "Sistema",
            (Language::PtBr, "Storage") => "Armazenamento",
            (Language::PtBr, "Security") => "Segurança",
            (Language::PtBr, "Recovery") => "Recuperação",
            (Language::PtBr, "Hardware") => "Hardware",
            (Language::PtBr, "Network") => "Rede",
            (Language::PtBr, "Shell") => "Terminal",
            (_, "All") => "All",
            (_, "Diagnostics") => "Diagnostics",
            (_, "System") => "System",
            (_, "Storage") => "Storage",
            (_, "Security") => "Security",
            (_, "Recovery") => "Recovery",
            (_, "Hardware") => "Hardware",
            (_, "Network") => "Network",
            (_, "Shell") => "Shell",
            _ => self.pick("System", "Sistema"),
        }
    }

    pub fn tool_name(&self, id: &str) -> &'static str {
        match (self.0, id) {
            (Language::En, "restore") => "System Restore",
            (Language::PtBr, "restore") => "Restauração do Sistema",

            (Language::En, "registry") => "Registry Editor",
            (Language::PtBr, "registry") => "Editor do Registro",

            (Language::En, "taskmgr") => "Task Manager",
            (Language::PtBr, "taskmgr") => "Gerenciador de Tarefas",

            (Language::En, "services") => "Services",
            (Language::PtBr, "services") => "Serviços",

            (Language::En, "events") => "Event Viewer",
            (Language::PtBr, "events") => "Visualizador de Eventos",

            (Language::En, "resmon") => "Resource Monitor",
            (Language::PtBr, "resmon") => "Monitor de Recursos",

            (Language::En, "perfmon") => "Performance Monitor",
            (Language::PtBr, "perfmon") => "Monitor de Desempenho",

            (Language::En, "diskclean") => "Disk Cleanup",
            (Language::PtBr, "diskclean") => "Limpeza de Disco",

            (Language::En, "diskmgmt") => "Disk Management",
            (Language::PtBr, "diskmgmt") => "Gerenciamento de Disco",

            (Language::En, "device") => "Device Manager",
            (Language::PtBr, "device") => "Gerenciador de Dispositivos",

            (Language::En, "sysinfo") => "System Information",
            (Language::PtBr, "sysinfo") => "Informações do Sistema",

            (Language::En, "scheduler") => "Task Scheduler",
            (Language::PtBr, "scheduler") => "Agendador de Tarefas",

            (Language::En, "sysprops") => "System Properties",
            (Language::PtBr, "sysprops") => "Propriedades do Sistema",

            (Language::En, "network") => "Network Connections",
            (Language::PtBr, "network") => "Conexões de Rede",

            (Language::En, "firewall") => "Windows Firewall",
            (Language::PtBr, "firewall") => "Firewall do Windows",

            (Language::En, "appwiz") => "Programs & Features",
            (Language::PtBr, "appwiz") => "Programas e Recursos",

            (Language::En, "powershell") => "PowerShell",
            (Language::PtBr, "powershell") => "PowerShell",

            (Language::En, "security") => "Windows Security",
            (Language::PtBr, "security") => "Segurança do Windows",

            _ => self.pick("Windows Utility", "Utilitário do Windows"),
        }
    }

    pub fn tool_desc(&self, id: &str) -> &'static str {
        match (self.0, id) {
            (Language::En, "restore") => "Restore Windows system files & settings to a previous restore point.",
            (Language::PtBr, "restore") => "Restaure arquivos e configurações do Windows para um ponto anterior.",

            (Language::En, "registry") => "Inspect and manage Windows Registry hives directly.",
            (Language::PtBr, "registry") => "Inspecione e gerencie chaves do Registro do Windows diretamente.",

            (Language::En, "taskmgr") => "Monitor live processes, GPU/CPU load, and startup impact.",
            (Language::PtBr, "taskmgr") => "Monitore processos ao vivo, uso de GPU/CPU e impacto na inicialização.",

            (Language::En, "services") => "Configure Windows background services and startup types.",
            (Language::PtBr, "services") => "Configure serviços em segundo plano e tipos de inicialização do Windows.",

            (Language::En, "events") => "Inspect Windows Application, Security, and System event logs.",
            (Language::PtBr, "events") => "Inspecione logs de eventos de Aplicativo, Segurança e Sistema.",

            (Language::En, "resmon") => "Real-time CPU, disk I/O, network sockets, and locked file handles.",
            (Language::PtBr, "resmon") => "CPU, E/S de disco, rede e arquivos bloqueados em tempo real.",

            (Language::En, "perfmon") => "System performance counters and diagnostic traces.",
            (Language::PtBr, "perfmon") => "Contadores de desempenho e rastreamentos de diagnóstico do sistema.",

            (Language::En, "diskclean") => "Native Windows temporary & WinSxS cleanup utility.",
            (Language::PtBr, "diskclean") => "Utilitário nativo de limpeza de temporários e WinSxS do Windows.",

            (Language::En, "diskmgmt") => "Manage partitions, drives, and storage volumes.",
            (Language::PtBr, "diskmgmt") => "Gerencie partições, discos e volumes de armazenamento.",

            (Language::En, "device") => "Inspect hardware devices and installed driver versions.",
            (Language::PtBr, "device") => "Inspecione dispositivos de hardware e versões de drivers instalados.",

            (Language::En, "sysinfo") => "Complete hardware, BIOS, environment, and OS summary.",
            (Language::PtBr, "sysinfo") => "Resumo completo de hardware, BIOS, ambiente e sistema operacional.",

            (Language::En, "scheduler") => "Audit and manage scheduled background automation tasks.",
            (Language::PtBr, "scheduler") => "Audite e gerencie tarefas agendadas em segundo plano.",

            (Language::En, "sysprops") => "Environment variables, performance profiles, and System Protection.",
            (Language::PtBr, "sysprops") => "Variáveis de ambiente, desempenho e Proteção do Sistema.",

            (Language::En, "network") => "Inspect network adapters, VPN interfaces, and DNS configuration.",
            (Language::PtBr, "network") => "Inspecione adaptadores de rede, interfaces VPN e configuração DNS.",

            (Language::En, "firewall") => "Advanced inbound and outbound Windows Defender Firewall rules.",
            (Language::PtBr, "firewall") => "Regras avançadas de entrada e saída do Firewall do Windows Defender.",

            (Language::En, "appwiz") => "Classic Windows Control Panel uninstall applet.",
            (Language::PtBr, "appwiz") => "Painel clássico de desinstalação do Painel de Controle do Windows.",

            (Language::En, "powershell") => "Open Windows PowerShell command-line terminal.",
            (Language::PtBr, "powershell") => "Abrir o terminal de linha de comando Windows PowerShell.",

            (Language::En, "security") => "Open Windows Defender Security Center dashboard.",
            (Language::PtBr, "security") => "Abrir a Central de Segurança do Windows Defender.",

            _ => self.pick("Launch native Windows administration tool.", "Abrir ferramenta nativa do Windows."),
        }
    }

    pub fn btn_launch(&self) -> &'static str {
        self.pick("Launch", "Abrir")
    }

    // -------------------------------------------------------------------------
    // Backups & History
    // -------------------------------------------------------------------------

    pub fn backups_heading(&self) -> &'static str {
        self.pick("Backups & Restore Points", "Backups e Pontos de Restauração")
    }

    pub fn btn_new_restore_point(&self) -> &'static str {
        self.pick("System Restore Point", "Ponto de Restauração")
    }

    pub fn btn_backup_hklm(&self) -> &'static str {
        self.pick("Backup HKLM Uninstall Registry", "Backup do Registro HKLM")
    }

    pub fn btn_restore_selected(&self) -> &'static str {
        self.pick("Restore Selected", "Restaurar Selecionado")
    }

    pub fn btn_delete_selected(&self) -> &'static str {
        self.pick("Delete Selected", "Excluir Selecionado")
    }

    pub fn col_created(&self) -> &'static str {
        self.pick("Created", "Criado em")
    }

    pub fn col_kind(&self) -> &'static str {
        self.pick("Kind", "Tipo")
    }

    pub fn col_backup_file(&self) -> &'static str {
        self.pick("Backup File", "Arquivo de Backup")
    }

    pub fn backup_kind_label(&self, kind: &str) -> &'static str {
        match (self.0, kind) {
            (Language::PtBr, "RegistryBackup") => "Backup do Registro",
            (Language::PtBr, "SystemRestorePoint") => "Ponto de Restauração",
            (Language::En, "RegistryBackup") => "Registry Backup",
            (Language::En, "SystemRestorePoint") => "Restore Point",
            _ => self.pick("Backup", "Backup"),
        }
    }

    pub fn history_heading(&self) -> &'static str {
        self.pick(
            "Uninstall & Cleanup Audit History",
            "Histórico de Desinstalações e Limpezas",
        )
    }

    pub fn btn_clear_history(&self) -> &'static str {
        self.pick("Clear History", "Limpar Histórico")
    }

    pub fn history_cleared(&self) -> &'static str {
        self.pick("History cleared.", "Histórico limpo.")
    }

    pub fn col_timestamp(&self) -> &'static str {
        self.pick("Timestamp", "Data / Hora")
    }

    pub fn col_action(&self) -> &'static str {
        self.pick("Action", "Ação")
    }

    pub fn col_program(&self) -> &'static str {
        self.pick("Program", "Programa")
    }

    pub fn col_items(&self) -> &'static str {
        self.pick("Items", "Itens")
    }

    pub fn col_freed(&self) -> &'static str {
        self.pick("Freed", "Liberado")
    }

    pub fn col_notes(&self) -> &'static str {
        self.pick("Notes", "Notas")
    }

    pub fn status_creating_restore_point(&self) -> &'static str {
        self.pick(
            "Creating Windows System Restore Point...",
            "Criando Ponto de Restauração do Windows...",
        )
    }

    pub fn status_exporting_hklm(&self) -> &'static str {
        self.pick(
            "Exporting HKLM Uninstall registry branch...",
            "Exportando chave HKLM Uninstall do Registro...",
        )
    }

    pub fn deleted_backup(&self, desc: &str) -> String {
        match self.0 {
            Language::En => format!("Deleted backup '{desc}'."),
            Language::PtBr => format!("Backup '{desc}' excluído."),
        }
    }

    // -------------------------------------------------------------------------
    // Settings
    // -------------------------------------------------------------------------

    pub fn settings_heading(&self) -> &'static str {
        self.pick("Ghost Uninstaller Settings", "Configurações do Ghost Uninstaller")
    }

    pub fn language_label(&self) -> &'static str {
        self.pick("Interface Language:", "Idioma da Interface:")
    }

    pub fn language_hint(&self) -> &'static str {
        self.pick(
            "Switch immediately between English and Português (Brasil).",
            "Alterne instantaneamente entre Inglês e Português (Brasil).",
        )
    }

    pub fn portable_dir_label(&self) -> &'static str {
        self.pick("Portable Data Directory:", "Diretório de Dados Portátil:")
    }

    pub fn default_scan_mode_label(&self) -> &'static str {
        self.pick("Default Leftover Scan Mode:", "Modo Padrão de Busca de Resíduos:")
    }

    pub fn scan_mode(&self, mode: ScanMode) -> &'static str {
        match (self.0, mode) {
            (Language::En, ScanMode::Safe) => "Safe",
            (Language::En, ScanMode::Moderate) => "Moderate",
            (Language::En, ScanMode::Advanced) => "Advanced",
            (Language::PtBr, ScanMode::Safe) => "Seguro",
            (Language::PtBr, ScanMode::Moderate) => "Moderado",
            (Language::PtBr, ScanMode::Advanced) => "Avançado",
        }
    }

    pub fn chk_recycle_bin_default(&self) -> &'static str {
        self.pick(
            "Send deleted leftover files to Windows Recycle Bin by default",
            "Enviar arquivos residuais excluídos para a Lixeira do Windows por padrão",
        )
    }

    pub fn chk_auto_reg_backup(&self) -> &'static str {
        self.pick(
            "Create automatic .reg safety backup before deleting leftover registry keys",
            "Criar backup .reg automático antes de excluir chaves residuais do Registro",
        )
    }

    pub fn chk_auto_restore_point(&self) -> &'static str {
        self.pick(
            "Create System Restore Point before uninstalling (requires Administrator)",
            "Criar Ponto de Restauração antes de desinstalar (requer Administrador)",
        )
    }

    pub fn chk_shell_context_menu(&self) -> &'static str {
        self.pick(
            "Register Explorer Right-Click Context Menu (Shred / Trace / Forced Uninstall)",
            "Registrar Menu de Contexto no Explorer (Triturar / Rastrear / Forçar)",
        )
    }

    pub fn btn_save_settings(&self) -> &'static str {
        self.pick("Save Settings", "Salvar Configurações")
    }

    pub fn settings_saved(&self, detail: &str) -> String {
        match self.0 {
            Language::En => format!("Settings saved. {detail}"),
            Language::PtBr => format!("Configurações salvas. {detail}"),
        }
    }

    pub fn save_failed(&self, err: &str) -> String {
        match self.0 {
            Language::En => format!("Save failed: {err}"),
            Language::PtBr => format!("Falha ao salvar: {err}"),
        }
    }

    // -------------------------------------------------------------------------
    // Leftover Scanner Modal
    // -------------------------------------------------------------------------

    pub fn leftover_modal_title(&self, program: &str) -> String {
        match self.0 {
            Language::En => format!("Leftover Scanner — {program}"),
            Language::PtBr => format!("Scanner de Resíduos — {program}"),
        }
    }

    pub fn scan_mode_label(&self) -> &'static str {
        self.pick("Scan Mode:", "Modo:")
    }

    pub fn btn_rescan(&self) -> &'static str {
        self.pick("Re-Scan", "Reescanear")
    }

    pub fn btn_none(&self) -> &'static str {
        self.pick("None", "Nenhum")
    }

    pub fn btn_high_confidence(&self) -> &'static str {
        self.pick("High Confidence", "Alta Confiança")
    }

    pub fn chk_recycle_bin(&self) -> &'static str {
        self.pick("Recycle Bin", "Lixeira")
    }

    pub fn filter_artifacts_hint(&self) -> &'static str {
        self.pick("Filter artifacts...", "Filtrar artefatos...")
    }

    pub fn tab_all(&self, count: usize) -> String {
        match self.0 {
            Language::En => format!("All ({count})"),
            Language::PtBr => format!("Todos ({count})"),
        }
    }

    pub fn tab_registry(&self, count: usize) -> String {
        match self.0 {
            Language::En => format!("Registry ({count})"),
            Language::PtBr => format!("Registro ({count})"),
        }
    }

    pub fn tab_files(&self, count: usize) -> String {
        match self.0 {
            Language::En => format!("Files & Folders ({count})"),
            Language::PtBr => format!("Arquivos e Pastas ({count})"),
        }
    }

    pub fn scanning_safely(&self) -> &'static str {
        self.pick("Scanning safely...", "Analisando com segurança...")
    }

    pub fn selected_pill(&self, selected: usize, total: usize, size: &str) -> String {
        match self.0 {
            Language::En => format!("{selected} / {total} selected • {size}"),
            Language::PtBr => format!("{selected} / {total} selecionados • {size}"),
        }
    }

    pub fn no_leftovers_found(&self) -> &'static str {
        self.pick(
            "No matching leftovers detected. System looks clean!",
            "Nenhum resíduo encontrado. O sistema parece limpo!",
        )
    }

    pub fn col_type(&self) -> &'static str {
        self.pick("Type", "Tipo")
    }

    pub fn col_conf(&self) -> &'static str {
        self.pick("Conf", "Conf.")
    }

    pub fn col_artifact_path(&self) -> &'static str {
        self.pick("Artifact Path", "Caminho do Artefato")
    }

    pub fn col_lock_status(&self) -> &'static str {
        self.pick("Lock Status", "Bloqueio")
    }

    pub fn leftover_kind(&self, kind: LeftoverKind) -> &'static str {
        match (self.0, kind) {
            (Language::En, LeftoverKind::RegistryKey) => "REG KEY",
            (Language::En, LeftoverKind::RegistryValue) => "REG VAL",
            (Language::En, LeftoverKind::File) => "FILE",
            (Language::En, LeftoverKind::Folder) => "FOLDER",
            (Language::PtBr, LeftoverKind::RegistryKey) => "CHAVE REG",
            (Language::PtBr, LeftoverKind::RegistryValue) => "VALOR REG",
            (Language::PtBr, LeftoverKind::File) => "ARQUIVO",
            (Language::PtBr, LeftoverKind::Folder) => "PASTA",
        }
    }

    pub fn confidence(&self, level: ConfidenceLevel) -> &'static str {
        match (self.0, level) {
            (Language::En, ConfidenceLevel::High) => "High",
            (Language::En, ConfidenceLevel::Medium) => "Medium",
            (Language::En, ConfidenceLevel::Low) => "Low",
            (Language::PtBr, ConfidenceLevel::High) => "Alta",
            (Language::PtBr, ConfidenceLevel::Medium) => "Média",
            (Language::PtBr, ConfidenceLevel::Low) => "Baixa",
        }
    }

    pub fn lock_status(&self, is_locked: bool, processes: &[String]) -> String {
        if is_locked && !processes.is_empty() {
            let joined = processes.iter().take(2).cloned().collect::<Vec<_>>().join(", ");
            match self.0 {
                Language::En => format!("Locked ({joined})"),
                Language::PtBr => format!("Em uso ({joined})"),
            }
        } else {
            self.pick("Ready", "Livre").to_string()
        }
    }

    pub fn hover_paths_hint(&self) -> &'static str {
        self.pick(
            "Hover long paths to inspect full location.",
            "Passe o mouse em caminhos longos para inspecionar o local completo.",
        )
    }

    pub fn btn_delete_selected_leftovers(&self) -> &'static str {
        self.pick("Delete Selected Leftovers", "Excluir Resíduos Selecionados")
    }

    pub fn btn_close(&self) -> &'static str {
        self.pick("Close", "Fechar")
    }

    pub fn deleting_leftovers(&self) -> &'static str {
        self.pick("Deleting selected leftovers...", "Excluindo resíduos selecionados...")
    }

    pub fn leftovers_error_prefix(&self) -> &'static str {
        self.pick("First error:", "Primeiro erro:")
    }

    // -------------------------------------------------------------------------
    // Hunter Mode HUD
    // -------------------------------------------------------------------------

    pub fn hunter_window_title(&self) -> &'static str {
        self.pick("Ghost Hunter Mode", "Ghost Modo Caçador")
    }

    pub fn hunter_header(&self) -> &'static str {
        self.pick("GHOST HUNTER MODE", "MODO CAÇADOR GHOST")
    }

    pub fn hunter_aiming(&self) -> &'static str {
        self.pick(
            "AIMING LIVE — hover target window, click reticle to lock",
            "MIRANDO AO VIVO — aponte para a janela e clique na mira para travar",
        )
    }

    pub fn hunter_idle(&self) -> &'static str {
        self.pick(
            "Click or drag reticle to inspect any window",
            "Clique ou arraste a mira para inspecionar qualquer janela",
        )
    }

    pub fn hunter_no_target(&self) -> &'static str {
        self.pick("No target locked yet.", "Nenhum alvo selecionado ainda.")
    }

    pub fn hunter_kill_pid(&self) -> &'static str {
        self.pick("Kill PID", "Encerrar PID")
    }

    pub fn hunter_terminated(&self, pid: u32) -> String {
        match self.0 {
            Language::En => format!("Terminated process PID {pid} via Hunter Mode."),
            Language::PtBr => format!("Processo PID {pid} encerrado pelo Modo Caçador."),
        }
    }

    // -------------------------------------------------------------------------
    // Confirmation Dialogs
    // -------------------------------------------------------------------------

    pub fn btn_confirm(&self) -> &'static str {
        self.pick("Confirm", "Confirmar")
    }

    pub fn btn_proceed(&self) -> &'static str {
        self.pick("Proceed", "Prosseguir")
    }

    pub fn btn_cancel(&self) -> &'static str {
        self.pick("Cancel", "Cancelar")
    }

    pub fn confirm_uninstall_title(&self) -> &'static str {
        self.pick("Confirm Uninstall", "Confirmar Desinstalação")
    }

    pub fn confirm_uninstall_body(&self, silent: bool, name: &str, version: &str) -> String {
        match self.0 {
            Language::En => format!(
                "Run {} uninstaller for '{}' ({})?\n\nGhost Uninstaller will scan for leftover files and registry keys immediately afterward.",
                if silent { "quiet" } else { "built-in" },
                name,
                version
            ),
            Language::PtBr => format!(
                "Executar o desinstalador {} para '{}' ({})?\n\nO Ghost Uninstaller buscará arquivos e chaves de Registro residuais logo em seguida.",
                if silent { "silencioso" } else { "nativo" },
                name,
                version
            ),
        }
    }

    pub fn confirm_batch_title(&self) -> &'static str {
        self.pick("Confirm Batch Uninstall", "Confirmar Desinstalação em Lote")
    }

    pub fn confirm_batch_body(&self, count: usize) -> String {
        match self.0 {
            Language::En => format!("Run quiet uninstall on {count} selected program(s)?"),
            Language::PtBr => format!("Executar desinstalação silenciosa em {count} programa(s) selecionado(s)?"),
        }
    }

    pub fn confirm_winapp_title(&self) -> &'static str {
        self.pick("Remove Windows App", "Remover App do Windows")
    }

    pub fn confirm_winapp_body(&self, name: &str, full_name: &str) -> String {
        match self.0 {
            Language::En => format!("Uninstall Appx package '{name}'?\n{full_name}"),
            Language::PtBr => format!("Desinstalar pacote Appx '{name}'?\n{full_name}"),
        }
    }

    pub fn confirm_ext_title(&self) -> &'static str {
        self.pick("Remove Browser Extension", "Remover Extensão de Navegador")
    }

    pub fn confirm_ext_body(&self, name: &str, browser: &str, profile: &str) -> String {
        match self.0 {
            Language::En => format!(
                "Remove '{name}' from {browser} ({profile})?\nClose {browser} first for best results."
            ),
            Language::PtBr => format!(
                "Remover '{name}' do {browser} ({profile})?\nFeche o {browser} antes para melhores resultados."
            ),
        }
    }

    pub fn confirm_autorun_title(&self) -> &'static str {
        self.pick("Delete Startup Entry", "Excluir Item de Inicialização")
    }

    pub fn confirm_autorun_body(&self, name: &str) -> String {
        match self.0 {
            Language::En => format!("Permanently delete autorun entry '{name}'?"),
            Language::PtBr => format!("Excluir permanentemente o item de inicialização '{name}'?"),
        }
    }

    pub fn confirm_junk_title(&self) -> &'static str {
        self.pick("Clean Junk Files", "Limpar Arquivos Inúteis")
    }

    pub fn confirm_junk_body(&self, count: usize, size: &str) -> String {
        match self.0 {
            Language::En => format!("Delete {count} selected junk file(s) ({size})?"),
            Language::PtBr => format!("Excluir {count} arquivo(s) inútil(eis) selecionado(s) ({size})?"),
        }
    }

    pub fn confirm_tracks_title(&self) -> &'static str {
        self.pick("Clean Privacy Tracks", "Limpar Rastros de Privacidade")
    }

    pub fn confirm_tracks_body(&self, count: usize) -> String {
        match self.0 {
            Language::En => format!("Clean {count} selected privacy track category(ies)?"),
            Language::PtBr => format!("Limpar {count} categoria(s) de rastros de privacidade selecionada(s)?"),
        }
    }

    pub fn confirm_leftovers_title(&self) -> &'static str {
        self.pick("Delete Leftovers", "Excluir Resíduos")
    }

    pub fn confirm_leftovers_body(&self, count: usize, recycle_bin: bool) -> String {
        match self.0 {
            Language::En => {
                let dest = if recycle_bin { "Recycle Bin" } else { "permanent deletion" };
                format!("Remove {count} selected leftover artifact(s) ({dest})?")
            }
            Language::PtBr => {
                let dest = if recycle_bin { "Lixeira" } else { "exclusão permanente" };
                format!("Remover {count} artefato(s) residual(is) selecionado(s) ({dest})?")
            }
        }
    }

    pub fn confirm_leftovers_body_detailed(
        &self,
        reg_count: usize,
        fs_count: usize,
        recycle_bin: bool,
        needs_uac: bool,
    ) -> String {
        let mut msg = match (self.0, reg_count > 0, fs_count > 0, recycle_bin) {
            (Language::En, true, false, _) => format!(
                "Delete {reg_count} selected registry item(s)?\n\nRegistry entries do not use the Recycle Bin. A safety .reg backup is created automatically when enabled."
            ),
            (Language::PtBr, true, false, _) => format!(
                "Excluir {reg_count} item(ns) do Registro selecionado(s)?\n\nEntradas do Registro não vão para a Lixeira. Um backup .reg de segurança é criado automaticamente quando ativado."
            ),
            (Language::En, false, true, true) => {
                format!("Move {fs_count} selected file(s)/folder(s) to the Windows Recycle Bin?")
            }
            (Language::PtBr, false, true, true) => {
                format!("Mover {fs_count} arquivo(s)/pasta(s) selecionado(s) para a Lixeira do Windows?")
            }
            (Language::En, false, true, false) => format!(
                "Permanently delete {fs_count} selected file(s)/folder(s)?\n\nThis action CANNOT be undone."
            ),
            (Language::PtBr, false, true, false) => format!(
                "Excluir permanentemente {fs_count} arquivo(s)/pasta(s) selecionado(s)?\n\nEsta ação NÃO pode ser desfeita."
            ),
            (Language::En, true, true, true) => format!(
                "Delete {reg_count} registry item(s) and move {fs_count} file(s)/folder(s) to the Windows Recycle Bin?\n\nRegistry entries do not use the Recycle Bin (automatic .reg backup runs when enabled)."
            ),
            (Language::PtBr, true, true, true) => format!(
                "Excluir {reg_count} item(ns) do Registro e mover {fs_count} arquivo(s)/pasta(s) para a Lixeira do Windows?\n\nItens do Registro não usam a Lixeira (backup .reg automático quando ativado)."
            ),
            (Language::En, true, true, false) => format!(
                "Permanently delete {reg_count} registry item(s) and {fs_count} file(s)/folder(s)?\n\nThis action CANNOT be undone (automatic .reg backup runs when enabled)."
            ),
            (Language::PtBr, true, true, false) => format!(
                "Excluir permanentemente {reg_count} item(ns) do Registro e {fs_count} arquivo(s)/pasta(s)?\n\nEsta ação NÃO pode ser desfeita (backup .reg automático quando ativado)."
            ),
            (Language::En, false, false, _) => "No leftover items selected.".to_string(),
            (Language::PtBr, false, false, _) => "Nenhum resíduo selecionado.".to_string(),
        };

        if needs_uac {
            msg.push_str(self.pick(
                "\n\nNote: Running as standard user — Windows UAC administrator approval may be requested for HKLM or Program Files items.",
                "\n\nAviso: Executando como usuário padrão — o Windows poderá solicitar aprovação de administrador (UAC) para itens em HKLM ou Arquivos de Programas.",
            ));
        }

        msg
    }

    pub fn confirm_evidence_title(&self) -> &'static str {
        self.pick("Start Free-Space Wipe", "Iniciar Limpeza de Espaço Livre")
    }

    pub fn confirm_evidence_body(&self) -> &'static str {
        self.pick(
            "Overwrite unallocated free disk space on the selected drive?\nActive files will NOT be touched, and temporary wipe blocks are removed automatically.",
            "Sobrescrever o espaço livre não alocado na unidade selecionada?\nArquivos ativos NÃO serão tocados e os blocos temporários serão removidos automaticamente.",
        )
    }

    pub fn confirm_shred_title(&self) -> &'static str {
        self.pick("PERMANENTLY SHRED FILES", "TRITURAR ARQUIVOS PERMANENTEMENTE")
    }

    pub fn confirm_shred_body(&self, count: usize, algo: ShredAlgorithm) -> String {
        let algo_lbl = self.shred_algo_label(algo);
        match self.0 {
            Language::En => format!(
                "Cryptographically shred {count} queued path(s) using {algo_lbl}?\n\nThis CANNOT be undone and files will NOT go to the Recycle Bin."
            ),
            Language::PtBr => format!(
                "Triturar criptograficamente {count} item(ns) na fila usando {algo_lbl}?\n\nEsta ação NÃO pode ser desfeita e os arquivos NÃO irão para a Lixeira."
            ),
        }
    }

    // -------------------------------------------------------------------------
    // Background Telemetry & Status Bar Messages
    // -------------------------------------------------------------------------

    pub fn status_scanning_programs(&self) -> &'static str {
        self.pick(
            "Scanning Windows Registry for installed programs...",
            "Lendo programas instalados no Registro do Windows...",
        )
    }

    pub fn status_loaded_programs(&self, count: usize) -> String {
        match self.0 {
            Language::En => format!("Loaded {count} installed program(s)."),
            Language::PtBr => format!("{count} programa(s) instalado(s) carregado(s)."),
        }
    }

    pub fn status_scanning_winapps(&self) -> &'static str {
        self.pick(
            "Querying Windows Appx packages...",
            "Consultando pacotes Appx do Windows...",
        )
    }

    pub fn status_loaded_winapps(&self, count: usize) -> String {
        match self.0 {
            Language::En => format!("Found {count} Windows App package(s)."),
            Language::PtBr => format!("{count} pacote(s) de App do Windows encontrado(s)."),
        }
    }

    pub fn status_scanning_extensions(&self) -> &'static str {
        self.pick(
            "Scanning browser profiles for extensions...",
            "Buscando extensões nos perfis de navegadores...",
        )
    }

    pub fn status_loaded_extensions(&self, count: usize) -> String {
        match self.0 {
            Language::En => format!("Found {count} browser extension(s)."),
            Language::PtBr => format!("{count} extensão(ões) de navegador encontrada(s)."),
        }
    }

    pub fn status_scanning_autoruns(&self) -> &'static str {
        self.pick(
            "Reading Windows startup locations...",
            "Lendo locais de inicialização do Windows...",
        )
    }

    pub fn status_loaded_autoruns(&self, count: usize) -> String {
        match self.0 {
            Language::En => format!("Found {count} startup entry(ies)."),
            Language::PtBr => format!("{count} item(ns) de inicialização encontrado(s)."),
        }
    }

    pub fn status_scanning_junk(&self) -> &'static str {
        self.pick(
            "Scanning system and user temporary folders for junk...",
            "Buscando arquivos inúteis nas pastas temporárias...",
        )
    }

    pub fn status_loaded_junk(&self, count: usize, size: &str) -> String {
        match self.0 {
            Language::En => format!("Junk scan complete: {count} file(s), {size} reclaimable."),
            Language::PtBr => format!("Varredura concluída: {count} arquivo(s), {size} recuperáveis."),
        }
    }

    pub fn status_scanning_tracks(&self) -> &'static str {
        self.pick(
            "Analyzing Windows, Browser, and Office privacy tracks...",
            "Analisando rastros do Windows, navegadores e Office...",
        )
    }

    pub fn status_loaded_tracks(&self, size: &str) -> String {
        match self.0 {
            Language::En => format!("Privacy analysis complete: {size} detected."),
            Language::PtBr => format!("Análise de privacidade concluída: {size} detectados."),
        }
    }

    pub fn status_loaded_leftovers(&self, count: usize) -> String {
        match self.0 {
            Language::En => format!("Leftover scan complete: {count} artifact(s) found."),
            Language::PtBr => format!("Varredura de resíduos concluída: {count} artefato(s) encontrado(s)."),
        }
    }

    pub fn status_running_uninstaller(&self, name: &str) -> String {
        match self.0 {
            Language::En => format!("Running uninstaller for '{name}'..."),
            Language::PtBr => format!("Executando desinstalador para '{name}'..."),
        }
    }

    pub fn status_cleaning_leftovers(&self, name: &str) -> String {
        match self.0 {
            Language::En => format!("Cleaning leftovers for '{name}'..."),
            Language::PtBr => format!("Limpando resíduos de '{name}'..."),
        }
    }

    pub fn status_cleaning_junk(&self) -> &'static str {
        self.pick(
            "Cleaning selected junk files...",
            "Limpando arquivos inúteis selecionados...",
        )
    }

    pub fn status_cleaning_tracks(&self) -> &'static str {
        self.pick(
            "Cleaning selected privacy tracks...",
            "Limpando rastros de privacidade selecionados...",
        )
    }

    pub fn status_traced_already_gone(&self, name: &str) -> String {
        match self.0 {
            Language::En => format!("All traced artifacts for '{name}' are already gone."),
            Language::PtBr => format!("Todos os artefatos rastreados de '{name}' já foram removidos."),
        }
    }

    pub fn status_tracing_installer(&self, path: &str) -> String {
        match self.0 {
            Language::En => format!("Tracing installer: {path} — complete the wizard to finalize."),
            Language::PtBr => format!("Rastreando instalador: {path} — conclua o assistente para finalizar."),
        }
    }

    pub fn status_trace_saved(&self, name: &str, count: usize) -> String {
        match self.0 {
            Language::En => format!("Trace saved for '{name}': {count} artifact(s) captured."),
            Language::PtBr => format!("Rastreio salvo para '{name}': {count} artefato(s) capturado(s)."),
        }
    }

    pub fn status_queued_shred(&self, count: usize) -> String {
        match self.0 {
            Language::En => format!("{count} item(s) queued for shredding."),
            Language::PtBr => format!("{count} item(ns) na fila para trituração."),
        }
    }

    pub fn status_language_changed(&self) -> &'static str {
        self.pick("Language switched to English.", "Idioma alterado para Português (Brasil).")
    }

    pub fn status_batch_running(&self, count: usize) -> String {
        match self.0 {
            Language::En => format!("Running batch quiet uninstall on {count} program(s)..."),
            Language::PtBr => format!("Executando desinstalação em lote de {count} programa(s)..."),
        }
    }

    pub fn status_batch_finished(&self, ok: usize, failed: usize) -> String {
        match self.0 {
            Language::En => format!("Batch uninstall finished: {ok} succeeded, {failed} failed."),
            Language::PtBr => format!("Desinstalação em lote concluída: {ok} sucesso(s), {failed} falha(s)."),
        }
    }

    pub fn status_removing_winapp(&self, name: &str) -> String {
        match self.0 {
            Language::En => format!("Removing Windows App '{name}'..."),
            Language::PtBr => format!("Removendo App do Windows '{name}'..."),
        }
    }

    pub fn status_explorer_shred_queued(&self, target: &str) -> String {
        match self.0 {
            Language::En => format!("Queued '{target}' from Explorer for shredding."),
            Language::PtBr => format!("'{target}' adicionado do Explorer para trituração."),
        }
    }

    // -------------------------------------------------------------------------
    // Revo-Style 3-Step Uninstall Wizard (EN & PT-BR)
    // -------------------------------------------------------------------------

    pub fn wizard_title(&self, name: &str) -> String {
        match self.0 {
            Language::En => format!("Uninstall — {name}"),
            Language::PtBr => format!("Desinstalar — {name}"),
        }
    }

    pub fn wizard_step_prepare(&self) -> &'static str {
        self.pick("1. Prepare", "1. Preparar")
    }

    pub fn wizard_step_uninstall(&self) -> &'static str {
        self.pick("2. Uninstall & Scan Mode", "2. Desinstalar e Modo")
    }

    pub fn wizard_step_leftovers(&self) -> &'static str {
        self.pick("3. Leftovers", "3. Resíduos")
    }

    pub fn wizard_safety_heading(&self) -> &'static str {
        self.pick("Pre-Uninstall Safety & Execution", "Segurança e Execução Pré-Desinstalação")
    }

    pub fn wizard_chk_reg_backup(&self) -> &'static str {
        self.pick(
            "Create Registry backup before uninstalling",
            "Criar backup do Registro antes de desinstalar",
        )
    }

    pub fn wizard_chk_restore_point(&self) -> &'static str {
        self.pick(
            "Create System Restore Point before uninstalling",
            "Criar Ponto de Restauração do Sistema antes de desinstalar",
        )
    }

    pub fn wizard_chk_restore_point_uac(&self) -> &'static str {
        self.pick(
            "Create System Restore Point (requires Administrator)",
            "Criar Ponto de Restauração (requer Administrador)",
        )
    }

    pub fn wizard_chk_silent(&self) -> &'static str {
        self.pick(
            "Run silent / quiet uninstaller when supported",
            "Executar desinstalador silencioso quando suportado",
        )
    }

    pub fn wizard_pwa_notice(&self) -> &'static str {
        self.pick(
            "Browser Web App (PWA) detected — host browser (Chrome/Edge) files will remain completely untouched.",
            "Web App de navegador (PWA) detectado — os arquivos do navegador (Chrome/Edge) permanecerão intactos.",
        )
    }

    pub fn wizard_btn_continue(&self) -> &'static str {
        self.pick("Continue", "Continuar")
    }

    pub fn wizard_btn_skip_to_scan(&self) -> &'static str {
        self.pick("Skip to Scan", "Pular para Varredura")
    }

    pub fn wizard_running_title(&self) -> &'static str {
        self.pick(
            "Running built-in uninstaller...",
            "Executando o desinstalador nativo...",
        )
    }

    pub fn wizard_running_hint(&self) -> &'static str {
        self.pick(
            "Complete the program's native uninstall wizard. Ghost Uninstaller will let you pick a leftover scan mode right after.",
            "Conclua o assistente nativo do programa. Logo em seguida o Ghost permitirá escolher o modo de varredura de resíduos.",
        )
    }

    pub fn wizard_choose_scan_heading(&self) -> &'static str {
        self.pick(
            "Select Leftover Scanning Mode",
            "Selecione o Modo de Varredura de Resíduos",
        )
    }

    pub fn wizard_scan_safe_desc(&self) -> &'static str {
        self.pick(
            "Fastest & strictest. Checks only exact uninstall key and direct install folder.",
            "Mais rápido e seguro. Verifica apenas a chave exata e a pasta direta de instalação.",
        )
    }

    pub fn wizard_scan_moderate_desc(&self) -> &'static str {
        self.pick(
            "Recommended (Revo standard). Scans Registry & AppData with vendor-root and peer-app shields.",
            "Recomendado (padrão Revo). Varre Registro e AppData protegendo pastas compartilhadas e outros apps.",
        )
    }

    pub fn wizard_scan_advanced_desc(&self) -> &'static str {
        self.pick(
            "Deep thorough scan. Unrelated vendor roots stay shielded; low-confidence hits start unchecked.",
            "Varredura profunda. Pastas de fabricantes seguem protegidas e itens de baixa confiança vêm desmarcados.",
        )
    }

    pub fn wizard_recommended_tag(&self) -> &'static str {
        self.pick("Recommended", "Recomendado")
    }

    pub fn wizard_btn_scan(&self) -> &'static str {
        self.pick("Scan Leftovers", "Buscar Resíduos")
    }

    pub fn wizard_btn_finish(&self) -> &'static str {
        self.pick("Finish", "Concluir")
    }

    // -------------------------------------------------------------------------
    // Auto-Updater & About (EN & PT-BR)
    // -------------------------------------------------------------------------

    pub fn chk_auto_check_updates(&self) -> &'static str {
        self.pick(
            "Automatically check GitHub Releases for updates on startup",
            "Verificar automaticamente atualizações no GitHub ao iniciar",
        )
    }

    pub fn updates_heading(&self) -> &'static str {
        self.pick("Software Updates & About", "Atualizações e Sobre")
    }

    pub fn updates_current_version(&self, ver: &str) -> String {
        match self.0 {
            Language::En => format!("Installed version: v{ver}"),
            Language::PtBr => format!("Versão instalada: v{ver}"),
        }
    }

    pub fn updates_checking(&self) -> &'static str {
        self.pick("Checking GitHub Releases...", "Verificando atualizações no GitHub...")
    }

    pub fn updates_up_to_date(&self, ver: &str) -> String {
        match self.0 {
            Language::En => format!("Up to date (v{ver})"),
            Language::PtBr => format!("Atualizado (v{ver})"),
        }
    }

    pub fn updates_available_badge(&self, ver: &str) -> String {
        match self.0 {
            Language::En => format!("Update v{ver}"),
            Language::PtBr => format!("Atualizar v{ver}"),
        }
    }

    pub fn updates_available_status(&self, ver: &str) -> String {
        match self.0 {
            Language::En => format!("New version v{ver} is available!"),
            Language::PtBr => format!("Nova versão v{ver} disponível!"),
        }
    }

    pub fn updates_no_release_yet(&self) -> &'static str {
        self.pick("No published release found yet.", "Nenhuma release publicada ainda.")
    }

    pub fn updates_btn_check(&self) -> &'static str {
        self.pick("Check for Updates", "Verificar Atualizações")
    }

    pub fn updates_btn_install(&self) -> &'static str {
        self.pick("Download & Install", "Baixar e Instalar")
    }

    pub fn updates_btn_later(&self) -> &'static str {
        self.pick("Later", "Depois")
    }

    pub fn updates_btn_open_github(&self) -> &'static str {
        self.pick("GitHub Repository", "Repositório GitHub")
    }

    pub fn updates_btn_release_notes(&self) -> &'static str {
        self.pick("View on GitHub", "Ver no GitHub")
    }

    pub fn updates_modal_title(&self, ver: &str) -> String {
        match self.0 {
            Language::En => format!("Update Available — Ghost Uninstaller v{ver}"),
            Language::PtBr => format!("Atualização Disponível — Ghost Uninstaller v{ver}"),
        }
    }

    pub fn updates_version_transition(&self, current: &str, latest: &str, size: &str) -> String {
        match self.0 {
            Language::En => format!("v{current} -> v{latest}  •  Portable Windows x64 ({size})"),
            Language::PtBr => format!("v{current} -> v{latest}  •  Portátil Windows x64 ({size})"),
        }
    }

    pub fn updates_sha256_note(&self) -> &'static str {
        self.pick(
            "Verified via HTTPS + SHA-256 checksum. Ghost Uninstaller will swap and restart automatically.",
            "Verificado via HTTPS + SHA-256. O Ghost Uninstaller atualizará e reiniciará automaticamente.",
        )
    }

    pub fn updates_downloading(&self, pct: f32) -> String {
        match self.0 {
            Language::En => format!("Downloading and verifying update... {pct:.0}%"),
            Language::PtBr => format!("Baixando e verificando atualização... {pct:.0}%"),
        }
    }

    pub fn updates_applying(&self) -> &'static str {
        self.pick(
            "Update verified! Launching new version...",
            "Atualização verificada! Iniciando nova versão...",
        )
    }

    pub fn updates_failed(&self, err: &str) -> String {
        match self.0 {
            Language::En => format!("Update check/install failed: {err}"),
            Language::PtBr => format!("Falha na atualização: {err}"),
        }
    }

    pub fn updates_notes_empty(&self) -> &'static str {
        self.pick("No release notes provided.", "Sem notas de lançamento.")
    }

    // -------------------------------------------------------------------------
    // Revo Pro Parity Upgrades: Properties, RegEdit, Broken Entries, Exclusions,
    // Autorun Invalid, Hunter Stop-Autorun, Shredder Cancel, Self-Uninstall
    // -------------------------------------------------------------------------

    pub fn badge_broken(&self) -> &'static str {
        self.pick("BROKEN", "QUEBRADO")
    }

    pub fn ctx_modify_repair(&self) -> &'static str {
        self.pick("Modify / Repair", "Modificar / Reparar")
    }

    pub fn ctx_remove_broken_entry(&self) -> &'static str {
        self.pick("Remove Broken Entry Only", "Remover Apenas Entrada Quebrada")
    }

    pub fn ctx_properties(&self) -> &'static str {
        self.pick("Properties & Notes...", "Propriedades e Notas...")
    }

    pub fn ctx_open_in_regedit(&self) -> &'static str {
        self.pick("Open in Registry Editor", "Abrir no Editor do Registro")
    }

    pub fn ctx_open_website(&self) -> &'static str {
        self.pick("Open Publisher Website", "Abrir Site do Editor")
    }

    pub fn ctx_search_online(&self) -> &'static str {
        self.pick("Search Online", "Pesquisar Online")
    }

    pub fn ctx_add_to_exclusions(&self) -> &'static str {
        self.pick("Add to Exclusions", "Adicionar às Exclusões")
    }

    pub fn ctx_open_containing_folder(&self) -> &'static str {
        self.pick("Open in Explorer", "Abrir no Explorer")
    }

    pub fn ctx_copy_path(&self) -> &'static str {
        self.pick("Copy Path", "Copiar Caminho")
    }

    pub fn ribbon_export_json(&self) -> &'static str {
        self.pick("Export JSON", "Exportar JSON")
    }

    pub fn props_modal_title(&self, name: &str) -> String {
        match self.0 {
            Language::En => format!("Properties — {name}"),
            Language::PtBr => format!("Propriedades — {name}"),
        }
    }

    pub fn props_field_publisher(&self) -> &'static str {
        self.pick("Publisher:", "Editor:")
    }

    pub fn props_field_version(&self) -> &'static str {
        self.pick("Version:", "Versão:")
    }

    pub fn props_field_install_date(&self) -> &'static str {
        self.pick("Install Date:", "Instalado em:")
    }

    pub fn props_field_size(&self) -> &'static str {
        self.pick("Estimated Size:", "Tamanho Estimado:")
    }

    pub fn props_field_location(&self) -> &'static str {
        self.pick("Install Folder:", "Pasta de Instalação:")
    }

    pub fn props_field_uninstall(&self) -> &'static str {
        self.pick("Uninstall Command:", "Comando Desinstalar:")
    }

    pub fn props_field_modify(&self) -> &'static str {
        self.pick("Modify / Repair:", "Modificar / Reparar:")
    }

    pub fn props_field_registry(&self) -> &'static str {
        self.pick("Registry Key:", "Chave do Registro:")
    }

    pub fn props_field_website(&self) -> &'static str {
        self.pick("Website:", "Site:")
    }

    pub fn props_field_notes(&self) -> &'static str {
        self.pick("Personal Note:", "Nota Pessoal:")
    }

    pub fn props_notes_hint(&self) -> &'static str {
        self.pick("Add a personal note for this program...", "Adicione uma nota pessoal para este programa...")
    }

    pub fn props_btn_save_note(&self) -> &'static str {
        self.pick("Save Note", "Salvar Nota")
    }

    pub fn status_note_saved(&self, name: &str) -> String {
        match self.0 {
            Language::En => format!("Saved note for '{name}'."),
            Language::PtBr => format!("Nota salva para '{name}'."),
        }
    }

    pub fn status_added_exclusion(&self, path: &str) -> String {
        match self.0 {
            Language::En => format!("Added to exclusions: {path}"),
            Language::PtBr => format!("Adicionado às exclusões: {path}"),
        }
    }

    pub fn exclusions_heading(&self) -> &'static str {
        self.pick("Scan Exclusions Manager", "Gerenciador de Exclusões de Varredura")
    }

    pub fn exclusions_desc(&self) -> &'static str {
        self.pick(
            "Folders and registry paths listed here are strictly skipped by Leftover Scanner and Junk Cleaner.",
            "Pastas e chaves de Registro listadas aqui são sempre ignoradas na busca de resíduos e arquivos inúteis.",
        )
    }

    pub fn exclusions_folders_label(&self) -> &'static str {
        self.pick("Excluded Folders:", "Pastas Excluídas:")
    }

    pub fn exclusions_registry_label(&self) -> &'static str {
        self.pick("Excluded Registry Paths:", "Chaves de Registro Excluídas:")
    }

    pub fn exclusions_add_folder(&self) -> &'static str {
        self.pick("Add Folder...", "Adicionar Pasta...")
    }

    pub fn exclusions_reg_hint(&self) -> &'static str {
        self.pick(r"e.g. HKCU\SOFTWARE\MyKeepApp", r"ex.: HKCU\SOFTWARE\MeuApp")
    }

    pub fn exclusions_btn_add(&self) -> &'static str {
        self.pick("Add", "Adicionar")
    }

    pub fn exclusions_empty(&self) -> &'static str {
        self.pick("None configured.", "Nenhuma configurada.")
    }

    pub fn btn_open_rstrui(&self) -> &'static str {
        self.pick("System Restore UI", "Restauração do Windows")
    }

    pub fn status_invalid_file(&self) -> &'static str {
        self.pick("INVALID", "INVÁLIDO")
    }

    pub fn btn_remove_invalid_autoruns(&self) -> &'static str {
        self.pick("Clean Invalid", "Limpar Inválidos")
    }

    pub fn hunter_stop_autorun(&self) -> &'static str {
        self.pick("Stop Autorun", "Parar Inicializ.")
    }

    pub fn btn_cancel_shred(&self) -> &'static str {
        self.pick("Cancel Shred", "Cancelar Trituração")
    }

    pub fn confirm_remove_broken_title(&self) -> &'static str {
        self.pick("Remove Broken Entry", "Remover Entrada Quebrada")
    }

    pub fn confirm_remove_broken_body(&self, name: &str, needs_uac: bool) -> String {
        match (self.0, needs_uac) {
            (Language::En, true) => format!(
                "Delete orphaned Uninstall registry entry for '{name}'?\n\nA .reg backup will be created automatically first. Windows will prompt for Administrator permission (UAC) to remove this HKLM key."
            ),
            (Language::En, false) => format!(
                "Delete orphaned Uninstall registry entry for '{name}'?\n\nA .reg backup will be created automatically first."
            ),
            (Language::PtBr, true) => format!(
                "Remover a entrada órfã do Registro para '{name}'?\n\nUm backup .reg será criado automaticamente antes. O Windows solicitará permissão de Administrador (UAC) para remover esta chave em HKLM."
            ),
            (Language::PtBr, false) => format!(
                "Remover a entrada órfã do Registro para '{name}'?\n\nUm backup .reg será criado automaticamente antes."
            ),
        }
    }

    pub fn confirm_uninstall_self_title(&self) -> &'static str {
        self.pick("Uninstall Ghost Uninstaller", "Desinstalar Ghost Uninstaller")
    }

    pub fn confirm_uninstall_self_body(&self) -> &'static str {
        self.pick(
            "Remove Ghost Uninstaller, its Desktop & Start Menu shortcuts, Explorer context menu, and Windows Uninstall entry?",
            "Remover o Ghost Uninstaller, atalhos da Área de Trabalho e Menu Iniciar, menu de contexto e entrada do Windows?",
        )
    }

    pub fn status_batch_leftovers_summary(&self, ok: usize, failed: usize, leftovers: usize) -> String {
        match self.0 {
            Language::En => format!(
                "Batch uninstall done: {ok} succeeded, {failed} failed — found {leftovers} leftover artifact(s) for review."
            ),
            Language::PtBr => format!(
                "Desinstalação em lote concluída: {ok} sucesso(s), {failed} falha(s) — {leftovers} resíduo(s) para revisão."
            ),
        }
    }

    // -------------------------------------------------------------------------
    // v1.2.0 Features: Manual Tracer, Custom Groups, Deep Tracks, Autorun Pro
    // (Scheduled Tasks + Add Startup), Windows Apps Pro
    // -------------------------------------------------------------------------

    // 1. Manual Installation Tracer & Export/Import
    pub fn tracer_manual_name_hint(&self) -> &'static str {
        self.pick("Program name (for manual trace)...", "Nome do programa (rastreio manual)...")
    }

    pub fn btn_start_manual_trace(&self) -> &'static str {
        self.pick("Start Manual Trace", "Iniciar Rastreio Manual")
    }

    pub fn btn_stop_save_trace(&self) -> &'static str {
        self.pick("Stop & Save Trace", "Parar e Salvar")
    }

    pub fn btn_cancel_trace(&self) -> &'static str {
        self.pick("Cancel Trace", "Cancelar")
    }

    pub fn btn_export_trace(&self) -> &'static str {
        self.pick("Export Log", "Exportar Log")
    }

    pub fn btn_import_trace(&self) -> &'static str {
        self.pick("Import Log", "Importar Log")
    }

    pub fn tracer_live_monitoring(&self, name: &str, files: usize, folders: usize, secs: u64) -> String {
        match self.0 {
            Language::En => format!(
                "LIVE TRACE ACTIVE: '{name}' • {files} file(s), {folders} folder(s) captured • {secs}s elapsed"
            ),
            Language::PtBr => format!(
                "RASTREIO AO VIVO: '{name}' • {files} arquivo(s), {folders} pasta(s) capturados • {secs}s"
            ),
        }
    }

    pub fn tracer_live_hint(&self) -> &'static str {
        self.pick(
            "Install your application normally now. Click 'Stop & Save Trace' once the installer finishes.",
            "Instale seu programa normalmente agora. Clique em 'Parar e Salvar' assim que o instalador concluir.",
        )
    }

    pub fn status_trace_exported(&self, path: &str) -> String {
        match self.0 {
            Language::En => format!("Trace log exported to {path}"),
            Language::PtBr => format!("Log de rastreio exportado para {path}"),
        }
    }

    pub fn status_trace_imported(&self, name: &str) -> String {
        match self.0 {
            Language::En => format!("Imported trace log for '{name}'."),
            Language::PtBr => format!("Log de rastreio importado para '{name}'."),
        }
    }

    pub fn status_trace_canceled(&self) -> &'static str {
        self.pick("Manual installation trace canceled.", "Rastreio manual cancelado.")
    }

    // 2. Custom Program Groups & Hide/Unhide
    pub fn ribbon_manage_groups(&self) -> &'static str {
        self.pick("Groups", "Grupos")
    }

    pub fn ctx_assign_group(&self) -> &'static str {
        self.pick("Assign to Group", "Atribuir a Grupo")
    }

    pub fn ctx_group_auto(&self) -> &'static str {
        self.pick("Auto (Default)", "Automático (Padrão)")
    }

    pub fn ctx_hide_program(&self) -> &'static str {
        self.pick("Hide Program", "Ocultar Programa")
    }

    pub fn ctx_unhide_program(&self) -> &'static str {
        self.pick("Unhide Program", "Mostrar Programa")
    }

    pub fn groups_modal_title(&self) -> &'static str {
        self.pick("Custom Program Groups", "Grupos Personalizados de Programas")
    }

    pub fn groups_desc(&self) -> &'static str {
        self.pick(
            "Create custom groups and right-click any program to organize your inventory.",
            "Crie grupos personalizados e clique com o botão direito em qualquer programa para organizar.",
        )
    }

    pub fn groups_new_hint(&self) -> &'static str {
        self.pick("New group name (e.g. Work, Audio, Emulators)...", "Novo grupo (ex.: Trabalho, Áudio, Emuladores)...")
    }

    pub fn groups_empty(&self) -> &'static str {
        self.pick("No custom groups created yet.", "Nenhum grupo personalizado criado ainda.")
    }

    pub fn groups_members_count(&self, count: usize) -> String {
        match self.0 {
            Language::En => format!("{count} app(s)"),
            Language::PtBr => format!("{count} app(s)"),
        }
    }

    pub fn status_group_assigned(&self, prog: &str, group: &str) -> String {
        match self.0 {
            Language::En => format!("Assigned '{prog}' to group '{group}'."),
            Language::PtBr => format!("'{prog}' atribuído ao grupo '{group}'."),
        }
    }

    pub fn status_program_hidden(&self, prog: &str, hidden: bool) -> String {
        match (self.0, hidden) {
            (Language::En, true) => format!("Hidden '{prog}'. Switch category to 'Hidden Programs' to restore."),
            (Language::En, false) => format!("Restored '{prog}' to main program list."),
            (Language::PtBr, true) => format!("'{prog}' ocultado. Selecione 'Programas Ocultos' para restaurar."),
            (Language::PtBr, false) => format!("'{prog}' restaurado para a lista principal."),
        }
    }

    // 3. Deeper Tracks Cleaner (Category Filter + Auto-Close Browsers)
    pub fn tracks_filter_all(&self) -> &'static str {
        self.pick("All", "Todos")
    }

    pub fn chk_auto_close_browsers(&self) -> &'static str {
        self.pick("Auto-close running browsers", "Fechar navegadores abertos")
    }

    // 4. Autorun Pro (Startup + Scheduled Tasks + Add Startup Item + Live Running)
    pub fn autorun_tab_startup(&self) -> &'static str {
        self.pick("Startup Items", "Itens de Inicialização")
    }

    pub fn autorun_tab_tasks(&self) -> &'static str {
        self.pick("Scheduled Tasks", "Tarefas Agendadas")
    }

    pub fn status_running(&self) -> &'static str {
        self.pick("RUNNING", "RODANDO")
    }

    pub fn btn_add_startup_entry(&self) -> &'static str {
        self.pick("Add Entry", "Adicionar Item")
    }

    pub fn add_autorun_modal_title(&self) -> &'static str {
        self.pick("Add Startup Entry", "Adicionar Item de Inicialização")
    }

    pub fn add_autorun_name_label(&self) -> &'static str {
        self.pick("Entry Name:", "Nome do Item:")
    }

    pub fn add_autorun_exe_label(&self) -> &'static str {
        self.pick("Executable Path:", "Executável:")
    }

    pub fn add_autorun_args_label(&self) -> &'static str {
        self.pick("Arguments (optional):", "Argumentos (opcional):")
    }

    pub fn add_autorun_all_users(&self) -> &'static str {
        self.pick("All Users (HKLM — requires Admin)", "Todos os Usuários (HKLM — requer Admin)")
    }

    pub fn col_task_name(&self) -> &'static str {
        self.pick("Task Name", "Nome da Tarefa")
    }

    pub fn col_task_path(&self) -> &'static str {
        self.pick("Folder", "Pasta")
    }

    pub fn col_task_author(&self) -> &'static str {
        self.pick("Author", "Autor")
    }

    pub fn col_task_action(&self) -> &'static str {
        self.pick("Action / Command", "Ação / Comando")
    }

    pub fn search_tasks_hint(&self) -> &'static str {
        self.pick("Filter scheduled tasks...", "Filtrar tarefas agendadas...")
    }

    pub fn status_scanning_tasks(&self) -> &'static str {
        self.pick("Loading Windows Scheduled Tasks...", "Carregando Tarefas Agendadas do Windows...")
    }

    pub fn status_loaded_tasks(&self, count: usize) -> String {
        match self.0 {
            Language::En => format!("Loaded {count} third-party scheduled task(s)."),
            Language::PtBr => format!("{count} tarefa(s) agendada(s) de terceiros carregada(s)."),
        }
    }

    pub fn confirm_delete_task_title(&self) -> &'static str {
        self.pick("Delete Scheduled Task", "Excluir Tarefa Agendada")
    }

    pub fn confirm_delete_task_body(&self, name: &str) -> String {
        match self.0 {
            Language::En => format!("Permanently delete Windows Scheduled Task '{name}'?"),
            Language::PtBr => format!("Excluir permanentemente a Tarefa Agendada '{name}'?"),
        }
    }

    // 5. Windows Apps (UWP / MSIX) Pro
    pub fn btn_reset_winapp(&self) -> &'static str {
        self.pick("Reset App", "Resetar App")
    }

    pub fn btn_reset_store(&self) -> &'static str {
        self.pick("Reset Store", "Resetar Store")
    }

    pub fn ctx_open_in_store(&self) -> &'static str {
        self.pick("Open in Microsoft Store", "Abrir na Microsoft Store")
    }

    pub fn ctx_copy_package_name(&self) -> &'static str {
        self.pick("Copy Package Name", "Copiar Nome do Pacote")
    }

    pub fn confirm_batch_winapps_title(&self) -> &'static str {
        self.pick("Batch Remove Windows Apps", "Remover Apps do Windows em Lote")
    }

    pub fn confirm_batch_winapps_body(&self, count: usize) -> String {
        match self.0 {
            Language::En => format!("Uninstall {count} checked Windows App package(s)?"),
            Language::PtBr => format!("Desinstalar {count} pacote(s) de App do Windows marcado(s)?"),
        }
    }

    pub fn status_resetting_winapp(&self, name: &str) -> String {
        match self.0 {
            Language::En => format!("Resetting Windows App '{name}'..."),
            Language::PtBr => format!("Resetando App do Windows '{name}'..."),
        }
    }

    // -------------------------------------------------------------------------
    // v1.3.0 Features: Multi-Select Uninstall, Clean All Broken Entries,
    // Multi-GB Windows Temp & Cache Cleaner
    // -------------------------------------------------------------------------

    pub fn ribbon_uninstall_count(&self, count: usize) -> String {
        match self.0 {
            Language::En => format!("Uninstall ({count})"),
            Language::PtBr => format!("Desinstalar ({count})"),
        }
    }

    pub fn ribbon_clean_temp(&self) -> &'static str {
        self.pick("Clean Temp", "Limpar Temp")
    }

    pub fn multi_sel_summary(&self, count: usize, size: &str) -> String {
        match self.0 {
            Language::En => format!("{count} program(s) checked • {size} (Ctrl/Shift+Click supported)"),
            Language::PtBr => format!("{count} programa(s) marcado(s) • {size} (Ctrl/Shift+Clique ativo)"),
        }
    }

    pub fn btn_uninstall_checked(&self, count: usize) -> String {
        match self.0 {
            Language::En => format!("Uninstall Selected ({count})"),
            Language::PtBr => format!("Desinstalar Selecionados ({count})"),
        }
    }

    pub fn btn_clear_selection(&self) -> &'static str {
        self.pick("Clear Selection", "Limpar Seleção")
    }

    pub fn btn_select_visible(&self) -> &'static str {
        self.pick("Select Visible", "Marcar Visíveis")
    }

    pub fn ctx_batch_uninstall_checked(&self, count: usize) -> String {
        match self.0 {
            Language::En => format!("Batch Uninstall {count} Selected Programs"),
            Language::PtBr => format!("Desinstalar {count} Programas Selecionados em Lote"),
        }
    }

    pub fn broken_banner_text(&self, count: usize) -> String {
        match self.0 {
            Language::En => format!(
                "{count} broken/orphaned program entry(ies) detected (missing files/uninstaller on disk)."
            ),
            Language::PtBr => format!(
                "{count} entrada(s) quebrada(s)/órfã(s) detectada(s) (arquivos já removidos do disco)."
            ),
        }
    }

    pub fn btn_view_broken(&self) -> &'static str {
        self.pick("View Broken", "Ver Quebrados")
    }

    pub fn btn_clean_all_broken(&self, count: usize) -> String {
        match self.0 {
            Language::En => format!("Remove All Broken ({count})"),
            Language::PtBr => format!("Remover Quebrados ({count})"),
        }
    }

    pub fn confirm_clean_all_broken_title(&self) -> &'static str {
        self.pick("Remove All Broken Entries", "Remover Todas Entradas Quebradas")
    }

    pub fn confirm_clean_all_broken_body(&self, count: usize, needs_uac: bool) -> String {
        match (self.0, needs_uac) {
            (Language::En, true) => format!(
                "Remove all {count} orphaned/broken Uninstall registry entry(ies)?\n\nA safety .reg backup will be created for each entry first. Windows will ask for Administrator permission (UAC) because these entries are stored in HKLM."
            ),
            (Language::En, false) => format!(
                "Remove all {count} orphaned/broken Uninstall registry entry(ies)?\n\nA safety .reg backup will be created for each entry before deletion."
            ),
            (Language::PtBr, true) => format!(
                "Remover todas as {count} entrada(s) quebrada(s) do Registro?\n\nUm backup .reg será salvo antes para cada entrada. O Windows solicitará permissão de Administrador (UAC) pois estas chaves ficam em HKLM."
            ),
            (Language::PtBr, false) => format!(
                "Remover todas as {count} entrada(s) quebrada(s) do Registro?\n\nUm backup .reg de segurança será salvo automaticamente para cada entrada antes de excluir."
            ),
        }
    }

    pub fn status_removing_broken(&self, count: usize) -> String {
        match self.0 {
            Language::En => format!("Removing {count} broken Uninstall entry(ies)..."),
            Language::PtBr => format!("Removendo {count} entrada(s) quebrada(s)..."),
        }
    }

    pub fn btn_scan_windows_temp(&self) -> &'static str {
        self.pick("Scan Windows Temp & Junk", "Escanear Temp e Lixo do Windows")
    }

    pub fn btn_clean_junk_with_size(&self, size: &str) -> String {
        match self.0 {
            Language::En => format!("Clean Selected ({size})"),
            Language::PtBr => format!("Limpar Selecionados ({size})"),
        }
    }

    pub fn chk_junk_permanent_delete(&self) -> &'static str {
        self.pick(
            "Permanent delete (free GBs immediately)",
            "Exclusão permanente (liberar GBs agora)",
        )
    }

    pub fn chk_junk_empty_recycle_bin(&self) -> &'static str {
        self.pick("Also empty Recycle Bin", "Esvaziar Lixeira também")
    }

    pub fn junk_all_categories_pill(&self, count: usize, size: &str) -> String {
        match self.0 {
            Language::En => format!("All ({count} • {size})"),
            Language::PtBr => format!("Todos ({count} • {size})"),
        }
    }

    pub fn junk_showing_top_hint(&self, shown: usize, total: usize) -> String {
        match self.0 {
            Language::En => format!(
                "Showing top {shown} largest of {total} files — ALL checked files will be cleaned."
            ),
            Language::PtBr => format!(
                "Mostrando os {shown} maiores de {total} arquivos — TODOS os marcados serão limpos."
            ),
        }
    }

    pub fn junk_empty_prompt(&self) -> &'static str {
        self.pick(
            "Click 'Scan Windows Temp & Junk' to detect multi-GB Temp, Windows Update, Delivery Optimization, GPU Shader Cache, and Crash Dumps.",
            "Clique em 'Escanear Temp e Lixo do Windows' para detectar gigabytes em Temp, Windows Update, Otimização de Entrega, Cache de GPU e Crash Dumps.",
        )
    }

    pub fn confirm_junk_body_detailed(&self, count: usize, size: &str, permanent: bool, empty_bin: bool) -> String {
        match self.0 {
            Language::En => format!(
                "{} {} selected temp/junk file(s) ({}){}\n\nFiles currently locked by running Windows services are safely skipped.",
                if permanent { "Permanently delete" } else { "Move to Recycle Bin:" },
                count,
                size,
                if empty_bin { " and empty the Windows Recycle Bin?" } else { "?" }
            ),
            Language::PtBr => format!(
                "{} {} arquivo(s) temporário(s)/inútil(eis) ({}){}\n\nArquivos em uso pelo Windows são pulados automaticamente com segurança.",
                if permanent { "Excluir permanentemente" } else { "Enviar para a Lixeira" },
                count,
                size,
                if empty_bin { " e esvaziar a Lixeira do Windows?" } else { "?" }
            ),
        }
    }

    pub fn junk_category_label<'a>(&self, key: &'a str) -> &'a str {
        match (self.0, key) {
            (Language::PtBr, "User Temp") => "Temp do Usuário",
            (Language::PtBr, "Windows Temp") => "Temp do Windows",
            (Language::PtBr, "Windows Update Cache") => "Cache Windows Update",
            (Language::PtBr, "Delivery Optimization") => "Otimização de Entrega",
            (Language::PtBr, "GPU Shader Cache") => "Cache Shader GPU",
            (Language::PtBr, "Crash Dumps") => "Crash Dumps",
            (Language::PtBr, "Error Reporting") => "Relatórios de Erro (WER)",
            (Language::PtBr, "Windows Logs & Cache") => "Logs e Cache Windows",
            (Language::PtBr, "Thumbnail Cache") => "Cache de Miniaturas",
            (Language::PtBr, "Downloads (Pattern Match)") => "Downloads (Padrões)",
            (Language::PtBr, "Custom Folder") => "Pasta Personalizada",
            _ => key,
        }
    }
}
