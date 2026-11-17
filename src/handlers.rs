//! Gestionnaires CEF. Ils ne font que relayer vers `ui`, qui détient l'état (thread UI).

use crate::ui::{self, Role};
use cef::*;

const EVENTFLAG_SHIFT: u32 = 1 << 1;
const EVENTFLAG_CONTROL: u32 = 1 << 2;
const EVENTFLAG_ALT: u32 = 1 << 3;
const EVENTFLAG_COMMAND: u32 = 1 << 7;

fn cef_str(s: Option<&CefString>) -> String {
    s.map(CefString::to_string).unwrap_or_default()
}

fn browser_id(browser: &Option<&mut Browser>) -> Option<i32> {
    browser.as_ref().map(|b| b.identifier())
}

// — Délégué des vues de navigateur : associe chaque navigateur créé à son rôle —

wrap_browser_view_delegate! {
    pub struct NmBrowserViewDelegate {
        role: Role,
    }

    impl ViewDelegate {}

    impl BrowserViewDelegate {
        fn on_browser_created(&self, _browser_view: Option<&mut BrowserView>, browser: Option<&mut Browser>) {
            if let Some(browser) = browser {
                ui::on_browser_created(self.role, browser.clone());
            }
        }

        fn browser_runtime_style(&self) -> RuntimeStyle {
            RuntimeStyle::ALLOY
        }
    }
}

// — Client commun à toutes les vues (interface et pages web) —

wrap_client! {
    pub struct NmClient;

    impl Client {
        fn display_handler(&self) -> Option<DisplayHandler> {
            Some(NmDisplayHandler::new())
        }
        fn life_span_handler(&self) -> Option<LifeSpanHandler> {
            Some(NmLifeSpanHandler::new())
        }
        fn load_handler(&self) -> Option<LoadHandler> {
            Some(NmLoadHandler::new())
        }
        fn keyboard_handler(&self) -> Option<KeyboardHandler> {
            Some(NmKeyboardHandler::new())
        }
        fn request_handler(&self) -> Option<RequestHandler> {
            Some(NmRequestHandler::new())
        }
        fn drag_handler(&self) -> Option<DragHandler> {
            Some(NmDragHandler::new())
        }
        fn context_menu_handler(&self) -> Option<ContextMenuHandler> {
            Some(NmContextMenuHandler::new())
        }
        fn download_handler(&self) -> Option<DownloadHandler> {
            Some(NmDownloadHandler::new())
        }
    }
}

wrap_display_handler! {
    struct NmDisplayHandler;

    impl DisplayHandler {
        fn on_address_change(&self, browser: Option<&mut Browser>, frame: Option<&mut Frame>, url: Option<&CefString>) {
            let is_main = frame.map(|f| f.is_main() != 0).unwrap_or(false);
            if let (true, Some(id)) = (is_main, browser_id(&browser)) {
                ui::on_address_change(id, cef_str(url));
            }
        }

        fn on_title_change(&self, browser: Option<&mut Browser>, title: Option<&CefString>) {
            if let Some(id) = browser_id(&browser) {
                ui::on_title_change(id, cef_str(title));
            }
        }

        fn on_fullscreen_mode_change(&self, browser: Option<&mut Browser>, fullscreen: ::std::os::raw::c_int) {
            if let Some(id) = browser_id(&browser) {
                ui::on_fullscreen(id, fullscreen != 0);
            }
        }

        fn on_console_message(
            &self,
            browser: Option<&mut Browser>,
            _level: LogSeverity,
            message: Option<&CefString>,
            source: Option<&CefString>,
            line: ::std::os::raw::c_int,
        ) -> ::std::os::raw::c_int {
            let Some(id) = browser_id(&browser) else { return 0 };
            let message = cef_str(message);
            match ui::role_of(id) {
                // Canal interface → Rust : uniquement depuis les vues de l'interface.
                Some(Role::Chrome) | Some(Role::Popup) => {
                    if let Some(payload) = message.strip_prefix(ui::MESSAGE_PREFIX) {
                        ui::on_ui_message(id, payload.to_owned());
                    } else {
                        eprintln!("[ui] {message} ({}:{line})", cef_str(source));
                    }
                    1
                }
                // Les journaux des pages web ne sont pas affichés.
                _ => 1,
            }
        }
    }
}

