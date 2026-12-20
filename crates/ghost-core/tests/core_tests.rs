use ghost_core::autorun::{add_autorun_entry, delete_scheduled_task, set_scheduled_task_enabled};
use ghost_core::installer::{create_shortcut, default_install_dir};
use ghost_core::junk::{
    build_report_from_items, clean_junk_files_with_progress, matches_any_wildcard,
    scan_junk_report, wildcard_match,
};
use ghost_core::leftovers::{
    delete_leftovers, delete_leftovers_with_exclusions, elevated_result_path_for_manifest,
    extract_pwa_app_id, extract_search_tokens, is_browser_web_app, is_browser_web_app_for_program,
    is_direct_run_key, is_direct_uninstall_entry, is_protected_folder_path,
    is_protected_registry_path, is_vendor_root_folder, is_vendor_root_reg_path,
    leftover_requires_elevation, matches_any_token, parse_registry_path, registry_key_exists,
    run_elevated_leftover_delete_manifest, scan_leftovers_with_context, ScanContext,
};
use ghost_core::models::{
    format_bytes, AppSettings, ConfidenceLevel, InstalledProgram, JunkFileItem, Language,
    LeftoverItem, LeftoverKind, OperationResult, ScanMode, ShredAlgorithm, TrackCategory,
    TrackCleanerItem, UninstallHistoryEntry, WindowsAppPackage,
};
use ghost_core::programs::{
    classify_program, deduplicate_programs, export_programs, get_installed_programs,
    is_entry_broken, remove_broken_entries_batch, remove_uninstall_entry_only,
    run_elevated_uninstall_key_delete_manifest, run_modify_or_repair, split_command_line,
};
use ghost_core::shredder::{shred_paths, shred_single_file};
use ghost_core::store::AppDataStore;
use ghost_core::system_tools::{
    encode_url_query, is_safe_web_url, open_url, open_web_search, windows_tools_catalog,
};
use ghost_core::tracer::{
    active_trace_counts, active_trace_elapsed_secs, begin_trace, export_trace_log, finalize_trace,
    import_trace_log,
};
use ghost_core::tracks::{build_tracks_catalog, close_running_browsers_for_tracks};
use ghost_core::updater::{
    is_newer_version, is_trusted_github_https_url, parse_semver, parse_sha256sums_for_asset,
    sha256_hex,
};
use ghost_core::win32::{
    build_start_menu_shortcut_index, expand_env_vars, extract_program_icon_for_app,
    extract_program_icon_rgba, pack_msi_guid, resolve_display_icon_path,
};
use ghost_core::winapps::open_in_microsoft_store;
use std::collections::HashSet;
use std::fs;
use std::path::Path;
use tempfile::TempDir;

#[test]
fn test_format_bytes() {
    assert_eq!(format_bytes(0), "0 B");
    assert_eq!(format_bytes(512), "512 B");
    assert_eq!(format_bytes(1024), "1.00 KB");
    assert_eq!(format_bytes(1024 * 1024 * 5), "5.00 MB");
}

#[test]
fn test_extract_tokens_filters_stopwords_versions_and_bare_publisher() {
    let tokens = extract_search_tokens(
        "PhantomApp Pro 4.2.1 (64-bit)",
        Some("PhantomCorp Inc"),
        Some(r"C:\Program Files\PhantomSuite"),
    );
    assert!(tokens.iter().any(|t| t.eq_ignore_ascii_case("PhantomApp")));
    assert!(tokens.iter().any(|t| t.eq_ignore_ascii_case("PhantomSuite")));
    // Revo precision rule: bare publisher MUST NOT leak as standalone search token
    assert!(!tokens.iter().any(|t| t.eq_ignore_ascii_case("PhantomCorp")));
    assert!(!tokens.iter().any(|t| t.eq_ignore_ascii_case("pro")));
    assert!(!tokens.iter().any(|t| t.eq_ignore_ascii_case("4.2.1")));
    assert!(!tokens.iter().any(|t| t.eq_ignore_ascii_case("64-bit")));
}

