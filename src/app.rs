//! Application CEF : interrupteurs de vie privée, démarrage de l'interface, script anti-empreinte
//! dans les processus de rendu.

use crate::privacy;
use cef::*;

wrap_app! {
    pub struct NimaigaiApp;

    impl App {
        fn on_before_command_line_processing(
            &self,
            process_type: Option<&CefString>,
            command_line: Option<&mut CommandLine>,
        ) {
            // Chaîne vide = processus principal.
            let is_browser = process_type.map(|p| p.to_string().is_empty()).unwrap_or(true);
            if let (true, Some(command_line)) = (is_browser, command_line) {
                privacy::apply_switches(command_line);
                // En développement, pas de demande d'accès au trousseau à chaque compilation.
                if cfg!(debug_assertions) {
                    command_line.append_switch(Some(&CefString::from("use-mock-keychain")));
                }
                // Diagnostic : NIMAIGAI_NETLOG=/chemin/netlog.json enregistre toutes les requêtes.
                if let Some(path) = std::env::var_os("NIMAIGAI_NETLOG") {
                    command_line.append_switch_with_value(
                        Some(&CefString::from("log-net-log")),
                        Some(&CefString::from(path.to_string_lossy().as_ref())),
                    );
                }
            }
        }

        fn browser_process_handler(&self) -> Option<BrowserProcessHandler> {
            Some(NmBrowserProcessHandler::new())
        }

        fn render_process_handler(&self) -> Option<RenderProcessHandler> {
            Some(NmRenderProcessHandler::new())
        }
    }
}

wrap_browser_process_handler! {
    struct NmBrowserProcessHandler;

    impl BrowserProcessHandler {
        fn on_context_initialized(&self) {
            crate::blocker::start();
            crate::ui::start();
        }

        fn on_before_child_process_launch(&self, command_line: Option<&mut CommandLine>) {
            if let Some(command_line) = command_line {
                let seed = privacy::session_seed().to_string();
                command_line.append_switch_with_value(
                    Some(&CefString::from(privacy::SEED_SWITCH)),
                    Some(&CefString::from(seed.as_str())),
                );
            }
        }
    }
}

thread_local! {
    /// Indications par navigateur, reçues à sa création : (anti-empreinte, privé).
    static BROWSER_FLAGS: std::cell::RefCell<std::collections::HashMap<i32, (bool, bool)>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
}

/// En session privée, WebRTC est retiré des pages : il pourrait révéler l'adresse IP réelle
/// (défense en profondeur, en plus de la préférence « UDP uniquement via le proxy »).
const PRIVATE_JS: &str = r#"(() => {
  for (const name of ['RTCPeerConnection', 'webkitRTCPeerConnection', 'RTCDataChannel', 'RTCSessionDescription', 'RTCIceCandidate']) {
    try { Object.defineProperty(window, name, { value: undefined, configurable: false, writable: false }); } catch (_) {}
  }
})();"#;

wrap_render_process_handler! {
    struct NmRenderProcessHandler;

    impl RenderProcessHandler {
        fn on_browser_created(&self, browser: Option<&mut Browser>, extra_info: Option<&mut DictionaryValue>) {
            let Some(browser) = browser else { return };
            let flag = |name: &str, default: bool| {
                extra_info
                    .as_ref()
                    .filter(|d| d.has_key(Some(&CefString::from(name))) != 0)
                    .map(|d| d.bool(Some(&CefString::from(name))) != 0)
                    .unwrap_or(default)
            };
            let flags = (flag("fp", true), flag("private", false));
            BROWSER_FLAGS.with(|m| m.borrow_mut().insert(browser.identifier(), flags));
        }

        fn on_browser_destroyed(&self, browser: Option<&mut Browser>) {
            if let Some(browser) = browser {
                BROWSER_FLAGS.with(|m| m.borrow_mut().remove(&browser.identifier()));
            }
        }

        fn on_context_created(
            &self,
            browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            context: Option<&mut V8Context>,
        ) {
            let (Some(frame), Some(context)) = (frame, context) else { return };
            let url = CefString::from(&frame.url()).to_string();
            // Uniquement les pages web : l'interface n'est pas concernée.
            if !(url.starts_with("http://") || url.starts_with("https://")) {
                return;
            }
            let (fp, private) = browser
                .map(|b| b.identifier())
                .and_then(|id| BROWSER_FLAGS.with(|m| m.borrow().get(&id).copied()))
                .unwrap_or((true, false));
            let eval = |code: &str| {
                let code = CefString::from(code);
                let mut retval = None;
                let mut exception = None;
                context.eval(Some(&code), None, 0, Some(&mut retval), Some(&mut exception));
            };
            if private {
                eval(PRIVATE_JS);
            }
            if fp || private {
                eval(renderer_script());
            }
        }
    }
}

/// Script anti-empreinte, construit une fois par processus de rendu avec la graine de session.
fn renderer_script() -> &'static String {
    use std::sync::OnceLock;
    static SCRIPT: OnceLock<String> = OnceLock::new();
    SCRIPT.get_or_init(|| {
        let seed = command_line_get_global()
            .map(|cl| {
                CefString::from(&cl.switch_value(Some(&CefString::from(privacy::SEED_SWITCH))))
                    .to_string()
            })
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or_else(privacy::session_seed);
        privacy::fingerprint_script(seed)
    })
}