wrap_life_span_handler! {
    struct NmLifeSpanHandler;

    impl LifeSpanHandler {
        fn on_before_popup(
            &self,
            browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            _popup_id: ::std::os::raw::c_int,
            target_url: Option<&CefString>,
            _target_frame_name: Option<&CefString>,
            _target_disposition: WindowOpenDisposition,
            _user_gesture: ::std::os::raw::c_int,
            _popup_features: Option<&PopupFeatures>,
            _window_info: Option<&mut WindowInfo>,
            _client: Option<&mut Option<Client>>,
            _settings: Option<&mut BrowserSettings>,
            _extra_info: Option<&mut Option<DictionaryValue>>,
            _no_javascript_access: Option<&mut ::std::os::raw::c_int>,
        ) -> ::std::os::raw::c_int {
            // Pas de fenêtres surgissantes : la cible s'ouvre dans un nouvel onglet.
            if let Some(id) = browser_id(&browser) {
                ui::open_from_page(id, cef_str(target_url));
            }
            1
        }

        fn on_after_created(&self, browser: Option<&mut Browser>) {
            if let Some(browser) = browser {
                ui::on_after_created(browser.clone());
            }
        }

        fn do_close(&self, _browser: Option<&mut Browser>) -> ::std::os::raw::c_int {
            0
        }

        fn on_before_close(&self, browser: Option<&mut Browser>) {
            if let Some(id) = browser_id(&browser) {
                ui::on_before_close(id);
            }
        }
    }
}

wrap_load_handler! {
    struct NmLoadHandler;

    impl LoadHandler {
        fn on_loading_state_change(
            &self,
            browser: Option<&mut Browser>,
            is_loading: ::std::os::raw::c_int,
            can_go_back: ::std::os::raw::c_int,
            can_go_forward: ::std::os::raw::c_int,
        ) {
            if let Some(id) = browser_id(&browser) {
                ui::on_loading_state(id, is_loading != 0, can_go_back != 0, can_go_forward != 0);
            }
        }

        fn on_load_start(&self, browser: Option<&mut Browser>, frame: Option<&mut Frame>, _transition_type: TransitionType) {
            let is_main = frame.map(|f| f.is_main() != 0).unwrap_or(false);
            if let (true, Some(id)) = (is_main, browser_id(&browser)) {
                ui::on_main_frame_load_start(id);
            }
        }
    }
}

wrap_keyboard_handler! {
    struct NmKeyboardHandler;

    impl KeyboardHandler {
        fn on_pre_key_event(
            &self,
            _browser: Option<&mut Browser>,
            event: Option<&KeyEvent>,
            _os_event: *mut u8,
            _is_keyboard_shortcut: Option<&mut ::std::os::raw::c_int>,
        ) -> ::std::os::raw::c_int {
            let Some(event) = event else { return 0 };
            if event.type_ != KeyEventType::RAWKEYDOWN {
                return 0;
            }
            let m = event.modifiers;
            let shortcut = ui::Shortcut {
                key: event.windows_key_code,
                cmd: m & EVENTFLAG_COMMAND != 0,
                shift: m & EVENTFLAG_SHIFT != 0,
                ctrl: m & EVENTFLAG_CONTROL != 0,
                alt: m & EVENTFLAG_ALT != 0,
            };
            ui::on_shortcut(shortcut) as _
        }
    }
}