#[test]
fn test_protected_safelists_block_windows_and_roots() {
    assert!(is_protected_folder_path(Path::new(r"C:\"), &[]));
    assert!(is_protected_folder_path(Path::new(r"C:\Windows"), &[]));
    assert!(is_protected_folder_path(Path::new(r"C:\Windows\System32"), &[]));
    assert!(is_protected_folder_path(Path::new(r"C:\CustomGuard\Sub"), &[r"C:\CustomGuard".into()]));

    assert!(is_protected_registry_path(r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion", &[]));
    assert!(is_protected_registry_path(r"HKCU\SOFTWARE\Microsoft\Lighting", &[]));
    assert!(is_protected_registry_path(r"HKLM\SOFTWARE\Classes\DXImageTransform.Microsoft.Light", &[]));
    assert!(!is_protected_registry_path(r"HKCU\SOFTWARE\PhantomApp", &[]));

    // Generic word "Light" must not leak as standalone search token
    let baiak_tokens = extract_search_tokens("Baiak Light Otc", None, None);
    assert!(!baiak_tokens.iter().any(|t| t.eq_ignore_ascii_case("light")));
    assert!(baiak_tokens.iter().any(|t| t.eq_ignore_ascii_case("baiak")));
}

#[test]
fn test_win32_icon_extraction_on_system_exe() {
    let icon = ghost_core::win32::extract_program_icon_rgba(r"C:\Windows\regedit.exe,0", "", "");
    assert!(icon.is_some());
    let (w, h, rgba) = icon.unwrap();
    assert!(w >= 16 && h >= 16);
    assert_eq!(rgba.len(), (w * h * 4) as usize);
    assert!(rgba.chunks_exact(4).any(|px| px[3] > 0));
}

#[test]
fn test_split_command_line_variants() {
    let (exe, args) = split_command_line(r#""C:\Program Files\Demo App\unins000.exe" /VERYSILENT"#);
    assert_eq!(exe, r"C:\Program Files\Demo App\unins000.exe");
    assert_eq!(args, "/VERYSILENT");

    let (exe2, args2) = split_command_line(r"C:\Program Files\Tool\remove.exe -q");
    assert_eq!(exe2, r"C:\Program Files\Tool\remove.exe");
    assert_eq!(args2, "-q");

    let (exe3, args3) = split_command_line("MsiExec.exe /I{1234-ABCD}");
    assert_eq!(exe3, "MsiExec.exe");
    assert_eq!(args3, "/I{1234-ABCD}");
}

#[test]
fn test_wildcard_and_token_matching() {
    assert!(wildcard_match("crash_01.dmp", "*.dmp"));
    assert!(wildcard_match("thumbcache_256.db", "thumbcache_*.db"));
    assert!(!wildcard_match("report.pdf", "*.tmp"));
    assert!(matches_any_wildcard("old.bak", &["*.tmp".into(), "*.bak".into()]));

    let tokens = vec!["ObsidianApp".into()];
    assert!(matches_any_token("ObsidianApp", &tokens, true));
    assert!(matches_any_token("ObsidianApp-Cache", &tokens, true));
    assert!(!matches_any_token("ObsidianAppData", &tokens, true));
    assert!(matches_any_token("ObsidianAppData", &tokens, false));
    assert!(!matches_any_token("RandomTool", &tokens, false));
}

#[test]
fn test_parse_registry_path() {
    let parsed = parse_registry_path(r"HKCU\SOFTWARE\GhostTest");
    assert!(parsed.is_some());
    let (_, sub) = parsed.unwrap();
    assert_eq!(sub, r"SOFTWARE\GhostTest");
    assert!(parse_registry_path("INVALID_PATH").is_none());
}

#[test]
fn test_program_classification_and_exports() {
    assert_eq!(classify_program("Steam", "Valve", ""), "Games");
    assert_eq!(classify_program("Visual Studio Code", "Microsoft", ""), "Development");
    assert_eq!(classify_program("VLC Media Player", "VideoLAN", ""), "Multimedia");

    let sample = vec![InstalledProgram {
        id: "demo".into(),
        display_name: "Ghost Demo, App".into(),
        publisher: "Ghost Lab".into(),
        version: "1.0.0".into(),
        install_date: Some("2026-12-06".into()),
        install_location: r"C:\Apps\GhostDemo".into(),
        uninstall_string: String::new(),
        quiet_uninstall_string: String::new(),
        display_icon: String::new(),
        modify_path: String::new(),
        url_info_about: String::new(),
        help_link: String::new(),
        comments: String::new(),
        is_broken_entry: false,
        estimated_size_kb: 2048,
        registry_key_path: r"HKCU\SOFTWARE\GhostDemo".into(),
        registry_hive: "HKCU".into(),
        is_64bit: true,
        is_system_component: false,
        is_update: false,
        category: "Utilities".into(),
        is_traced: false,
        selected: false,
    }];

    let csv = export_programs(&sample, "csv").unwrap();
    assert!(csv.contains("\"Ghost Demo, App\""));
    let html = export_programs(&sample, "html").unwrap();
    assert!(html.contains("#090B10"));
    let json = export_programs(&sample, "json").unwrap();
    assert!(json.contains("Ghost Demo, App"));
}

#[test]
fn test_portable_store_roundtrip() {
    let dir = TempDir::new().unwrap();
    let store = AppDataStore::new(Some(dir.path().to_path_buf()));

    let settings = AppSettings {
        send_leftovers_to_recycle_bin: false,
        ..Default::default()
    };
    store.save_settings(&settings).unwrap();
    let loaded = store.load_settings();
    assert!(!loaded.send_leftovers_to_recycle_bin);

    store.append_history(UninstallHistoryEntry {
        id: "h1".into(),
        timestamp_utc: chrono::Utc::now(),
        program_name: "DemoApp".into(),
        publisher: "Acme".into(),
        action_type: "Uninstall".into(),
        leftovers_removed: 4,
        bytes_freed: 4096,
        notes: "Clean".into(),
    });
    assert_eq!(store.load_history().len(), 1);
    store.clear_history();
    assert!(store.load_history().is_empty());
}

#[test]
fn test_shredder_destroys_files_and_blocks_windows_folder() {
    let dir = TempDir::new().unwrap();
    for (idx, algo) in [
        ShredAlgorithm::SingleZero,
        ShredAlgorithm::DoD3Pass,
        ShredAlgorithm::DoD7Pass,
    ]
    .into_iter()
    .enumerate()
    {
        let p = dir.path().join(format!("secret_{idx}.dat"));
        fs::write(&p, vec![0xAB; 4096]).unwrap();
        let bytes = shred_single_file(&p, algo).unwrap();
        assert_eq!(bytes, 4096);
        assert!(!p.exists());
    }

    // Must refuse protected system folder
    let res = shred_paths(&[Path::new(r"C:\Windows").to_path_buf()], ShredAlgorithm::SingleZero, None, |_, _| {});
    assert!(!res.success);
    assert_eq!(res.items_failed, 1);
}

#[test]
fn test_user_mode_installation_tracer_detects_new_folder() {
    let sandbox = TempDir::new().unwrap();
    let watch_root = sandbox.path().join("FakeProgramFiles");
    let data_root = sandbox.path().join("GhostData");
    fs::create_dir_all(&watch_root).unwrap();

    let store = AppDataStore::new(Some(data_root));
    let session = begin_trace("TestApp", r"C:\fake\setup.exe", Some(vec![watch_root.clone()]));

    let created_dir = watch_root.join("TestAppInstalled");
    fs::create_dir_all(&created_dir).unwrap();
    let created_file = created_dir.join("app.exe");
    fs::write(&created_file, b"MZ-test").unwrap();

    std::thread::sleep(std::time::Duration::from_millis(250));
    let log = finalize_trace(&store, session).unwrap();

    assert_eq!(log.program_name, "TestApp");
    assert!(log.added_folders.iter().any(|f| f.contains("TestAppInstalled")));
    assert_eq!(store.load_all_traces().len(), 1);
    assert!(store.delete_trace(&log.id));
    assert!(store.load_all_traces().is_empty());
}

#[allow(clippy::too_many_arguments)]
fn make_test_program(
    id: &str,
    display_name: &str,
    version: &str,
    publisher: &str,
    install_location: &str,
    uninstall_string: &str,
    display_icon: &str,
    estimated_size_kb: u64,
    hive: &str,
    is_64bit: bool,
) -> InstalledProgram {
    InstalledProgram {
        id: id.into(),
        display_name: display_name.into(),
        publisher: publisher.into(),
        version: version.into(),
        install_date: None,
        install_location: install_location.into(),
        uninstall_string: uninstall_string.into(),
        quiet_uninstall_string: String::new(),
        display_icon: display_icon.into(),
        modify_path: String::new(),
        url_info_about: String::new(),
        help_link: String::new(),
        comments: String::new(),
        is_broken_entry: false,
        estimated_size_kb,
        registry_key_path: format!(r"{hive}\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\{id}"),
        registry_hive: hive.into(),
        is_64bit,
        is_system_component: false,
        is_update: false,
        category: "Other".into(),
        is_traced: false,
        selected: false,
    }
}

#[test]
fn test_deduplicate_programs_collapses_duplicates_and_keeps_richer_metadata() {
    let hkcu_sparse = make_test_program(
        "lol-hkcu-x86",
        "League of Legends",
        "14.23",
        "Riot Games",
        "",
        r#""C:\Riot Games\uninstall.exe""#,
        "",
        0,
        "HKCU",
        false,
    );
    let hklm_rich = make_test_program(
        "lol-hklm-x64",
        "League  of   Legends",
        "14.23",
        "Riot Games",
        r"C:\Riot Games\League of Legends",
        r#""C:\Riot Games\uninstall.exe""#,
        r"C:\Riot Games\League of Legends\LeagueClient.exe,0",
        24_000_000,
        "HKLM",
        true,
    );
    // Same normalized name + same uninstall string, one missing version, one missing icon
    let ollama_no_ver = make_test_program(
        "ollama-1",
        "Ollama",
        "",
        "Ollama",
        r"C:\Users\Test\AppData\Local\Programs\Ollama",
        r#""C:\Users\Test\AppData\Local\Programs\Ollama\unins000.exe" /SILENT"#,
        r"C:\Users\Test\AppData\Local\Programs\Ollama\ollama.exe,0",
        0,
        "HKCU",
        true,
    );
    let ollama_with_ver = make_test_program(
        "ollama-2",
        "ollama",
        "0.5.7",
        "Ollama",
        r"C:\Users\Test\AppData\Local\Programs\Ollama",
        r"C:\Users\Test\AppData\Local\Programs\Ollama\unins000.exe /silent",
        "",
        512_000,
        "HKLM",
        true,
    );
    // Distinct version with distinct uninstaller must remain separate
    let python_311 = make_test_program(
        "py311",
        "Python",
        "3.11.9",
        "Python Software Foundation",
        r"C:\Python311",
        r"C:\Python311\uninstall.exe",
        "",
        120_000,
        "HKLM",
        true,
    );
    let python_312 = make_test_program(
        "py312",
        "Python",
        "3.12.6",
        "Python Software Foundation",
        r"C:\Python312",
        r"C:\Python312\uninstall.exe",
        "",
        130_000,
        "HKLM",
        true,
    );

    let deduped = deduplicate_programs(vec![
        hkcu_sparse,
        hklm_rich,
        ollama_no_ver,
        ollama_with_ver,
        python_311,
        python_312,
    ]);

    assert_eq!(deduped.len(), 4);

    let lol = deduped
        .iter()
        .find(|p| p.display_name.to_lowercase().contains("league"))
        .expect("League of Legends should be retained");
    assert!(lol.is_64bit);
    assert_eq!(lol.install_location, r"C:\Riot Games\League of Legends");
    assert_eq!(lol.estimated_size_kb, 24_000_000);
    assert!(!lol.display_icon.is_empty());

    let ollama = deduped
        .iter()
        .find(|p| p.display_name.eq_ignore_ascii_case("ollama"))
        .expect("Ollama should be collapsed to one record");
    assert_eq!(ollama.version, "0.5.7");
    assert_eq!(ollama.estimated_size_kb, 512_000);
    assert!(!ollama.display_icon.is_empty());
}

#[test]
fn test_app_settings_deserializes_legacy_json_without_language() {
    let legacy_json = r#"{
        "portable_mode": true,
        "create_restore_point_before_uninstall": true,
        "create_registry_backup_before_uninstall": false,
        "default_scan_mode": "Advanced",
        "send_leftovers_to_recycle_bin": false,
        "show_system_components": true,
        "show_system_updates": false,
        "shell_context_menu_enabled": false,
        "custom_excluded_folders": ["C:\\KeepMe"],
        "custom_excluded_registry_paths": [],
        "custom_junk_patterns": ["*.tmp"],
        "custom_program_groups": {}
    }"#;

    let parsed: AppSettings = serde_json::from_str(legacy_json).expect("legacy settings.json must deserialize");
    assert_eq!(parsed.language, Language::En);
    assert!(parsed.auto_check_updates);
    assert!(parsed.custom_group_names.is_empty());
    assert!(parsed.hidden_programs.is_empty());
    assert!(parsed.program_notes.is_empty());
    assert_eq!(parsed.default_scan_mode, ScanMode::Advanced);
    assert!(!parsed.send_leftovers_to_recycle_bin);
    assert!(parsed.create_restore_point_before_uninstall);
    assert_eq!(parsed.custom_excluded_folders, vec![r"C:\KeepMe".to_string()]);

    let dir = TempDir::new().unwrap();
    let store = AppDataStore::new(Some(dir.path().to_path_buf()));
    let mut pt_settings = parsed;
    pt_settings.language = Language::PtBr;
    store.save_settings(&pt_settings).unwrap();
    let reloaded = store.load_settings();
    assert_eq!(reloaded.language, Language::PtBr);
}

#[test]
fn test_live_installed_programs_has_zero_duplicates() {
    let dir = TempDir::new().unwrap();
    let store = AppDataStore::new(Some(dir.path().to_path_buf()));
    let programs = get_installed_programs(&store, false, false);

    let mut exact_seen = HashSet::new();
    let mut name_ver_seen = HashSet::new();

    for p in &programs {
        let exact_key = (
            p.display_name.to_lowercase(),
            p.version.to_lowercase(),
            p.publisher.to_lowercase(),
            p.estimated_size_kb,
        );
        assert!(
            exact_seen.insert(exact_key.clone()),
            "Duplicate exact program entry detected: {:?} ({})",
            exact_key,
            p.registry_key_path
        );

        let nv_key = (
            p.display_name.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase(),
            p.version.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase(),
        );
        assert!(
            name_ver_seen.insert(nv_key.clone()),
            "Duplicate (display_name, version) program entry detected: {:?} ({})",
            nv_key,
            p.registry_key_path
        );
    }
}

#[test]
fn test_expand_env_vars_multiple_and_unicode_safe() {
    let windir = std::env::var("WINDIR").unwrap_or_else(|_| r"C:\Windows".into());
    let expanded_multi = expand_env_vars(r"%WINDIR%\a\%windir%\b");
    assert_eq!(expanded_multi, format!(r"{windir}\a\{windir}\b"));

    let with_unknown_and_pct = expand_env_vars(r"100% %GHOST_UNSET_VAR_XYZ% %WINDIR%\regedit.exe");
    assert_eq!(
        with_unknown_and_pct,
        format!(r"100% %GHOST_UNSET_VAR_XYZ% {windir}\regedit.exe")
    );

    // Non-ASCII uppercase characters must never trigger UTF-8 slicing panics
    let unicode_cmd = "C:\\Usuários\\İstanbül\\App.EXE --flag";
    let (exe, args) = split_command_line(unicode_cmd);
    assert_eq!(exe, "C:\\Usuários\\İstanbül\\App.EXE");
    assert_eq!(args, "--flag");
}

#[test]
fn test_win32_icon_extraction_ico_and_nested_game_binary() {
    let dir = TempDir::new().unwrap();

    // 1. Minimal valid 16x16 32bpp RGBA .ico file in TempDir
    let ico_path = dir.path().join("game_badge.ico");
    let mut ico = Vec::new();
    // ICONDIR (6 bytes)
    ico.extend_from_slice(&0u16.to_le_bytes()); // reserved
    ico.extend_from_slice(&1u16.to_le_bytes()); // type = ICO
    ico.extend_from_slice(&1u16.to_le_bytes()); // count = 1
    // Pixel data: 40-byte BITMAPINFOHEADER + 16*16*4 XOR + 16*4 AND mask = 1128 bytes
    let img_size: u32 = 40 + (16 * 16 * 4) + (16 * 4);
    let img_offset: u32 = 6 + 16;
    // ICONDIRENTRY (16 bytes)
    ico.push(16); // width
    ico.push(16); // height
    ico.push(0); // colors
    ico.push(0); // reserved
    ico.extend_from_slice(&1u16.to_le_bytes()); // planes
    ico.extend_from_slice(&32u16.to_le_bytes()); // bpp
    ico.extend_from_slice(&img_size.to_le_bytes());
    ico.extend_from_slice(&img_offset.to_le_bytes());
    // BITMAPINFOHEADER (40 bytes)
    ico.extend_from_slice(&40u32.to_le_bytes()); // biSize
    ico.extend_from_slice(&16i32.to_le_bytes()); // biWidth
    ico.extend_from_slice(&32i32.to_le_bytes()); // biHeight (2x for XOR+AND)
    ico.extend_from_slice(&1u16.to_le_bytes()); // biPlanes
    ico.extend_from_slice(&32u16.to_le_bytes()); // biBitCount
    ico.extend_from_slice(&0u32.to_le_bytes()); // biCompression
    ico.extend_from_slice(&((16 * 16 * 4) as u32).to_le_bytes()); // biSizeImage
    ico.extend_from_slice(&[0u8; 16]); // pels/clr
    // 16x16 solid wine-red BGRA pixels
    for _ in 0..(16 * 16) {
        ico.extend_from_slice(&[0x3A, 0x18, 0xA4, 0xFF]);
    }
    // 16x4 AND mask (all opaque = 0)
    ico.extend_from_slice(&[0u8; 16 * 4]);
    fs::write(&ico_path, &ico).unwrap();

    let extracted_ico = extract_program_icon_rgba(&ico_path.to_string_lossy(), "", "");
    assert!(extracted_ico.is_some(), "Should extract RGBA icon from .ico file");
    let (w, h, rgba) = extracted_ico.unwrap();
    assert!(w >= 16 && h >= 16);
    assert_eq!(rgba.len(), (w * h * 4) as usize);
    assert!(rgba.chunks_exact(4).any(|px| px[3] > 0));

    // 2. Nested game binary (Cyberpunk-style bin\x64\Game.exe) when root has no .exe
    let game_root = dir.path().join("CyberpunkDemo");
    let bin_x64 = game_root.join(r"bin\x64");
    fs::create_dir_all(&bin_x64).unwrap();
    let nested_exe = bin_x64.join("CyberpunkDemo.exe");
    fs::copy(r"C:\Windows\regedit.exe", &nested_exe).unwrap();

    let extracted_nested = extract_program_icon_rgba(
        "",
        &game_root.to_string_lossy(),
        r#""C:\Windows\System32\msiexec.exe" /X{1234}"#,
    );
    assert!(extracted_nested.is_some(), "Should find icon from nested bin\\x64\\*.exe");
    let (nw, nh, nrgba) = extracted_nested.unwrap();
    assert!(nw >= 16 && nh >= 16);
    assert!(nrgba.chunks_exact(4).any(|px| px[3] > 0));

    // 3. Unreal-style nested binary (<Game>\<Project>\Binaries\Win64\*.exe)
    let ue_root = dir.path().join("PalworldDemo");
    let ue_bin = ue_root.join(r"Pal\Binaries\Win64");
    fs::create_dir_all(&ue_bin).unwrap();
    fs::copy(r"C:\Windows\regedit.exe", ue_bin.join("PalworldDemo-Win64-Shipping.exe")).unwrap();

    let extracted_ue = extract_program_icon_rgba("", &ue_root.to_string_lossy(), "");
    assert!(extracted_ue.is_some(), "Should find icon from Unreal <Project>\\Binaries\\Win64\\*.exe");
}

#[test]
fn test_windows_tools_catalog_has_stable_ids_and_ascii_icons() {
    let tools = windows_tools_catalog();
    assert_eq!(tools.len(), 18);

    let expected_ids = [
        "restore", "registry", "taskmgr", "services", "events", "resmon", "perfmon",
        "diskclean", "diskmgmt", "device", "sysinfo", "scheduler", "sysprops",
        "network", "firewall", "appwiz", "powershell", "security",
    ];
    let mut seen_ids = HashSet::new();
    for (tool, expected) in tools.iter().zip(expected_ids.iter()) {
        assert_eq!(tool.id, *expected);
        assert_eq!(tool.icon_id, *expected);
        assert!(seen_ids.insert(tool.id));
        assert!(
            tool.icon.is_ascii() && !tool.icon.is_empty(),
            "Tool '{}' icon '{}' must be non-empty ASCII to avoid tofu boxes",
            tool.id,
            tool.icon
        );
    }
}

#[test]
fn test_safelist_edge_cases_and_wildcard_globs() {
    // Long-form hive names & HKCR CLSID must also be blocked
    assert!(is_protected_registry_path(
        r"HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion",
        &[]
    ));
    assert!(is_protected_registry_path(r"HKCR\CLSID\{00000000-0000-0000-0000-000000000000}", &[]));
    assert!(is_protected_registry_path(r"HKCU\SOFTWARE\Policies\Microsoft", &[]));

    // Forward-slash and \\?\ extended-path prefixes must also be blocked by folder safelist
    assert!(is_protected_folder_path(Path::new("C:/Windows/System32"), &[]));
    assert!(is_protected_folder_path(Path::new(r"\\?\C:\Windows"), &[]));

    // Shredder must refuse individual files inside C:\Windows
    assert!(shred_single_file(Path::new(r"C:\Windows\regedit.exe"), ShredAlgorithm::SingleZero).is_err());
    let res = shred_paths(
        &[Path::new(r"C:\Windows\regedit.exe").to_path_buf()],
        ShredAlgorithm::SingleZero,
        None,
        |_, _| {},
    );
    assert!(!res.success);
    assert_eq!(res.items_failed, 1);

    // Multi-wildcard and single-char glob edge cases
    assert!(wildcard_match("archive.tar.tmp", "*.*.tmp"));
    assert!(wildcard_match("cache.tmp1", "*.tmp*"));
    assert!(wildcard_match("log_1.txt", "log_?.txt"));
    assert!(!wildcard_match("log_12.txt", "log_?.txt"));
}

#[test]
fn test_revo_precision_gemini_pwa_never_targets_google_chrome_or_vendor_roots() {
    // Publisher "Google" and browser PWA InstallLocation must NEVER yield "Google" or "Chrome" tokens
    let tokens = extract_search_tokens(
        "Gemini",
        Some("Google"),
        Some(r"C:\Program Files (x86)\Google\Chrome\Application"),
    );
    assert!(tokens.iter().any(|t| t.eq_ignore_ascii_case("Gemini")));
    assert!(!tokens.iter().any(|t| t.eq_ignore_ascii_case("Google")));
    assert!(!tokens.iter().any(|t| t.eq_ignore_ascii_case("Chrome")));
    assert!(!tokens.iter().any(|t| t.eq_ignore_ascii_case("Application")));

    // Multi-product vendor roots are strictly shielded for both folders and registry
    assert!(is_vendor_root_folder(Path::new(r"C:\Program Files (x86)\Google")));
    assert!(is_vendor_root_folder(Path::new(r"C:\Program Files\Microsoft")));
    assert!(is_vendor_root_folder(Path::new(r"C:\Program Files\Adobe")));
    assert!(!is_vendor_root_folder(Path::new(r"C:\Program Files\Google\Gemini")));

    assert!(is_vendor_root_reg_path(r"HKLM\SOFTWARE\Google"));
    assert!(is_vendor_root_reg_path(r"HKCU\SOFTWARE\Google"));
    assert!(is_vendor_root_reg_path(r"HKLM\SOFTWARE\WOW6432Node\Google"));
    assert!(!is_vendor_root_reg_path(r"HKCU\SOFTWARE\Google\Gemini"));

    // Chromium/Edge PWA detection & app ID extraction
    let pwa_cmd = r#""C:\Program Files\Google\Chrome\Application\chrome_proxy.exe" --profile-directory=Default --uninstall-app-id=caidcmannjgahlnbpmidmiecjcoiiigg"#;
    assert!(is_browser_web_app(Some(pwa_cmd), None));
    assert_eq!(
        extract_pwa_app_id(Some(pwa_cmd)).as_deref(),
        Some("caidcmannjgahlnbpmidmiecjcoiiigg")
    );
    assert!(!is_browser_web_app(
        Some(r#""C:\Program Files\MyApp\unins000.exe""#),
        Some(r"C:\Program Files\MyApp")
    ));

    // Full scan context for Gemini PWA with Google Chrome installed as a peer program:
    // MUST NEVER return Chrome's install folder or HKLM/HKCU\SOFTWARE\Google!
    let chrome_peer = make_test_program(
        "google-chrome",
        "Google Chrome",
        "131.0",
        "Google LLC",
        r"C:\Program Files\Google\Chrome\Application",
        r#""C:\Program Files\Google\Chrome\Application\setup.exe" --uninstall"#,
        "",
        550_000,
        "HKLM",
        true,
    );
    let results = scan_leftovers_with_context(&ScanContext {
        program_name: "Gemini".into(),
        publisher: Some("Google".into()),
        install_location: Some(r"C:\Program Files\Google\Chrome\Application".into()),
        registry_key_path: None,
        uninstall_string: Some(pwa_cmd.into()),
        other_installed_programs: vec![chrome_peer],
        mode: ScanMode::Moderate,
        custom_excluded_folders: Vec::new(),
        custom_excluded_registry: Vec::new(),
    });
    for item in &results {
        let low = item.path.to_lowercase();
        assert!(
            !low.ends_with(r"\google")
                && !low.contains("google-chrome")
                && !low.contains("googleupdate")
                && !low.contains(r"\google\chrome\application"),
            "Gemini PWA scan leaked unrelated Chrome/Google artifact: {}",
            item.path
        );
    }
}

#[test]
fn test_icon_resolution_relative_ico_squirrel_and_msi_guid_packing() {
    // 1. MSI compressed GUID packing (verified against live Windows Installer registry format)
    assert_eq!(
        pack_msi_guid("MsiExec.exe /X{16394977-6CA9-462C-99D8-7ABC61F1810B}").as_deref(),
        Some("779493619AC6C264998DA7CB161F18B0")
    );
    assert_eq!(
        pack_msi_guid("MsiExec.exe /I{7989E57E-52F7-45BE-9D87-E0C4C372752D}").as_deref(),
        Some("E75E98977F25EB54D9780E4C3C2757D2")
    );
    assert!(pack_msi_guid("not-a-guid").is_none());

    // Build a valid 16x16 32bpp RGBA .ico buffer
    let make_valid_ico = || -> Vec<u8> {
        let mut ico = Vec::new();
        ico.extend_from_slice(&0u16.to_le_bytes());
        ico.extend_from_slice(&1u16.to_le_bytes());
        ico.extend_from_slice(&1u16.to_le_bytes());
        let img_size: u32 = 40 + (16 * 16 * 4) + (16 * 4);
        let img_offset: u32 = 6 + 16;
        ico.push(16);
        ico.push(16);
        ico.push(0);
        ico.push(0);
        ico.extend_from_slice(&1u16.to_le_bytes());
        ico.extend_from_slice(&32u16.to_le_bytes());
        ico.extend_from_slice(&img_size.to_le_bytes());
        ico.extend_from_slice(&img_offset.to_le_bytes());
        ico.extend_from_slice(&40u32.to_le_bytes());
        ico.extend_from_slice(&16i32.to_le_bytes());
        ico.extend_from_slice(&32i32.to_le_bytes());
        ico.extend_from_slice(&1u16.to_le_bytes());
        ico.extend_from_slice(&32u16.to_le_bytes());
        ico.extend_from_slice(&0u32.to_le_bytes());
        ico.extend_from_slice(&((16 * 16 * 4) as u32).to_le_bytes());
        ico.extend_from_slice(&[0u8; 16]);
        for _ in 0..(16 * 16) {
            ico.extend_from_slice(&[0x4C, 0x22, 0xCD, 0xFF]);
        }
        ico.extend_from_slice(&[0u8; 16 * 4]);
        ico
    };

    let dir = TempDir::new().unwrap();

    // 2. Relative DisplayIcon (`logo.ico` like mitmproxy) resolved against InstallLocation
    let mitm_dir = dir.path().join("mitmproxy");
    fs::create_dir_all(&mitm_dir).unwrap();
    fs::write(mitm_dir.join("logo.ico"), make_valid_ico()).unwrap();
    let resolved = resolve_display_icon_path("logo.ico", &mitm_dir.to_string_lossy(), None);
    assert!(resolved.is_some());
    assert!(resolved.unwrap().0.ends_with("logo.ico"));
    let extracted_rel = extract_program_icon_for_app("mitmproxy", "logo.ico", &mitm_dir.to_string_lossy(), "", None);
    assert!(extracted_rel.is_some(), "Relative DisplayIcon logo.ico must extract cleanly");

    // 3. Extensionless MSI ProductIcon (`NodeIcon` magic header `00 00 01 00`)
    let node_icon_path = dir.path().join("NodeIcon");
    fs::write(&node_icon_path, make_valid_ico()).unwrap();
    let extracted_no_ext =
        extract_program_icon_for_app("Node.js", &node_icon_path.to_string_lossy(), "", "", None);
    assert!(extracted_no_ext.is_some(), "Extensionless ICO header file must extract cleanly");

    // 4. Squirrel/Electron app (Discord layout: Update.exe + app.ico + app-1.0.9000\Discord.exe)
    let squirrel_dir = dir.path().join("DiscordDemo");
    let app_ver_dir = squirrel_dir.join("app-1.0.9100");
    fs::create_dir_all(&app_ver_dir).unwrap();
    // Dummy iconless Update.exe in root
    fs::write(squirrel_dir.join("Update.exe"), b"MZ-dummy-no-icon").unwrap();
    fs::write(squirrel_dir.join("app.ico"), make_valid_ico()).unwrap();
    let extracted_sq = extract_program_icon_for_app(
        "DiscordDemo",
        "",
        &squirrel_dir.to_string_lossy(),
        &format!(r#""{}" --uninstall"#, squirrel_dir.join("Update.exe").display()),
        None,
    );
    assert!(extracted_sq.is_some(), "Squirrel app must skip Update.exe and extract app.ico");
}

#[test]
fn test_live_installed_programs_icon_extraction_coverage() {
    let dir = TempDir::new().unwrap();
    let store = AppDataStore::new(Some(dir.path().to_path_buf()));
    let programs = get_installed_programs(&store, false, false);
    let shortcut_index = build_start_menu_shortcut_index();

    let mut extracted = 0usize;
    let mut missing = Vec::new();
    for p in &programs {
        if extract_program_icon_for_app(
            &p.display_name,
            &p.display_icon,
            &p.install_location,
            &p.uninstall_string,
            Some(&shortcut_index),
        )
        .is_some()
        {
            extracted += 1;
        } else {
            missing.push(p.display_name.clone());
        }
    }

    eprintln!(
        "Live icon extraction: {}/{} ({:.1}%) | still missing ({}): {:?}",
        extracted,
        programs.len(),
        if programs.is_empty() { 100.0 } else { (extracted as f64 / programs.len() as f64) * 100.0 },
        missing.len(),
        &missing[..missing.len().min(12)]
    );

    // Expect high coverage on real Windows installations (only orphan/driver/CLI entries lack any icon)
    if programs.len() >= 10 {
        assert!(
            extracted * 100 / programs.len() >= 80,
            "Icon extraction coverage too low: {extracted}/{}",
            programs.len()
        );
    }
}

#[test]
fn test_updater_semver_and_sha256_and_checksums() {
    // 1. Semver parsing & comparison
    assert_eq!(parse_semver("1.0.0"), Some((1, 0, 0)));
    assert_eq!(parse_semver("v1.0.1"), Some((1, 0, 1)));
    assert_eq!(parse_semver("V2.4"), Some((2, 4, 0)));
    assert_eq!(parse_semver("v1.0.0-rc1"), Some((1, 0, 0)));
    assert_eq!(parse_semver("1.2.3+build.9"), Some((1, 2, 3)));
    assert_eq!(parse_semver("1.2.3.invalid"), None);
    assert_eq!(parse_semver("not-a-version"), None);

    assert!(is_newer_version("1.0.0", "v1.0.1"));
    assert!(!is_newer_version("1.0.0", "1.0.0"));
    assert!(!is_newer_version("1.2.0", "1.1.9"));
    assert!(!is_newer_version("1.0.0", "v1.0.0-rc1"));
    assert!(is_newer_version("v1.0.0-rc1", "1.0.0"));

    // 2. FIPS 180-4 SHA-256 test vectors (0-byte, 3-byte, and 56-byte multi-block boundary)
    assert_eq!(
        sha256_hex(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(
        sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(
        sha256_hex(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
        "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
    );

    // 3. SHA256SUMS.txt parsing across Linux, Windows, CRLF, BOM, leading ./ or *, comments & uppercase hex
    let digest_a = "BA7816BF8F01CFEA414140DE5DAE2223B00361A396177A9CB410FF61F20015AD";
    let digest_b = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";

    let linux_sums = format!(
        "# Ghost Uninstaller release checksums\n\
         MALFORMED_HEADER_LINE\n\
         {digest_b}  other-file.zip\n\
         {digest_a}  ghost-uninstaller.exe\n"
    );
    assert_eq!(
        parse_sha256sums_for_asset(&linux_sums, "ghost-uninstaller.exe").as_deref(),
        Some("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad")
    );

    let win_bom_crlf = format!(
        "\u{feff}# PowerShell / GNU binary mode with CRLF and relative path\r\n\
         {digest_a} *./dist/ghost-uninstaller.exe\r\n\
         {digest_b} *.\\Ghost Uninstaller Portable.exe\r\n"
    );
    assert_eq!(
        parse_sha256sums_for_asset(&win_bom_crlf, "GHOST-UNINSTALLER.EXE").as_deref(),
        Some("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad")
    );
    assert_eq!(
        parse_sha256sums_for_asset(&win_bom_crlf, "Ghost Uninstaller Portable.exe").as_deref(),
        Some(digest_b)
    );
    assert!(parse_sha256sums_for_asset(&win_bom_crlf, "missing.exe").is_none());

    // 4. Trusted GitHub HTTPS URL allowlist & spoofing rejection
    assert!(is_trusted_github_https_url(
        "https://api.github.com/repos/Drakksz/ghost-uninstaller/releases/latest"
    ));
    assert!(is_trusted_github_https_url(
        "https://github.com/Drakksz/ghost-uninstaller/releases/download/v1.0.1/ghost-uninstaller.exe"
    ));
    assert!(is_trusted_github_https_url(
        "https://objects.githubusercontent.com/github-production-release-asset-2e65be/file.exe?sig=abc"
    ));
    assert!(is_trusted_github_https_url(
        "HTTPS://GITHUB.COM/Drakksz/ghost-uninstaller/releases/download/v1.0.1/ghost-uninstaller.exe"
    ));

    // Must strictly REJECT insecure HTTP, lookalike domains, userinfo `@`, query/fragment/backslash spoofing, non-443 ports & IPv6
    assert!(!is_trusted_github_https_url(
        "http://github.com/Drakksz/ghost-uninstaller/releases/latest"
    ));
    assert!(!is_trusted_github_https_url(
        "https://evilgithub.com/Drakksz/ghost-uninstaller/releases/latest"
    ));
    assert!(!is_trusted_github_https_url(
        "https://github.com@evil.com/ghost-uninstaller.exe"
    ));
    assert!(!is_trusted_github_https_url(
        "https://evil.com@objects.githubusercontent.com/ghost-uninstaller.exe"
    ));
    assert!(!is_trusted_github_https_url(
        "https://evil.com?host=.githubusercontent.com"
    ));
    assert!(!is_trusted_github_https_url(
        "https://evil.com#.githubusercontent.com"
    ));
    assert!(!is_trusted_github_https_url(
        r"https://evil.com\.githubusercontent.com/ghost.exe"
    ));
    assert!(!is_trusted_github_https_url(
        "https://.githubusercontent.com/ghost.exe"
    ));
    assert!(!is_trusted_github_https_url(
        "https://github.com:8443/Drakksz/ghost-uninstaller"
    ));
    assert!(!is_trusted_github_https_url("https://[::1]/ghost.exe"));
}

#[test]
fn test_is_entry_broken_and_program_helpers() {
    // Missing install dir AND missing uninstaller exe -> broken
    assert!(is_entry_broken(
        r"C:\__GhostMissingDir_99999__",
        r#""C:\__GhostMissingDir_99999__\unins000.exe" /SILENT"#,
        "",
    ));
    // Empty install dir + missing uninstaller exe -> broken
    assert!(is_entry_broken(
        "",
        r"C:\__GhostMissingDir_99999__\uninstall.exe",
        "",
    ));
    // System / package-manager hosts must NEVER be flagged as broken
    assert!(!is_entry_broken(
        r"C:\__GhostMissingDir_99999__",
        "MsiExec.exe /X{12345678-1234-1234-1234-1234567890AB}",
        "",
    ));
    assert!(!is_entry_broken(
        "",
        r#""C:\Program Files (x86)\Steam\steam.exe" steam://uninstall/1091500"#,
        "",
    ));
    assert!(!is_entry_broken(
        "",
        "winget uninstall --id Acme.Tool",
        "",
    ));
    assert!(!is_entry_broken(
        "",
        "rundll32.exe setupapi.dll,InstallHinfSection",
        "",
    ));
    // Existing uninstaller exe (e.g. regedit.exe) -> NOT broken
    assert!(!is_entry_broken(
        r"C:\__GhostMissingDir_99999__",
        r"C:\Windows\regedit.exe",
        "",
    ));
    // Existing install directory -> NOT broken
    assert!(!is_entry_broken(
        r"C:\Windows",
        r"C:\__GhostMissingDir_99999__\unins000.exe",
        "",
    ));

    // Safety guard on remove_uninstall_entry_only & run_modify_or_repair
    let dir = TempDir::new().unwrap();
    let store = AppDataStore::new(Some(dir.path().to_path_buf()));
    let mut protected_prog = make_test_program(
        "bad",
        "ProtectedKey",
        "1.0",
        "Microsoft",
        "",
        "",
        "",
        0,
        "HKLM",
        true,
    );
    protected_prog.registry_key_path = r"HKLM\SOFTWARE\Microsoft\Windows".into();
    let (ok, _) = remove_uninstall_entry_only(&store, &protected_prog);
    assert!(!ok, "remove_uninstall_entry_only must refuse non-Uninstall keys");

    let (mod_ok, _) = run_modify_or_repair(&protected_prog);
    assert!(!mod_ok, "run_modify_or_repair must fail gracefully when modify_path is empty");
}

#[test]
fn test_web_url_validation_and_query_encoding() {
    // Safe URL validation
    assert!(is_safe_web_url("https://github.com/Drakksz/ghost-uninstaller"));
    assert!(is_safe_web_url("http://example.com/help?lang=en"));

    // Must reject dangerous protocols & shell metacharacters without launching anything
    assert!(!open_url("javascript:alert(1)"));
    assert!(!open_url("file:///C:/Windows/System32/calc.exe"));
    assert!(!open_url("ms-msdt:/id PCWDiagnostic"));
    assert!(!open_url("https://example.com/a&calc.exe"));
    assert!(!open_url("https://example.com/a|dir"));
    assert!(!open_url("https://example.com/a^b"));
    assert!(!open_url("https://example.com/a\"b"));
    assert!(!open_url("https://example.com/a\ncalc.exe"));
    assert!(!open_url("https://"));
    assert!(!open_web_search("   "));

    // Query encoding checks
    assert_eq!(encode_url_query("Ghost Uninstaller"), "Ghost+Uninstaller");
    assert_eq!(
        encode_url_query("Visual C++ 2022 & SDK"),
        "Visual+C%2B%2B+2022+%26+SDK"
    );
    assert_eq!(encode_url_query("app_v1.2-beta~1"), "app_v1.2-beta~1");
    assert!(is_safe_web_url(&format!(
        "https://www.google.com/search?q={}",
        encode_url_query("Visual C++ & \"Test\" | Pipe")
    )));
}

#[test]
fn test_installer_default_dirs_and_shortcut_creation() {
    let per_user = default_install_dir(false);
    assert_eq!(
        per_user.file_name().and_then(|s| s.to_str()),
        Some("Ghost Uninstaller")
    );
    assert!(per_user.to_string_lossy().to_lowercase().contains("programs"));

    let all_users = default_install_dir(true);
    assert_eq!(
        all_users.file_name().and_then(|s| s.to_str()),
        Some("Ghost Uninstaller")
    );
    assert!(all_users.to_string_lossy().to_lowercase().contains("program files"));

    // Isolated shortcut creation inside TempDir
    let dir = TempDir::new().unwrap();
    let lnk = dir.path().join("Ghost Uninstaller.lnk");
    create_shortcut(
        &lnk,
        Path::new(r"C:\Windows\regedit.exe"),
        Path::new(r"C:\Windows"),
        "Ghost Uninstaller Test Shortcut",
    )
    .expect("create_shortcut should produce a valid .lnk in TempDir");
    assert!(lnk.is_file());
    assert!(fs::metadata(&lnk).unwrap().len() > 64);
}

#[test]
fn test_tracer_live_counts_and_export_import_roundtrip() {
    let sandbox = TempDir::new().unwrap();
    let watch_root = sandbox.path().join("WatchRoot");
    let data_root = sandbox.path().join("GhostData");
    fs::create_dir_all(&watch_root).unwrap();

    let store = AppDataStore::new(Some(data_root));
    let session = begin_trace("RoundtripApp", r"C:\fake\installer.exe", Some(vec![watch_root.clone()]));
    assert!(active_trace_elapsed_secs(&session) <= 5);

    let sub = watch_root.join("RoundtripInstalled");
    fs::create_dir_all(&sub).unwrap();
    fs::write(sub.join("main.exe"), b"MZ-demo").unwrap();
    std::thread::sleep(std::time::Duration::from_millis(250));

    let (files_live, folders_live) = active_trace_counts(&session);
    assert!(
        files_live >= 1 || folders_live >= 1,
        "active_trace_counts should reflect live watcher activity (files={files_live}, folders={folders_live})"
    );

    let original = finalize_trace(&store, session).unwrap();
    let export_file = sandbox.path().join("exports").join("roundtrip.tracelog.json");
    export_trace_log(&original, &export_file).expect("export_trace_log should succeed");
    assert!(export_file.is_file());

    // Importing the same file while original ID exists must assign a fresh ID
    let imported = import_trace_log(&store, &export_file).expect("import_trace_log should succeed");
    assert_eq!(imported.program_name, original.program_name);
    assert_ne!(imported.id, original.id, "ID collision must assign a fresh trace ID");
    assert_eq!(store.load_all_traces().len(), 2);

    // Reject trace JSON with empty program_name
    let bad_path = sandbox.path().join("bad.tracelog.json");
    let mut bad_log = original.clone();
    bad_log.program_name = "   ".into();
    export_trace_log(&bad_log, &bad_path).unwrap();
    assert!(import_trace_log(&store, &bad_path).is_err());
}

#[test]
fn test_tracks_expanded_catalog_and_browser_whitelist() {
    let catalog = build_tracks_catalog();
    let ids: HashSet<&str> = catalog.iter().map(|t| t.id.as_str()).collect();
    assert_eq!(ids.len(), catalog.len(), "Every privacy track ID must be unique");

    for required in [
        "win.jumplists",
        "win.comdlg32",
        "win.applets_mru",
        "br.chrome.cookies",
        "br.chrome.autofill",
        "br.chrome.sessions",
        "br.edge.cookies",
        "br.edge.autofill",
        "br.edge.sessions",
        "br.brave.history",
        "br.brave.cookies",
        "br.brave.autofill",
        "br.brave.sessions",
        "br.opera.cache",
        "br.opera.history",
        "br.opera.cookies",
        "br.opera.autofill",
        "br.opera.sessions",
        "br.operagx.cache",
        "br.operagx.history",
        "br.operagx.cookies",
        "br.operagx.autofill",
        "br.operagx.sessions",
        "br.vivaldi.cache",
        "br.vivaldi.history",
        "br.vivaldi.cookies",
        "br.vivaldi.autofill",
        "br.vivaldi.sessions",
        "br.firefox.cache",
        "br.firefox.history",
        "br.firefox.cookies",
        "br.firefox.autofill",
        "br.firefox.sessions",
    ] {
        assert!(ids.contains(required), "Missing expected privacy track '{required}'");
    }

    // close_running_browsers_for_tracks MUST strictly ignore non-whitelisted processes
    let fake_item = TrackCleanerItem {
        id: "fake.sys".into(),
        category: TrackCategory::Windows,
        sub_group: "System".into(),
        name: "Fake".into(),
        description: "Must never kill non-browser processes".into(),
        requires_browser_closed: true,
        process_name_to_check: Some("explorer.exe".into()),
        estimated_bytes: 0,
        item_count: 0,
        selected: true,
    };
    assert_eq!(close_running_browsers_for_tracks(&[fake_item]), 0);
}

#[test]
fn test_scheduled_task_protection_and_winapps_guards() {
    // Scheduled task mutations MUST strictly refuse \Microsoft\* system paths
    let (en_ok, en_msg) = set_scheduled_task_enabled(r"\Microsoft\Windows\Defrag\", "ScheduledDefrag", false);
    assert!(!en_ok, "Must refuse disabling Microsoft system scheduled tasks");
    assert!(en_msg.to_lowercase().contains("protected"));

    let (del_ok, del_msg) = delete_scheduled_task(r"\Microsoft\Windows\UpdateOrchestrator\", "Schedule Scan");
    assert!(!del_ok, "Must refuse deleting Microsoft system scheduled tasks");
    assert!(del_msg.to_lowercase().contains("protected"));

    let (del_fwd_ok, _) = delete_scheduled_task("/microsoft/Windows/", "Anything");
    assert!(!del_fwd_ok, "Forward-slash Microsoft task paths must also be refused");

    let (add_empty_ok, _) = add_autorun_entry("", r"C:\Apps\demo.exe", false);
    assert!(!add_empty_ok);
    let (add_cmd_ok, _) = add_autorun_entry("Demo", "   ", false);
    assert!(!add_cmd_ok);

    // open_in_microsoft_store must reject invalid / injection package family names
    let bad_app = WindowsAppPackage {
        name: "Bad".into(),
        package_full_name: String::new(),
        package_family_name: "Bad&calc.exe".into(),
        publisher: String::new(),
        version: String::new(),
        architecture: String::new(),
        install_location: String::new(),
        is_framework: false,
        non_removable: false,
        signature_kind: String::new(),
        selected: false,
    };
    assert!(!open_in_microsoft_store(&bad_app));
}

#[test]
fn test_junk_report_aggregation_and_clean_with_empty_subdir_pruning() {
    // 1. Verify build_report_from_items aggregates totals & sorts categories and items by size descending
    let raw_items = vec![
        JunkFileItem {
            path: r"C:\Fake\small.tmp".into(),
            category: "User Temp".into(),
            size_bytes: 1_024,
            last_modified: "2026-12-20 10:00".into(),
            selected: true,
        },
        JunkFileItem {
            path: r"C:\Fake\shader.bin".into(),
            category: "GPU Shader Cache".into(),
            size_bytes: 8_000_000,
            last_modified: "2026-12-20 10:00".into(),
            selected: false,
        },
        JunkFileItem {
            path: r"C:\Fake\big_temp.dat".into(),
            category: "User Temp".into(),
            size_bytes: 2_500_000,
            last_modified: "2026-12-20 10:00".into(),
            selected: true,
        },
        JunkFileItem {
            path: r"C:\Fake\dump.dmp".into(),
            category: "Crash Dumps".into(),
            size_bytes: 500_000,
            last_modified: "2026-12-20 10:00".into(),
            selected: true,
        },
    ];

    let report = build_report_from_items(raw_items);
    assert_eq!(report.total_files, 4);
    assert_eq!(report.total_bytes, 1_024 + 8_000_000 + 2_500_000 + 500_000);
    assert_eq!(report.items[0].size_bytes, 8_000_000);
    assert_eq!(report.items[1].size_bytes, 2_500_000);
    assert_eq!(report.items[3].size_bytes, 1_024);

    assert_eq!(report.categories.len(), 3);
    assert_eq!(report.categories[0].category, "GPU Shader Cache");
    assert_eq!(report.categories[0].total_bytes, 8_000_000);
    assert_eq!(report.categories[0].file_count, 1);
    assert!(!report.categories[0].selected);

    assert_eq!(report.categories[1].category, "User Temp");
    assert_eq!(report.categories[1].total_bytes, 2_501_024);
    assert_eq!(report.categories[1].file_count, 2);
    assert!(report.categories[1].selected);
    assert_eq!(report.categories[1].root_hint, r"%TEMP%");

    assert_eq!(report.categories[2].category, "Crash Dumps");
    assert_eq!(report.categories[2].total_bytes, 500_000);

    // 2. Verify clean_junk_files_with_progress removes files + empty nested subdirs inside TempDir
    //    while preserving unselected files and never deleting the root Temp folder.
    let sandbox = TempDir::new().unwrap();
    let keep_file = sandbox.path().join("keep_unselected.txt");
    fs::write(&keep_file, b"keep-me").unwrap();

    let nested_a = sandbox.path().join("sub_a");
    let nested_b = nested_a.join("sub_b");
    fs::create_dir_all(&nested_b).unwrap();
    let f1 = nested_b.join("payload.bin");
    let f2 = nested_a.join("stale.tmp");
    fs::write(&f1, vec![0x42; 4096]).unwrap();
    fs::write(&f2, vec![0x24; 2048]).unwrap();

    let clean_items = vec![
        JunkFileItem {
            path: f1.to_string_lossy().to_string(),
            category: "User Temp".into(),
            size_bytes: 4096,
            last_modified: "2026-12-20 10:00".into(),
            selected: true,
        },
        JunkFileItem {
            path: f2.to_string_lossy().to_string(),
            category: "User Temp".into(),
            size_bytes: 2048,
            last_modified: "2026-12-20 10:00".into(),
            selected: true,
        },
        JunkFileItem {
            path: keep_file.to_string_lossy().to_string(),
            category: "User Temp".into(),
            size_bytes: 7,
            last_modified: "2026-12-20 10:00".into(),
            selected: false,
        },
    ];

    let mut progress_updates = Vec::new();
    let res = clean_junk_files_with_progress(&clean_items, false, false, |msg, pct| {
        progress_updates.push((msg, pct));
    });
    assert!(res.success);
    assert_eq!(res.items_processed, 2);
    assert_eq!(res.items_failed, 0);
    assert_eq!(res.bytes_freed, 6144);
    assert!(!f1.exists());
    assert!(!f2.exists());
    assert!(!nested_b.exists(), "Empty nested temp subdir sub_b should be pruned");
    assert!(!nested_a.exists(), "Empty parent temp subdir sub_a should be pruned");
    assert!(keep_file.is_file(), "Unselected file must remain untouched");
    assert!(std::env::temp_dir().is_dir(), "Root %TEMP% folder must never be removed");
    assert!(!progress_updates.is_empty());
    assert!((progress_updates.last().unwrap().1 - 100.0).abs() < f32::EPSILON);

    // 3. Verify scan_junk_report scans custom extra_folders using custom_patterns while honoring exclusions
    let iso_dir = TempDir::new_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let f_bak = iso_dir.path().join("stale.bak");
    let f_txt = iso_dir.path().join("notes.txt");
    fs::write(&f_bak, vec![7u8; 777]).unwrap();
    fs::write(&f_txt, vec![8u8; 888]).unwrap();

    let host_exclusions = vec![
        std::env::var("WINDIR").unwrap_or_else(|_| r"C:\Windows".into()),
        std::env::temp_dir().to_string_lossy().to_string(),
        std::env::var("LOCALAPPDATA").unwrap_or_default(),
        std::env::var("PROGRAMDATA").unwrap_or_default(),
        Path::new(&std::env::var("USERPROFILE").unwrap_or_default())
            .join("Downloads")
            .to_string_lossy()
            .to_string(),
    ];

    let custom_report = scan_junk_report(
        &["*.bak".into()],
        &[iso_dir.path().to_path_buf()],
        &host_exclusions,
    );
    assert_eq!(custom_report.total_files, 1);
    assert_eq!(custom_report.total_bytes, 777);
    assert_eq!(custom_report.categories.len(), 1);
    assert_eq!(custom_report.categories[0].category, "Custom Folder");
    assert!(custom_report.items[0].path.ends_with("stale.bak"));
}

#[test]
fn test_remove_broken_entries_batch_skips_healthy_and_blocks_protected() {
    let dir = TempDir::new().unwrap();
    let store = AppDataStore::new(Some(dir.path().to_path_buf()));

    let healthy = make_test_program(
        "healthy-app",
        "HealthyApp",
        "1.0.0",
        "Acme",
        r"C:\Windows",
        r"C:\Windows\regedit.exe",
        "",
        1024,
        "HKCU",
        true,
    );

    // 1. When no entries are marked broken, batch cleanup is a safe no-op
    let (removed0, failed0, msg0) = remove_broken_entries_batch(&store, std::slice::from_ref(&healthy));
    assert_eq!(removed0, 0);
    assert_eq!(failed0, 0);
    assert!(msg0.to_lowercase().contains("no broken"));

    // 2. Broken entry pointing to a protected non-Uninstall registry key MUST be refused
    let mut bad_broken = make_test_program(
        "broken-protected",
        "FakeBrokenSystem",
        "1.0.0",
        "Test",
        r"C:\__GhostMissingDir__",
        r"C:\__GhostMissingDir__\unins000.exe",
        "",
        0,
        "HKLM",
        true,
    );
    bad_broken.is_broken_entry = true;
    bad_broken.registry_key_path = r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion".into();

    let (removed1, failed1, msg1) = remove_broken_entries_batch(&store, &[healthy, bad_broken]);
    assert_eq!(removed1, 0);
    assert_eq!(failed1, 1);
    assert!(msg1.contains("1 failed"));
    assert!(store.load_history().is_empty(), "Refused entry must not pollute audit history");
}

#[test]
fn test_elevated_uninstall_manifest_refuses_non_uninstall_keys() {
    let dir = TempDir::new().unwrap();
    let manifest = dir.path().join("bad_keys_manifest.txt");

    // Mix of protected non-Uninstall keys (including the Uninstall root itself) — all must be refused
    fs::write(
        &manifest,
        "HKLM\\SOFTWARE\\Microsoft\\Windows\n\
         HKLM\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall\n\
         HKCU\\SOFTWARE\\GhostNonUninstallKey\n",
    )
    .unwrap();

    let failures = run_elevated_uninstall_key_delete_manifest(&manifest);
    assert_eq!(failures, 3, "Every non-direct-Uninstall key in manifest must be refused");
    assert!(!manifest.exists(), "Manifest file must always be cleaned up after execution");
    assert!(
        registry_key_exists(r"HKLM\SOFTWARE\Microsoft\Windows"),
        "Protected Windows key must remain untouched"
    );

    // Valid direct Uninstall entry that is already absent should succeed cleanly with 0 failures
    let clean_manifest = dir.path().join("absent_uninstall_manifest.txt");
    fs::write(
        &clean_manifest,
        "HKLM\\SOFTWARE\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\__GhostNonExistentTestEntry_999__\n",
    )
    .unwrap();
    let ok_code = run_elevated_uninstall_key_delete_manifest(&clean_manifest);
    assert_eq!(ok_code, 0);
    assert!(!clean_manifest.exists());
}

fn make_leftover(kind: LeftoverKind, path: &str, size_bytes: u64, selected: bool) -> LeftoverItem {
    LeftoverItem {
        kind,
        path: path.to_string(),
        detail: "test".into(),
        size_bytes,
        confidence: ConfidenceLevel::High,
        discovered_in_mode: ScanMode::Moderate,
        is_locked: false,
        locking_processes: Vec::new(),
        selected,
    }
}

#[test]
fn test_is_browser_web_app_distinguishes_pwas_from_real_browsers() {
    // Real host browsers (captured from live Windows Uninstall entries) MUST return false
    let edge_cmd = r#""C:\Program Files (x86)\Microsoft\Edge\Application\159.0.4402.72\Installer\setup.exe" --uninstall --msedge --channel=stable --system-level --verbose-logging"#;
    let edge_loc = r"C:\Program Files (x86)\Microsoft\Edge\Application";
    assert!(!is_browser_web_app(Some(edge_cmd), Some(edge_loc)));
    assert!(!is_browser_web_app_for_program("Microsoft Edge", Some(edge_cmd), Some(edge_loc)));
    assert!(!is_browser_web_app_for_program("Microsoft Edge", None, Some(edge_loc)));

    let chrome_cmd = r#""C:\Program Files\Google\Chrome\Application\159.0.8154.112\Installer\setup.exe" --uninstall --channel=stable --system-level --verbose-logging"#;
    let chrome_loc = r"C:\Program Files\Google\Chrome\Application";
    assert!(!is_browser_web_app(Some(chrome_cmd), Some(chrome_loc)));
    assert!(!is_browser_web_app_for_program("Google Chrome", Some(chrome_cmd), Some(chrome_loc)));
    assert!(!is_browser_web_app(
        Some("MsiExec.exe /X{12345678-1234-1234-1234-1234567890AB}"),
        Some(chrome_loc),
    ));

    let brave_cmd = r#""C:\Program Files\BraveSoftware\Brave-Browser\Application\159.1.101.67\Installer\setup.exe" --uninstall --system-level"#;
    let brave_loc = r"C:\Program Files\BraveSoftware\Brave-Browser\Application";
    assert!(!is_browser_web_app(Some(brave_cmd), Some(brave_loc)));

    let vivaldi_cmd = r#""C:\Users\Test\AppData\Local\Vivaldi\Application\6.9.0\Installer\setup.exe" --uninstall --vivaldi"#;
    let vivaldi_loc = r"C:\Users\Test\AppData\Local\Vivaldi\Application";
    assert!(!is_browser_web_app(Some(vivaldi_cmd), Some(vivaldi_loc)));

    // Real Chromium/Edge/Brave/Vivaldi PWAs MUST return true
    let chrome_pwa = r#""C:\Program Files\Google\Chrome\Application\chrome_proxy.exe" --profile-directory=Default --uninstall-app-id=caidcmannjgahlnbpmidmiecjcoiiigg"#;
    assert!(is_browser_web_app(Some(chrome_pwa), Some(chrome_loc)));
    assert!(is_browser_web_app_for_program("Gemini", Some(chrome_pwa), Some(chrome_loc)));
    assert!(is_browser_web_app(
        Some(r#""C:\Program Files (x86)\Microsoft\Edge\Application\msedge_proxy.exe" --app-id=abcdef123456"#),
        Some(edge_loc),
    ));
    assert!(is_browser_web_app(
        Some(r#""C:\Program Files\BraveSoftware\Brave-Browser\Application\brave_proxy.exe""#),
        Some(brave_loc),
    ));
    assert!(is_browser_web_app(
        Some(r#""C:\Users\Test\AppData\Local\Vivaldi\Application\vivaldi_proxy.exe""#),
        Some(vivaldi_loc),
    ));

    // Safety invariant: empty/absent uninstall string with shared browser dir stays true for non-browsers
    assert!(is_browser_web_app(None, Some(chrome_loc)));
    assert!(is_browser_web_app(Some(""), Some("C:/Program Files/Google/Chrome/Application")));
    assert!(is_browser_web_app_for_program("Gemini", None, Some(chrome_loc)));
}

#[test]
fn test_is_direct_uninstall_entry_variants() {
    assert!(is_direct_uninstall_entry(
        r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\MyApp"
    ));
    assert!(is_direct_uninstall_entry(
        r"HKLM\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\Microsoft Edge"
    ));
    assert!(is_direct_uninstall_entry(
        r"HKEY_LOCAL_MACHINE\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\Google Chrome"
    ));
    assert!(is_direct_uninstall_entry(
        r"HKCU\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\Gemini"
    ));

    // Must strictly reject Uninstall root, trailing slashes, empty/whitespace leaves, nested subkeys & non-Uninstall keys
    assert!(!is_direct_uninstall_entry(
        r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall"
    ));
    assert!(!is_direct_uninstall_entry(
        r"HKLM\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\"
    ));
    assert!(!is_direct_uninstall_entry(
        r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\MyApp\SubKey"
    ));
    assert!(!is_direct_uninstall_entry(
        r"HKCU\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\   "
    ));
    assert!(!is_direct_uninstall_entry(
        r"HKCU\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\Fake"
    ));
    assert!(!is_direct_uninstall_entry(r"HKLM\SOFTWARE\Microsoft\Windows"));
}

#[test]
fn test_leftover_requires_elevation_classification() {
    let pf = std::env::var("ProgramFiles").unwrap_or_else(|_| r"C:\Program Files".into());
    let temp = TempDir::new().unwrap();

    assert!(leftover_requires_elevation(&make_leftover(
        LeftoverKind::RegistryKey,
        r"HKLM\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\Microsoft Edge",
        0,
        true,
    )));
    assert!(leftover_requires_elevation(&make_leftover(
        LeftoverKind::RegistryKey,
        r"HKLM\SOFTWARE\CustomVendor\GhostDemo",
        0,
        true,
    )));
    assert!(leftover_requires_elevation(&make_leftover(
        LeftoverKind::RegistryKey,
        r"HKCR\GhostDemoFile",
        0,
        true,
    )));
    assert!(leftover_requires_elevation(&make_leftover(
        LeftoverKind::RegistryValue,
        r"HKLM\SOFTWARE\CustomVendor\GhostDemo::Setting",
        0,
        true,
    )));
    assert!(leftover_requires_elevation(&make_leftover(
        LeftoverKind::Folder,
        &format!(r"{pf}\__GhostTestApp_NoExist__"),
        0,
        true,
    )));

    // Protected, vendor roots, invalid value paths, HKCU and user temp must return false
    assert!(!leftover_requires_elevation(&make_leftover(
        LeftoverKind::RegistryKey,
        r"HKLM\SOFTWARE\Microsoft\Windows",
        0,
        true,
    )));
    assert!(!leftover_requires_elevation(&make_leftover(
        LeftoverKind::RegistryKey,
        r"HKLM\SOFTWARE\Google",
        0,
        true,
    )));
    assert!(!leftover_requires_elevation(&make_leftover(
        LeftoverKind::RegistryValue,
        r"HKLM\SOFTWARE\Microsoft\Windows::Blocked",
        0,
        true,
    )));
    assert!(!leftover_requires_elevation(&make_leftover(
        LeftoverKind::RegistryValue,
        r"HKLM\SOFTWARE\CustomVendor\NoSeparator",
        0,
        true,
    )));
    assert!(!leftover_requires_elevation(&make_leftover(
        LeftoverKind::RegistryKey,
        r"HKCU\SOFTWARE\GhostDemo",
        0,
        true,
    )));
    assert!(!leftover_requires_elevation(&make_leftover(
        LeftoverKind::Folder,
        r"C:\Windows\System32",
        0,
        true,
    )));
    assert!(!leftover_requires_elevation(&make_leftover(
        LeftoverKind::Folder,
        &format!(r"{pf}\Google"),
        0,
        true,
    )));
    assert!(!leftover_requires_elevation(&make_leftover(
        LeftoverKind::Folder,
        &temp.path().to_string_lossy(),
        0,
        true,
    )));
}

#[test]
fn test_delete_leftovers_refuses_protected_and_deletes_temp_items() {
    let dir = TempDir::new().unwrap();
    let temp_file = dir.path().join("stale_leftover.dat");
    fs::write(&temp_file, vec![0xAA; 2048]).unwrap();

    let temp_folder = dir.path().join("stale_app_dir");
    fs::create_dir_all(temp_folder.join("nested")).unwrap();
    fs::write(temp_folder.join("nested").join("cache.bin"), vec![0xBB; 4096]).unwrap();

    let unselected_file = dir.path().join("keep_me.dat");
    fs::write(&unselected_file, vec![0xCC; 128]).unwrap();

    let pf = std::env::var("ProgramFiles").unwrap_or_else(|_| r"C:\Program Files".into());
    let vendor_dir = format!(r"{pf}\Google");

    let items = vec![
        make_leftover(LeftoverKind::RegistryKey, r"HKLM\SOFTWARE\Microsoft\Windows", 0, true),
        make_leftover(LeftoverKind::RegistryKey, r"HKLM\SOFTWARE\Google", 0, true),
        make_leftover(
            LeftoverKind::RegistryValue,
            r"HKLM\SOFTWARE\Microsoft\Windows::TestVal",
            0,
            true,
        ),
        make_leftover(LeftoverKind::RegistryValue, r"HKCU\SOFTWARE\MissingSeparator", 0, true),
        make_leftover(LeftoverKind::Folder, r"C:\Windows\System32", 0, true),
        make_leftover(
            LeftoverKind::File,
            r"C:\Windows\__GhostRefusedNonExistent_9999__.tmp",
            0,
            true,
        ),
        make_leftover(LeftoverKind::Folder, &vendor_dir, 0, true),
        make_leftover(LeftoverKind::File, &temp_file.to_string_lossy(), 2048, true),
        make_leftover(LeftoverKind::Folder, &temp_folder.to_string_lossy(), 4096, true),
        make_leftover(LeftoverKind::File, &unselected_file.to_string_lossy(), 128, false),
    ];

    let res = delete_leftovers(&items, false, false);
    assert!(!res.success);
    assert_eq!(res.items_processed, 2);
    assert_eq!(res.items_failed, 7);
    assert_eq!(res.bytes_freed, 6144);
    assert_eq!(res.failed_paths.len(), 7);
    assert_eq!(res.errors.len(), 7);
    assert!(res.failed_paths.iter().any(|p| p == r"HKLM\SOFTWARE\Microsoft\Windows"));
    assert!(res.failed_paths.iter().any(|p| p == r"HKLM\SOFTWARE\Google"));
    assert!(res.failed_paths.iter().any(|p| p == &vendor_dir));
    assert!(res.failed_paths.iter().any(|p| p == r"C:\Windows\__GhostRefusedNonExistent_9999__.tmp"));
    assert!(!temp_file.exists());
    assert!(!temp_folder.exists());
    assert!(unselected_file.is_file());

    // Clean single deletion leaves failed_paths empty and succeeds
    let clean_file = dir.path().join("clean_single.dat");
    fs::write(&clean_file, vec![0x55; 512]).unwrap();
    let ok_res = delete_leftovers(
        &[make_leftover(LeftoverKind::File, &clean_file.to_string_lossy(), 512, true)],
        false,
        false,
    );
    assert!(ok_res.success);
    assert_eq!(ok_res.items_processed, 1);
    assert_eq!(ok_res.items_failed, 0);
    assert_eq!(ok_res.bytes_freed, 512);
    assert!(ok_res.failed_paths.is_empty());
    assert!(!clean_file.exists());
}

#[test]
fn test_elevated_leftover_delete_manifest_enforces_safelists_and_writes_result_json() {
    let dir = TempDir::new().unwrap();
    let temp_file = dir.path().join("elev_ok.dat");
    fs::write(&temp_file, vec![0x11; 1024]).unwrap();

    let temp_folder = dir.path().join("elev_ok_dir");
    fs::create_dir_all(&temp_folder).unwrap();
    fs::write(temp_folder.join("a.bin"), vec![0x22; 512]).unwrap();

    let pf = std::env::var("ProgramFiles").unwrap_or_else(|_| r"C:\Program Files".into());
    let vendor_dir = format!(r"{pf}\Google");

    let manifest_items = vec![
        make_leftover(LeftoverKind::RegistryKey, r"HKLM\SOFTWARE\Microsoft\Windows", 0, true),
        make_leftover(LeftoverKind::RegistryKey, r"HKLM\SOFTWARE\Google", 0, true),
        make_leftover(LeftoverKind::Folder, r"C:\Windows", 0, true),
        make_leftover(LeftoverKind::Folder, &vendor_dir, 0, true),
        make_leftover(LeftoverKind::File, &temp_file.to_string_lossy(), 1024, true),
        make_leftover(LeftoverKind::Folder, &temp_folder.to_string_lossy(), 512, true),
    ];

    let manifest_path = dir.path().join("ghost_del_leftovers_test.json");
    let result_path = elevated_result_path_for_manifest(&manifest_path);
    let payload = serde_json::json!({
        "items": manifest_items,
        "send_to_recycle_bin": false,
        "schedule_reboot_for_locked": false,
    });
    fs::write(&manifest_path, serde_json::to_string(&payload).unwrap()).unwrap();

    let failures = run_elevated_leftover_delete_manifest(&manifest_path);
    assert_eq!(failures, 4, "All 4 protected/vendor-root items must be refused");
    assert!(!manifest_path.exists(), "Manifest file must always be removed");
    assert!(result_path.is_file(), "Sibling result JSON must be written");

    let res: OperationResult =
        serde_json::from_str(&fs::read_to_string(&result_path).unwrap()).unwrap();
    assert!(!res.success);
    assert_eq!(res.items_processed, 2);
    assert_eq!(res.items_failed, 4);
    assert_eq!(res.bytes_freed, 1536);
    assert_eq!(res.failed_paths.len(), 4);
    assert!(!temp_file.exists());
    assert!(!temp_folder.exists());
    assert!(registry_key_exists(r"HKLM\SOFTWARE\Microsoft\Windows"));

    let _ = fs::remove_file(&result_path);

    // Malformed manifest JSON must return exit code 1 and remove manifest
    let bad_manifest = dir.path().join("bad_manifest.json");
    fs::write(&bad_manifest, "{not valid json").unwrap();
    assert_eq!(run_elevated_leftover_delete_manifest(&bad_manifest), 1);
    assert!(!bad_manifest.exists());
}

#[test]
fn test_direct_run_keys_hku_parsing_and_custom_exclusions_in_delete() {
    // Direct Run/RunOnce keys allow explicit traced value deletion; subkeys & other MS keys stay blocked
    assert!(is_direct_run_key(r"HKCU\SOFTWARE\Microsoft\Windows\CurrentVersion\Run"));
    assert!(is_direct_run_key(r"HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows\CurrentVersion\RunOnce"));
    assert!(is_direct_run_key(r"HKLM\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Run"));
    assert!(!is_direct_run_key(r"HKCU\SOFTWARE\Microsoft\Windows\CurrentVersion\Run\SubKey"));
    assert!(!is_direct_run_key(r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion"));

    // HKLM\...\Run::<val> requires elevation; (Default) on Run must remain refused/false
    assert!(leftover_requires_elevation(&make_leftover(
        LeftoverKind::RegistryValue,
        r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Run::TracedApp",
        0,
        true,
    )));
    assert!(!leftover_requires_elevation(&make_leftover(
        LeftoverKind::RegistryValue,
        r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Run::(Default)",
        0,
        true,
    )));

    // HKU / HKEY_USERS parsing works
    assert!(parse_registry_path(r"HKU\.DEFAULT\Software\Acme").is_some());
    assert!(parse_registry_path(r"HKEY_USERS\.DEFAULT\Software\Acme").is_some());

    // Custom exclusions are honored during delete_leftovers_with_exclusions
    let dir = TempDir::new().unwrap();
    let keep_dir = dir.path().join("KeepByExclusion");
    fs::create_dir_all(&keep_dir).unwrap();
    let keep_file = keep_dir.join("important.dat");
    fs::write(&keep_file, vec![0x77; 256]).unwrap();

    let remove_file = dir.path().join("removable.dat");
    fs::write(&remove_file, vec![0x88; 256]).unwrap();

    let items = vec![
        make_leftover(LeftoverKind::File, &keep_file.to_string_lossy(), 256, true),
        make_leftover(LeftoverKind::File, &remove_file.to_string_lossy(), 256, true),
    ];
    let excluded_dirs = vec![keep_dir.to_string_lossy().to_string()];
    let res = delete_leftovers_with_exclusions(&items, false, false, &excluded_dirs, &[]);
    assert!(!res.success);
    assert_eq!(res.items_processed, 1);
    assert_eq!(res.items_failed, 1);
    assert_eq!(res.failed_paths, vec![keep_file.to_string_lossy().to_string()]);
    assert!(keep_file.is_file(), "Custom-excluded file must never be deleted");
    assert!(!remove_file.exists(), "Non-excluded file must be deleted");
}
