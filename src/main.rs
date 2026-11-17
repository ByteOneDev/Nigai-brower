//! Processus principal du navigateur.

use cef::*;
use nimaigai::app::NimaigaiApp;

fn main() {
    #[cfg(target_os = "macos")]
    let _loader = {
        let loader = library_loader::LibraryLoader::new(
            &std::env::current_exe().expect("exécutable"),
            false,
        );
        assert!(
            loader.load(),
            "Chromium Embedded Framework introuvable (lancer depuis le bundle .app)"
        );
        loader
    };
    let _ = api_hash(sys::CEF_API_VERSION_LAST, 0);

    #[cfg(target_os = "macos")]
    nimaigai::mac::setup_application();

    let args = args::Args::new();
    let mut app = NimaigaiApp::new();

    // Les processus enfants passent par l'auxiliaire ; ici on ne doit jamais en être un.
    let code = execute_process(
        Some(args.as_main_args()),
        Some(&mut app),
        std::ptr::null_mut(),
    );
    if code >= 0 {
        std::process::exit(code);
    }

    let data = nimaigai::state::data_dir();
    let settings = Settings {
        no_sandbox: !cfg!(feature = "sandbox") as _,
        root_cache_path: CefString::from(data.to_string_lossy().as_ref()),
        cache_path: CefString::from(data.join("Profil").to_string_lossy().as_ref()),
        persist_session_cookies: 1,
        locale: CefString::from("fr"),
        accept_language_list: CefString::from("fr-FR,fr,en-US,en"),
        background_color: 0xFFEC_EEF2,
        log_severity: LogSeverity::WARNING,
        keychain_service_name: CefString::from("Nimaigai Safe Storage"),
        keychain_account_name: CefString::from("Nimaigai"),
        ..Default::default()
    };
    assert_eq!(
        initialize(
            Some(args.as_main_args()),
            Some(&settings),
            Some(&mut app),
            std::ptr::null_mut()
        ),
        1,
        "initialisation de Chromium impossible"
    );

    #[cfg(target_os = "macos")]
    let _delegate = nimaigai::mac::setup_app_delegate();

    run_message_loop();
    shutdown();
}