wrap_request_handler! {
    struct NmRequestHandler;

    impl RequestHandler {
        fn on_before_browse(
            &self,
            browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            request: Option<&mut Request>,
            _user_gesture: ::std::os::raw::c_int,
            _is_redirect: ::std::os::raw::c_int,
        ) -> ::std::os::raw::c_int {
            let Some(id) = browser_id(&browser) else { return 0 };
            let url = request.map(|r| CefString::from(&r.url()).to_string()).unwrap_or_default();
            let is_main = frame.map(|f| f.is_main() != 0).unwrap_or(false);
            // L'interface ne peut jamais quitter ses propres fichiers.
            if ui::allow_navigation(id, &url, is_main) { 0 } else { 1 }
        }

        fn on_open_urlfrom_tab(
            &self,
            browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            target_url: Option<&CefString>,
            _target_disposition: WindowOpenDisposition,
            _user_gesture: ::std::os::raw::c_int,
        ) -> ::std::os::raw::c_int {
            // ⌘ clic / clic milieu : nouvel onglet.
            if let Some(id) = browser_id(&browser) {
                ui::open_from_page(id, cef_str(target_url));
            }
            1
        }

        fn resource_request_handler(
            &self,
            browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            _request: Option<&mut Request>,
            _is_navigation: ::std::os::raw::c_int,
            _is_download: ::std::os::raw::c_int,
            _request_initiator: Option<&CefString>,
            _disable_default_handling: Option<&mut ::std::os::raw::c_int>,
        ) -> Option<ResourceRequestHandler> {
            let id = browser_id(&browser).unwrap_or(-1);
            Some(crate::blocker::NmResourceRequestHandler::new(id))
        }

        fn on_render_process_terminated(
            &self,
            browser: Option<&mut Browser>,
            _status: TerminationStatus,
            _error_code: ::std::os::raw::c_int,
            _error_string: Option<&CefString>,
        ) {
            if let Some(id) = browser_id(&browser) {
                ui::on_render_process_terminated(id);
            }
        }
    }
}

wrap_drag_handler! {
    struct NmDragHandler;

    impl DragHandler {
        fn on_draggable_regions_changed(
            &self,
            browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            regions: Option<&[DraggableRegion]>,
        ) {
            if let Some(id) = browser_id(&browser) {
                ui::on_draggable_regions(id, regions.map(<[DraggableRegion]>::to_vec).unwrap_or_default());
            }
        }
    }
}

wrap_context_menu_handler! {
    struct NmContextMenuHandler;

    impl ContextMenuHandler {
        fn on_before_context_menu(
            &self,
            browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            _params: Option<&mut ContextMenuParams>,
            model: Option<&mut MenuModel>,
        ) {
            // Pas de menu contextuel « Chromium » sur l'interface elle-même.
            let is_ui = browser_id(&browser)
                .and_then(ui::role_of)
                .is_some_and(|r| matches!(r, Role::Chrome | Role::Popup));
            if let (true, Some(model)) = (is_ui, model) {
                model.clear();
            }
        }
    }
}

wrap_download_handler! {
    struct NmDownloadHandler;

    impl DownloadHandler {
        fn on_before_download(
            &self,
            _browser: Option<&mut Browser>,
            download_item: Option<&mut DownloadItem>,
            suggested_name: Option<&CefString>,
            callback: Option<&mut BeforeDownloadCallback>,
        ) -> ::std::os::raw::c_int {
            let (Some(_item), Some(callback)) = (download_item, callback) else { return 0 };
            let name = sanitize_file_name(&cef_str(suggested_name));
            let dir = std::env::var_os("HOME")
                .map(std::path::PathBuf::from)
                .unwrap_or_default()
                .join("Downloads");
            let path = unique_path(&dir, &name);
            callback.cont(Some(&CefString::from(path.to_string_lossy().as_ref())), 0);
            1
        }

        fn on_download_updated(
            &self,
            browser: Option<&mut Browser>,
            download_item: Option<&mut DownloadItem>,
            callback: Option<&mut DownloadItemCallback>,
        ) {
            let Some(item) = download_item else { return };
            if item.is_valid() == 0 {
                return;
            }
            let status = if item.is_complete() != 0 {
                "complete"
            } else if item.is_canceled() != 0 {
                "canceled"
            } else if item.is_interrupted() != 0 {
                "interrupted"
            } else {
                "in_progress"
            };
            let path = CefString::from(&item.full_path()).to_string();
            let name = std::path::Path::new(&path)
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| CefString::from(&item.suggested_file_name()).to_string());
            ui::on_download(ui::DownloadUpdate {
                browser_id: browser_id(&browser),
                id: item.id(),
                url: CefString::from(&item.url()).to_string(),
                name,
                path,
                received: item.received_bytes(),
                total: item.total_bytes(),
                status,
                callback: callback.map(|c| c.clone()),
            });
        }
    }
}

fn sanitize_file_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if matches!(c, '/' | ':' | '\0') {
                '_'
            } else {
                c
            }
        })
        .collect();
    let cleaned = cleaned.trim_start_matches('.').trim();
    if cleaned.is_empty() {
        "telechargement".into()
    } else {
        cleaned.into()
    }
}

fn unique_path(dir: &std::path::Path, name: &str) -> std::path::PathBuf {
    let candidate = dir.join(name);
    if !candidate.exists() {
        return candidate;
    }
    let (stem, ext) = match name.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() => (s.to_string(), format!(".{e}")),
        _ => (name.to_string(), String::new()),
    };
    (1..1000)
        .map(|i| dir.join(format!("{stem} ({i}){ext}")))
        .find(|p| !p.exists())
        .unwrap_or(candidate)
}

// — Fenêtre principale —

wrap_window_delegate! {
    pub struct NmWindowDelegate {}

    impl ViewDelegate {
        fn preferred_size(&self, _view: Option<&mut View>) -> Size {
            Size { width: 1400, height: 880 }
        }

        fn minimum_size(&self, _view: Option<&mut View>) -> Size {
            Size { width: 860, height: 540 }
        }
    }

    impl PanelDelegate {}

    impl WindowDelegate {
        fn on_window_created(&self, window: Option<&mut Window>) {
            if let Some(window) = window {
                ui::on_window_created(window.clone());
            }
        }

        fn on_window_destroyed(&self, _window: Option<&mut Window>) {
            ui::on_window_destroyed();
        }

        fn can_close(&self, _window: Option<&mut Window>) -> ::std::os::raw::c_int {
            ui::can_close() as _
        }

        fn is_frameless(&self, _window: Option<&mut Window>) -> ::std::os::raw::c_int {
            1
        }

        fn can_resize(&self, _window: Option<&mut Window>) -> ::std::os::raw::c_int {
            1
        }

        fn can_maximize(&self, _window: Option<&mut Window>) -> ::std::os::raw::c_int {
            1
        }

        fn can_minimize(&self, _window: Option<&mut Window>) -> ::std::os::raw::c_int {
            1
        }

        fn with_standard_window_buttons(&self, _window: Option<&mut Window>) -> ::std::os::raw::c_int {
            1
        }

        fn titlebar_height(&self, _window: Option<&mut Window>, titlebar_height: Option<&mut f32>) -> ::std::os::raw::c_int {
            // Centre les feux de la fenêtre sur la barre d'outils de la barre latérale (DA §11).
            if let Some(h) = titlebar_height {
                *h = 60.0;
                1
            } else {
                0
            }
        }

        fn window_runtime_style(&self) -> RuntimeStyle {
            RuntimeStyle::ALLOY
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noms_de_fichiers() {
        assert_eq!(sanitize_file_name("../../etc/passwd"), "_.._etc_passwd");
        assert_eq!(sanitize_file_name(""), "telechargement");
        assert_eq!(sanitize_file_name("rapport.pdf"), "rapport.pdf");
    }
}

// — Contexte de la session privée —

wrap_request_context_handler! {
    pub struct NmPrivateContextHandler {}

    impl RequestContextHandler {
        fn on_request_context_initialized(&self, request_context: Option<&mut RequestContext>) {
            if let Some(ctx) = request_context {
                let ctx = ctx.clone();
                // Appelé sur le thread UI ; on sort de la pile d'appel de CEF par prudence.
                ui::defer(move || ui::on_private_context_ready(ctx));
            }
        }
    }
}
