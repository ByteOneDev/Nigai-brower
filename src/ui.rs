//! Fenêtre, vues et logique du navigateur. Tout vit sur le thread UI de CEF.
//!
//! Disposition (CEF Views, style Alloy) :
//! - la vue « chrome » remplit la fenêtre : cadre, textures, barre latérale, page d'accueil et pages
//!   internes (Paramètres, Bibliothèque, Tableau créatif, tutoriel) (`ui/app.html?view=chrome`) ;
//! - une superposition « contenu » placée exactement sur la zone de contenu de la DA, qui contient
//!   un navigateur par onglet (un seul visible, ou deux en écran partagé) ;
//! - une superposition « popup » au-dessus de tout : barre de commande et sélecteur de thème.
//!
//! L'interface parle à Rust par `console.log(MESSAGE_PREFIX + json)` (accepté uniquement depuis les
//! vues de l'interface) ; Rust répond avec `nimaigai.receive(état)`.

use crate::{
    blocker,
    handlers::{NmBrowserViewDelegate, NmClient, NmWindowDelegate},
    privacy,
    state::{self, Board, Download, Favorite, Folder, Site, SpaceTheme, State, Tab},
    tor,
};
use cef::*;
use serde_json::{Value as Json, json};
use std::{
    cell::RefCell,
    collections::HashMap,
    time::{Instant, SystemTime, UNIX_EPOCH},
};

pub const MESSAGE_PREFIX: &str = "\u{1}nmg";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Chrome,
    Popup,
    Tab(u64),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PopupKind {
    Cmd,
    Theme,
}

/// Pages internes, dessinées par la vue « chrome » à la place des pages web.
#[derive(Clone, Debug, PartialEq)]
enum Page {
    Settings(String),
    Library(String),
    Board(u64),
    Tutorial,
}

impl Page {
    fn json(&self) -> Json {
        match self {
            Page::Settings(section) => json!({ "kind": "settings", "section": section }),
            Page::Library(tab) => json!({ "kind": "library", "tab": tab }),
            Page::Board(id) => json!({ "kind": "board", "id": id }),
            Page::Tutorial => json!({ "kind": "tutorial" }),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Shortcut {
    pub key: i32,
    pub cmd: bool,
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
}

#[derive(Clone, Default)]
struct TabRuntime {
    loading: bool,
    can_back: bool,
    can_fwd: bool,
    blocked: u32,
}

struct TabView {
    view: BrowserView,
    browser: Option<Browser>,
}

#[derive(Default)]
struct Private {
    on: bool,
    tabs: Vec<Tab>,
    active: Option<u64>,
    context: Option<RequestContext>,
    creating: bool,
    /// Vrai seulement quand le proxy Tor est posé et relu sur le contexte privé.
    ready: bool,
    /// Téléchargements de la session privée : jamais écrits sur le disque (hors fichiers).
    downloads: Vec<Download>,
}

/// Informations transmises par le gestionnaire de téléchargements.
pub struct DownloadUpdate {
    pub browser_id: Option<i32>,
    pub id: u32,
    pub url: String,
    pub name: String,
    pub path: String,
    pub received: i64,
    pub total: i64,
    pub status: &'static str,
    pub callback: Option<DownloadItemCallback>,
}

pub struct Ui {
    state: State,
    window: Option<Window>,
    chrome: Option<BrowserView>,
    chrome_browser: Option<Browser>,
    popup: Option<BrowserView>,
    popup_browser: Option<Browser>,
    popup_overlay: Option<OverlayController>,
    content_panel: Option<Panel>,
    content_overlay: Option<OverlayController>,
    roles: HashMap<i32, Role>,
    live: HashMap<i32, Browser>,
    tab_views: HashMap<u64, TabView>,
    runtime: HashMap<u64, TabRuntime>,
    content_rect: Rect,
    viewport: (i32, i32),
    popup_kind: Option<PopupKind>,
    popup_prefill: String,
    popup_new_tab: bool,
    popup_height: i32,
    popup_closed_at: Option<Instant>,
    fullscreen_tab: Option<u64>,
    private: Private,
    page: Option<Page>,
    split: Option<(u64, u64)>,
    split_layout: bool,
    prev_tab: Option<u64>,
    /// Élément à renommer tout de suite dans l'interface (nouveau dossier, nouvel espace…).
    editing: Option<Json>,
    sidebar_peek: bool,
    download_callbacks: HashMap<u32, DownloadItemCallback>,
    closing: bool,
    close_attempts: u32,
    save_scheduled: bool,
    push_scheduled: bool,
    toast: Option<String>,
}

thread_local! {
    static UI: RefCell<Option<Ui>> = const { RefCell::new(None) };
    static QUEUE: RefCell<Vec<Box<dyn FnOnce()>>> = RefCell::new(Vec::new());
}

/// Exécute `f` sur l'état si celui-ci est disponible (et pas déjà emprunté).
fn with<R>(f: impl FnOnce(&mut Ui) -> R) -> Option<R> {
    UI.with(|cell| {
        let mut guard = cell.try_borrow_mut().ok()?;
        guard.as_mut().map(f)
    })
}

/// Comme `with`, mais si l'état est occupé (appel réentrant de CEF), on rejoue plus tard.
fn with_or_defer(f: impl FnOnce(&mut Ui) + 'static) {
    let busy = UI.with(|cell| cell.try_borrow_mut().is_err());
    if busy {
        defer(move || {
            with(f);
        });
    } else {
        with(f);
    }
}

wrap_task! {
    struct DrainQueue;

    impl Task {
        fn execute(&self) {
            let jobs = QUEUE.with(|q| std::mem::take(&mut *q.borrow_mut()));
            for job in jobs {
                job();
            }
        }
    }
}

/// Remet une action à plus tard sur le thread UI (hors de toute pile d'appel CEF).
pub fn defer(job: impl FnOnce() + 'static) {
    QUEUE.with(|q| q.borrow_mut().push(Box::new(job)));
    let mut task = DrainQueue::new();
    post_task(ThreadId::UI, Some(&mut task));
}

pub fn defer_ms(delay_ms: i64, job: impl FnOnce() + 'static) {
    QUEUE.with(|q| q.borrow_mut().push(Box::new(job)));
    let mut task = DrainQueue::new();
    post_delayed_task(ThreadId::UI, Some(&mut task), delay_ms);
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn s(text: &str) -> CefString {
    CefString::from(text)
}

fn is_web_url(url: &str) -> bool {
    url.starts_with("http://") || url.starts_with("https://")
}

/// URL d'une page de l'interface, dans `Contents/Resources/ui/`.
pub fn ui_url(view: &str) -> String {
    format!("{}app.html?view={view}", ui_base_url())
}

pub fn ui_base_url() -> String {
    let exe = std::env::current_exe().unwrap_or_default();
    // …/nimaigai.app/Contents/MacOS/nimaigai → …/Contents/Resources/ui/
    let dir = exe
        .parent()
        .and_then(|p| p.parent())
        .map(|contents| contents.join("Resources/ui"))
        .unwrap_or_default();
    let mut url = String::from("file://");
    for b in dir.to_string_lossy().bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'/' | b'-' | b'_' | b'.' | b'~' => {
                url.push(b as char)
            }
            _ => url.push_str(&format!("%{b:02X}")),
        }
    }
    url.push('/');
    url
}

/// Ouvre un fichier ou le montre dans le Finder avec `/usr/bin/open`.
fn open_path(path: &str, reveal: bool) -> bool {
    if path.is_empty() || !std::path::Path::new(path).exists() {
        return false;
    }
    let mut cmd = std::process::Command::new("/usr/bin/open");
    if reveal {
        cmd.arg("-R");
    }
    cmd.arg("--")
        .arg(path)
        .status()
        .is_ok_and(|st| st.success())
}

// — Démarrage —

/// Crée la fenêtre principale. Appelé depuis `on_context_initialized`.
pub fn start() {
    let mut state = state::load();
    if state.settings.auto_archive {
        archive_old_tabs(&mut state);
    }
    // Un téléchargement interrompu par la fermeture n'est plus « en cours ».
    for d in &mut state.downloads {
        if d.status == "in_progress" {
            d.status = "interrupted".into();
        }
    }
    blocker::configure(&state.settings);
    let page = (!state.settings.tutorial_done).then_some(Page::Tutorial);
    UI.with(|cell| {
        *cell.borrow_mut() = Some(Ui {
            state,
            window: None,
            chrome: None,
            chrome_browser: None,
            popup: None,
            popup_browser: None,
            popup_overlay: None,
            content_panel: None,
            content_overlay: None,
            roles: HashMap::new(),
            live: HashMap::new(),
            tab_views: HashMap::new(),
            runtime: HashMap::new(),
            content_rect: Rect::default(),
            viewport: (0, 0),
            popup_kind: None,
            popup_prefill: String::new(),
            popup_new_tab: false,
            popup_height: 420,
            popup_closed_at: None,
            fullscreen_tab: None,
            private: Private::default(),
            page,
            split: None,
            split_layout: false,
            prev_tab: None,
            editing: None,
            sidebar_peek: false,
            download_callbacks: HashMap::new(),
            closing: false,
            close_attempts: 0,
            save_scheduled: false,
            push_scheduled: false,
            toast: None,
        })
    });
    let mut delegate = NmWindowDelegate::new();
    window_create_top_level(Some(&mut delegate));
}

/// Archivage automatique (DA §12.5) : les onglets inactifs depuis 12 h passent dans l'archive.
fn archive_old_tabs(state: &mut State) {
    const TWELVE_HOURS: u64 = 12 * 3600;
    let at = now();
    let limit = at.saturating_sub(TWELVE_HOURS);
    let mut moved = Vec::new();
    for space in &mut state.spaces {
        let (old, keep): (Vec<Tab>, Vec<Tab>) = space
            .tabs
            .drain(..)
            .partition(|t| t.last_active != 0 && t.last_active < limit);
        space.tabs = keep;
        if let Some(active) = space.active_tab
            && !space.tabs.iter().any(|t| t.id == active)
        {
            space.active_tab = space.tabs.last().map(|t| t.id);
        }
        moved.extend(old.into_iter().map(|t| (t, space.id.clone())));
    }
    for (tab, space) in moved {
        state.archive_tab(&tab, &space, at);
    }
}

pub fn on_window_created(window: Window) {
    let settings = BrowserSettings {
        background_color: 0xFFEC_EEF2,
        ..Default::default()
    };
    let mut client = NmClient::new();

    // Vue « chrome » : remplit la fenêtre.
    let mut delegate = NmBrowserViewDelegate::new(Role::Chrome);
    let chrome = browser_view_create(
        Some(&mut client),
        Some(&s(&ui_url("chrome"))),
        Some(&settings),
        None,
        None,
        Some(&mut delegate),
    );
    window.set_to_fill_layout();
    if let Some(chrome) = &chrome {
        window.add_child_view(Some(&mut View::from(chrome)));
    }

    // Superposition « contenu » : un panneau qui reçoit un navigateur par onglet.
    let panel = panel_create(None);
    let content_overlay = panel.as_ref().and_then(|panel| {
        panel.set_to_fill_layout();
        panel.set_background_color(0x0000_0000);
        window.add_overlay_view(Some(&mut View::from(panel)), DockingMode::CUSTOM, 1)
    });

    // Superposition « popup » : barre de commande et sélecteur de thème.
    let popup_settings = BrowserSettings {
        background_color: 0xFFFF_FFFF,
        ..Default::default()
    };
    let mut popup_delegate = NmBrowserViewDelegate::new(Role::Popup);
    let popup = browser_view_create(
        Some(&mut client),
        Some(&s(&ui_url("popup"))),
        Some(&popup_settings),
        None,
        None,
        Some(&mut popup_delegate),
    );
    let popup_overlay = popup
        .as_ref()
        .and_then(|p| window.add_overlay_view(Some(&mut View::from(p)), DockingMode::CUSTOM, 1));

    window.set_title(Some(&s("Nimaigai")));
    window.center_window(Some(&Size {
        width: 1400,
        height: 880,
    }));
    window.show();

    with(|ui| {
        ui.window = Some(window);
        ui.chrome = chrome;
        ui.popup = popup;
        ui.popup_overlay = popup_overlay;
        ui.content_panel = panel;
        ui.content_overlay = content_overlay;
        // Recharge l'onglet actif de la dernière session (sans fermer le tutoriel du 1er lancement).
        let page = ui.page.take();
        if let Some(id) = ui.active_tab_id() {
            ui.activate_tab(id);
        }
        ui.page = page;
        ui.show_active();
        // Test de bout en bout (compilation de développement seulement) :
        // NIMAIGAI_TEST_PRIVATE_URL=https://check.torproject.org/api/ip ouvre une page privée.
        // NIMAIGAI_TEST_MSG='[{"t":"page.open","page":"settings"}]' rejoue des actions de l'interface.
        #[cfg(debug_assertions)]
        if let Ok(list) = std::env::var("NIMAIGAI_TEST_MSG")
            && let Ok(Json::Array(msgs)) = serde_json::from_str::<Json>(&list)
        {
            for msg in msgs {
                ui.handle_message(&msg, false);
            }
        }
        #[cfg(debug_assertions)]
        if let Ok(url) = std::env::var("NIMAIGAI_TEST_PRIVATE_URL") {
            ui.page = None;
            ui.enter_private();
            ui.navigate(url, false);
        }
    });
}

pub fn show_window() {
    if let Some(Some(window)) = with(|ui| ui.window.clone()) {
        window.show();
        window.activate();
    }
}

// — Cycle de vie des navigateurs —

pub fn on_browser_created(role: Role, browser: Browser) {
    with_or_defer(move |ui| {
        let id = browser.identifier();
        ui.roles.insert(id, role);
        match role {
            Role::Chrome => {
                // Le contexte global est prêt dès qu'un premier navigateur existe.
                if let Some(ctx) = browser.host().and_then(|h| h.request_context()) {
                    privacy::apply_preferences(&ctx, false);
                }
                ui.chrome_browser = Some(browser);
            }
            Role::Popup => ui.popup_browser = Some(browser),
            Role::Tab(tab) => {
                if let Some(tv) = ui.tab_views.get_mut(&tab) {
                    tv.browser = Some(browser);
                }
                ui.schedule_rounding();
            }
        }
    });
}

pub fn on_after_created(browser: Browser) {
    with_or_defer(move |ui| {
        ui.live.insert(browser.identifier(), browser);
    });
}

pub fn on_before_close(id: i32) {
    with_or_defer(move |ui| {
        ui.live.remove(&id);
        ui.roles.remove(&id);
        if ui.closing && ui.live.is_empty() {
            let window = ui.window.clone();
            defer(move || {
                if let Some(window) = window {
                    window.close();
                }
            });
        }
    });
}

pub fn role_of(id: i32) -> Option<Role> {
    with(|ui| ui.roles.get(&id).copied()).flatten()
}

pub fn request_quit() {
    defer(|| {
        if let Some(Some(window)) = with(|ui| ui.window.clone()) {
            window.close();
        } else {
            quit_message_loop();
        }
    });
}

/// Fermeture de la fenêtre : on ferme d'abord tous les navigateurs, puis on accepte.
///
/// Les pages hébergées dans des superpositions ne relancent pas la fermeture de la fenêtre
/// une fois fermées : on réessaie donc toutes les 200 ms, et on force au bout de 3 s
/// (une page qui bloque avec « beforeunload » ne peut pas empêcher de quitter).
pub fn can_close() -> bool {
    let Some(step) = with(|ui| {
        if ui.live.is_empty() {
            return None;
        }
        if !ui.closing {
            ui.closing = true;
            if let Err(err) = state::save(&ui.state) {
                eprintln!("[nimaigai] sauvegarde impossible : {err}");
            }
        }
        ui.close_attempts += 1;
        Some((
            ui.live.values().cloned().collect::<Vec<_>>(),
            ui.close_attempts,
        ))
    }) else {
        // État occupé : on réessaie un peu plus tard.
        request_quit();
        return false;
    };
    let Some((browsers, attempts)) = step else {
        return true;
    };
    let force = attempts > 15;
    let mut all_closed = true;
    for browser in browsers {
        let Some(host) = browser.host() else { continue };
        if force {
            host.close_browser(1);
            all_closed = false;
        } else if host.try_close_browser() == 0 {
            all_closed = false;
        }
    }
    if !all_closed {
        defer_ms(200, request_quit);
    }
    all_closed
}

pub fn on_window_destroyed() {
    with(|ui| {
        ui.window = None;
        ui.chrome = None;
        ui.popup = None;
        ui.popup_overlay = None;
        ui.content_overlay = None;
        ui.content_panel = None;
        ui.tab_views.clear();
    });
    tor::shutdown();
    quit_message_loop();
}

// — Événements des pages —

pub fn on_address_change(id: i32, url: String) {
    with_or_defer(move |ui| {
        if let Some(Role::Tab(tab)) = ui.roles.get(&id).copied() {
            if let Some(t) = ui.tab_mut(tab) {
                t.url = url;
            }
            ui.schedule_save();
            ui.schedule_push();
        }
    });
}

pub fn on_title_change(id: i32, title: String) {
    with_or_defer(move |ui| {
        if let Some(Role::Tab(tab)) = ui.roles.get(&id).copied() {
            if let Some(t) = ui.tab_mut(tab) {
                t.title = title;
            }
            ui.schedule_save();
            ui.schedule_push();
        }
    });
}

pub fn on_loading_state(id: i32, loading: bool, can_back: bool, can_fwd: bool) {
    with_or_defer(move |ui| {
        if let Some(Role::Tab(tab)) = ui.roles.get(&id).copied() {
            let rt = ui.runtime.entry(tab).or_default();
            rt.loading = loading;
            rt.can_back = can_back;
            rt.can_fwd = can_fwd;
            ui.schedule_push();
        }
    });
}

pub fn on_main_frame_load_start(id: i32) {
    with_or_defer(move |ui| {
        if let Some(Role::Tab(tab)) = ui.roles.get(&id).copied() {
            ui.runtime.entry(tab).or_default().blocked = 0;
            ui.schedule_push();
        }
    });
}

/// Appelé (via une tâche) quand le bloqueur annule une requête de ce navigateur.
pub fn on_blocked(id: i32) {
    with_or_defer(move |ui| {
        if let Some(Role::Tab(tab)) = ui.roles.get(&id).copied() {
            ui.runtime.entry(tab).or_default().blocked += 1;
            ui.schedule_push();
        }
    });
}

pub fn on_fullscreen(id: i32, fullscreen: bool) {
    with_or_defer(move |ui| {
        if let Some(Role::Tab(tab)) = ui.roles.get(&id).copied() {
            ui.fullscreen_tab = fullscreen.then_some(tab);
            if let Some(window) = &ui.window {
                window.set_fullscreen(fullscreen as _);
            }
            ui.apply_layout();
        }
    });
}

pub fn on_render_process_terminated(id: i32) {
    with_or_defer(move |ui| {
        if let Some(Role::Tab(_)) = ui.roles.get(&id).copied() {
            ui.toast = Some("La page a planté. ⌘ R pour la recharger.".into());
            ui.schedule_push();
        }
    });
}

pub fn on_draggable_regions(id: i32, regions: Vec<DraggableRegion>) {
    with_or_defer(move |ui| {
        if ui.roles.get(&id) == Some(&Role::Chrome)
            && let Some(window) = &ui.window
        {
            window.set_draggable_regions(Some(&regions));
        }
    });
}

/// Seule la vue d'interface est restreinte : elle ne quitte jamais ses fichiers.
pub fn allow_navigation(id: i32, url: &str, _is_main: bool) -> bool {
    match role_of(id) {
        Some(Role::Chrome) | Some(Role::Popup) => url.starts_with(&ui_base_url()),
        // Les pages web ne peuvent pas ouvrir les fichiers de l'interface.
        _ => !url.starts_with(&ui_base_url()),
    }
}

/// Lien ouvert par une page (fenêtre surgissante, ⌘ clic) : nouvel onglet du même type.
pub fn open_from_page(id: i32, url: String) {
    if url.is_empty() {
        return;
    }
    with_or_defer(move |ui| {
        let private = matches!(ui.roles.get(&id), Some(Role::Tab(t)) if ui.is_private_tab(*t));
        if private != ui.private.on {
            return;
        }
        ui.new_tab(Some(url));
    });
}

/// Indique au navigateur si une page est privée (pour le script du processus de rendu).
pub fn is_private_browser(id: i32) -> bool {
    with(|ui| matches!(ui.roles.get(&id), Some(Role::Tab(t)) if ui.is_private_tab(*t)))
        .unwrap_or(false)
}

/// Suivi des téléchargements (DownloadHandler, thread UI).
pub fn on_download(update: DownloadUpdate) {
    with_or_defer(move |ui| ui.download_updated(update));
}

/// L'état de Tor a changé : on rafraîchit l'interface.
pub fn on_network_status() {
    with_or_defer(|ui| ui.schedule_push());
}

/// Les listes de filtres ont été rechargées.
pub fn on_filters_updated() {
    with_or_defer(|ui| ui.schedule_push());
}

/// Le contexte privé est initialisé : on pose le proxy Tor et on le relit avant toute page.
pub fn on_private_context_ready(ctx: RequestContext) {
    let ok = match tor::socks_port() {
        Some(port) => {
            privacy::apply_preferences(&ctx, true);
            privacy::set_socks_proxy(&ctx, port)
        }
        None => false,
    };
    with_or_defer(move |ui| {
        ui.private.ready = ok;
        if !ok {
            ui.toast = Some("Proxy Tor non appliqué : aucune page privée ne sera chargée.".into());
            ui.schedule_push();
            return;
        }
        // Crée la page de l'onglet privé actif qui attendait le proxy.
        let pending = ui
            .private
            .active
            .and_then(|id| ui.private.tabs.iter().find(|t| t.id == id))
            .filter(|t| !t.url.is_empty())
            .map(|t| (t.id, t.url.clone()));
        if let Some((id, url)) = pending {
            ui.create_tab_view(id, &url);
        }
        ui.show_active();
    });
}

// — Messages de l'interface —

pub fn on_ui_message(id: i32, payload: String) {
    with_or_defer(move |ui| {
        let Ok(msg) = serde_json::from_str::<Json>(&payload) else {
            eprintln!("[nimaigai] message illisible de l'interface");
            return;
        };
        let from_popup = ui.roles.get(&id) == Some(&Role::Popup);
        ui.handle_message(&msg, from_popup);
    });
}

pub fn on_shortcut(sc: Shortcut) -> bool {
    with(|ui| ui.handle_shortcut(sc)).unwrap_or(false)
}

impl Ui {
    // — Accès aux onglets du mode courant —

    fn tabs(&self) -> &Vec<Tab> {
        if self.private.on {
            &self.private.tabs
        } else {
            &self.state.active().tabs
        }
    }

    fn tabs_mut(&mut self) -> &mut Vec<Tab> {
        if self.private.on {
            &mut self.private.tabs
        } else {
            &mut self.state.active_mut().tabs
        }
    }

    fn active_tab_id(&self) -> Option<u64> {
        if self.private.on {
            self.private.active
        } else {
            self.state.active().active_tab
        }
    }

    fn set_active_tab_id(&mut self, id: Option<u64>) {
        let current = self.active_tab_id();
        if current != id && current.is_some() {
            self.prev_tab = current;
        }
        if self.private.on {
            self.private.active = id;
        } else {
            self.state.active_mut().active_tab = id;
        }
    }

    fn tab_mut(&mut self, id: u64) -> Option<&mut Tab> {
        if let Some(t) = self.private.tabs.iter_mut().find(|t| t.id == id) {
            return Some(t);
        }
        self.state.find_tab_mut(id)
    }

    fn find_tab(&self, id: u64) -> Option<&Tab> {
        self.private
            .tabs
            .iter()
            .chain(self.state.spaces.iter().flat_map(|s| s.tabs.iter()))
            .find(|t| t.id == id)
    }

    fn current_tab(&self) -> Option<&Tab> {
        let id = self.active_tab_id()?;
        self.tabs().iter().find(|t| t.id == id)
    }

    fn is_private_tab(&self, id: u64) -> bool {
        self.private.tabs.iter().any(|t| t.id == id)
    }

    fn active_browser(&self) -> Option<Browser> {
        let id = self.active_tab_id()?;
        self.tab_views.get(&id)?.browser.clone()
    }

    fn global_context(&self) -> Option<RequestContext> {
        self.chrome_browser.as_ref()?.host()?.request_context()
    }

    fn notify(&mut self, text: impl Into<String>) {
        self.toast = Some(text.into());
        self.schedule_push();
    }

    // — Onglets —

    fn new_tab(&mut self, url: Option<String>) {
        self.page = None;
        let id = self.state.alloc_id();
        let url = url.unwrap_or_default();
        self.tabs_mut().push(Tab {
            id,
            title: String::new(),
            url: url.clone(),
            last_active: now(),
        });
        self.split = None;
        self.set_active_tab_id(Some(id));
        if !url.is_empty() {
            self.create_tab_view(id, &url);
        }
        self.show_active();
        self.schedule_save();
    }

    fn create_tab_view(&mut self, id: u64, url: &str) {
        if self.tab_views.contains_key(&id) {
            return;
        }
        let Some(panel) = self.content_panel.clone() else {
            return;
        };
        let private = self.is_private_tab(id);
        let mut context = if private {
            self.private_context()
        } else {
            None
        };
        if private && context.is_none() {
            // Le proxy Tor n'est pas encore en place : la page sera créée par
            // `on_private_context_ready`.
            if tor::socks_port().is_none() {
                self.toast = Some("Session privée indisponible : Tor ne démarre pas.".into());
            }
            self.schedule_push();
            return;
        }
        // Indications pour le processus de rendu (script anti-empreinte, WebRTC en privé).
        let mut extra = dictionary_value_create();
        if let Some(extra) = &extra {
            extra.set_bool(
                Some(&s("fp")),
                self.state.settings.fingerprint_protection as _,
            );
            extra.set_bool(Some(&s("private")), private as _);
        }
        let mut client = NmClient::new();
        let mut delegate = NmBrowserViewDelegate::new(Role::Tab(id));
        let settings = BrowserSettings {
            background_color: 0xFFFF_FFFF,
            ..Default::default()
        };
        let Some(view) = browser_view_create(
            Some(&mut client),
            Some(&s(url)),
            Some(&settings),
            extra.as_mut(),
            context.as_mut(),
            Some(&mut delegate),
        ) else {
            return;
        };
        panel.add_child_view(Some(&mut View::from(&view)));
        view.set_visible(0);
        self.tab_views.insert(
            id,
            TabView {
                view,
                browser: None,
            },
        );
    }

    fn activate_tab(&mut self, id: u64) {
        self.page = None;
        // L'onglet peut appartenir à un autre espace.
        if !self.private.on
            && let Some(space) = self
                .state
                .spaces
                .iter()
                .find(|s| s.tabs.iter().any(|t| t.id == id))
        {
            self.state.active_space = space.id.clone();
        }
        if let Some((a, b)) = self.split
            && id != a
            && id != b
        {
            self.split = None;
        }
        self.set_active_tab_id(Some(id));
        let url = self
            .tabs()
            .iter()
            .find(|t| t.id == id)
            .map(|t| t.url.clone());
        if let Some(t) = self.tab_mut(id) {
            t.last_active = now();
        }
        if let Some(url) = url
            && !url.is_empty()
        {
            self.create_tab_view(id, &url);
        }
        self.show_active();
        self.schedule_save();
    }

    fn close_tab(&mut self, id: u64) {
        let private = self.private.on;
        let space = self.state.active().id.clone();
        let tabs = self.tabs_mut();
        let Some(index) = tabs.iter().position(|t| t.id == id) else {
            return;
        };
        let tab = tabs.remove(index);
        let next = tabs.get(index).or_else(|| tabs.last()).map(|t| t.id);
        if !private {
            self.state.archive_tab(&tab, &space, now());
        }
        if let Some((a, b)) = self.split
            && (a == id || b == id)
        {
            self.split = None;
        }
        if self.active_tab_id() == Some(id) {
            self.set_active_tab_id(next);
        }
        if self.prev_tab == Some(id) {
            self.prev_tab = None;
        }
        self.destroy_tab_view(id);
        self.show_active();
        self.schedule_save();
    }

    fn destroy_tab_view(&mut self, id: u64) {
        self.runtime.remove(&id);
        if let Some(tv) = self.tab_views.remove(&id) {
            if let Some(host) = tv.browser.as_ref().and_then(|b| b.host()) {
                host.close_browser(1);
            }
            if let Some(panel) = &self.content_panel {
                panel.remove_child_view(Some(&mut View::from(&tv.view)));
            }
        }
    }

    /// Ouvre une adresse dans l'onglet actif, ou dans un nouvel onglet.
    fn navigate(&mut self, url: String, new_tab: bool) {
        self.page = None;
        let target = if new_tab { None } else { self.active_tab_id() };
        let Some(id) = target else {
            self.new_tab(Some(url));
            return;
        };
        if let Some(t) = self.tab_mut(id) {
            t.url = url.clone();
            t.last_active = now();
        }
        match self.tab_views.get(&id).and_then(|tv| tv.browser.clone()) {
            Some(browser) => {
                if let Some(frame) = browser.main_frame() {
                    frame.load_url(Some(&s(&url)));
                }
            }
            None => self.create_tab_view(id, &url),
        }
        self.show_active();
        self.schedule_save();
    }

    /// Favori ou site épinglé : réutilise l'onglet qui l'affiche déjà, sinon en ouvre un.
    fn open_pinned(&mut self, url: String) {
        let existing = self
            .tabs()
            .iter()
            .find(|t| same_page(&t.url, &url))
            .map(|t| t.id);
        match existing {
            Some(id) => self.activate_tab(id),
            None => self.new_tab(Some(url)),
        }
    }

    /// Montre le navigateur de l'onglet actif (ou les deux de l'écran partagé), cache les autres.
    fn show_active(&mut self) {
        let active = self.active_tab_id();
        let in_list = |ui: &Ui, id: u64| ui.tabs().iter().any(|t| t.id == id && !t.url.is_empty());
        if let Some((a, b)) = self.split
            && !(in_list(self, a) && in_list(self, b))
        {
            self.split = None;
        }
        let visible: Vec<u64> = match self.split {
            Some((a, b)) => vec![a, b],
            None => active.into_iter().collect(),
        };
        for id in &visible {
            if !self.tab_views.contains_key(id)
                && let Some(url) = self.find_tab(*id).map(|t| t.url.clone())
                && !url.is_empty()
            {
                self.create_tab_view(*id, &url);
            }
        }
        // Mise en page du panneau : un seul onglet (remplit) ou deux côte à côte.
        let want_split = self.split.is_some();
        if let Some(panel) = &self.content_panel
            && want_split != self.split_layout
        {
            if want_split {
                let settings = BoxLayoutSettings {
                    horizontal: 1,
                    between_child_spacing: 8,
                    default_flex: 1,
                    ..Default::default()
                };
                panel.set_to_box_layout(Some(&settings));
            } else {
                panel.set_to_fill_layout();
            }
            self.split_layout = want_split;
        }
        for (id, tv) in &self.tab_views {
            tv.view.set_visible(visible.contains(id) as _);
        }
        if let Some(panel) = &self.content_panel {
            panel.layout();
        }
        let has_page =
            self.page.is_none() && visible.iter().any(|id| self.tab_views.contains_key(id));
        if let Some(overlay) = &self.content_overlay {
            overlay.set_visible(has_page as _);
        }
        if self.popup_kind.is_none() {
            // Page ouverte : focus sur la page ; sinon sur l'interface.
            let target = if has_page {
                self.active_browser()
            } else {
                self.chrome_browser.clone()
            };
            if let Some(host) = target.and_then(|b| b.host()) {
                host.set_focus(1);
            }
        }
        self.apply_layout();
        self.schedule_rounding();
        self.push();
    }

    fn switch_space(&mut self, id: &str) {
        if self.state.space(id).is_none() {
            return;
        }
        self.private.on = false;
        self.split = None;
        self.page = None;
        self.state.active_space = id.to_owned();
        self.show_active();
        self.schedule_save();
    }

    fn toggle_split(&mut self) {
        if self.split.take().is_some() {
            self.show_active();
            return;
        }
        let Some(current) = self
            .current_tab()
            .filter(|t| !t.url.is_empty())
            .map(|t| t.id)
        else {
            self.notify("Ouvrez une page pour diviser l'écran.");
            return;
        };
        let candidates: Vec<u64> = self
            .tabs()
            .iter()
            .filter(|t| t.id != current && !t.url.is_empty())
            .map(|t| t.id)
            .collect();
        let other = self
            .prev_tab
            .filter(|id| candidates.contains(id))
            .or_else(|| candidates.last().copied());
        match other {
            Some(other) => {
                self.page = None;
                self.split = Some((current, other));
                self.show_active();
            }
            None => self.notify("Ouvrez un deuxième onglet pour diviser l'écran."),
        }
    }

    // — Favoris, dossiers, espaces —

    fn tab_or_current(&self, id: Option<u64>) -> Option<Tab> {
        match id {
            Some(id) => self.find_tab(id).cloned(),
            None => self.current_tab().cloned(),
        }
        .filter(|t| is_web_url(&t.url))
    }

    fn add_favorite(&mut self, tab: Option<u64>) {
        let Some(tab) = self.tab_or_current(tab) else {
            self.notify("Ouvrez une page pour l'ajouter aux favoris.");
            return;
        };
        if self
            .state
            .favorites
            .iter()
            .any(|f| same_page(&f.url, &tab.url))
        {
            self.notify("Ce site est déjà dans les favoris.");
            return;
        }
        let (mono, color) = state::monogram_for(&tab.url);
        let title = if tab.title.is_empty() {
            tab.url.clone()
        } else {
            tab.title.clone()
        };
        self.state.favorites.push(Favorite {
            title,
            url: tab.url,
            mono,
            color,
        });
        self.notify("Ajouté aux favoris.");
        self.schedule_save();
    }

    fn new_folder(&mut self, with_tab: Option<u64>) {
        let id = self.state.alloc_id();
        let color = state::FOLDER_COLORS
            [self.state.active().folders.len() % state::FOLDER_COLORS.len()]
        .to_string();
        let mut folder = Folder {
            id,
            name: "Nouveau dossier".into(),
            color,
            open: true,
            sites: Vec::new(),
        };
        if let Some(tab) = with_tab.and_then(|t| self.tab_or_current(Some(t))) {
            let site_id = self.state.alloc_id();
            folder.sites.push(Site {
                id: site_id,
                title: tab.title,
                url: tab.url,
            });
        }
        self.private.on = false;
        self.state.active_mut().folders.push(folder);
        self.editing = Some(json!({ "kind": "folder", "id": id }));
        self.page = None;
        self.schedule_save();
        self.show_active();
    }

    fn add_site_to_folder(&mut self, folder: u64, tab: Option<u64>) {
        let Some(tab) = self.tab_or_current(tab) else {
            self.notify("Ouvrez une page pour l'épingler.");
            return;
        };
        let site_id = self.state.alloc_id();
        let title = if tab.title.is_empty() {
            tab.url.clone()
        } else {
            tab.title.clone()
        };
        let Some(f) = self.state.find_folder_mut(folder) else {
            return;
        };
        if f.sites.iter().any(|s| same_page(&s.url, &tab.url)) {
            self.notify("Déjà dans ce dossier.");
            return;
        }
        f.sites.push(Site {
            id: site_id,
            title,
            url: tab.url,
        });
        f.open = true;
        let name = f.name.clone();
        self.notify(format!("Épinglé dans « {name} »."));
        self.schedule_save();
    }

    fn new_space(&mut self) {
        let n = self.state.spaces.len();
        let mut i = n + 1;
        while self.state.space(&format!("espace{i}")).is_some() {
            i += 1;
        }
        let id = format!("espace{i}");
        let space = state::new_space(
            id.clone(),
            format!("Espace {}", n + 1),
            "star",
            SpaceTheme::preset(n),
        );
        self.state.spaces.push(space);
        self.editing = Some(json!({ "kind": "space", "id": id }));
        self.switch_space(&id);
    }

    fn delete_space(&mut self, id: &str) {
        if self.state.spaces.len() <= 1 {
            self.notify("Il faut garder au moins un espace.");
            return;
        }
        let Some(index) = self.state.spaces.iter().position(|s| s.id == id) else {
            return;
        };
        let space = self.state.spaces.remove(index);
        let at = now();
        for tab in &space.tabs {
            self.destroy_tab_view(tab.id);
            self.state.archive_tab(tab, &space.id, at);
        }
        if self.state.active_space == id {
            let first = self.state.spaces[0].id.clone();
            self.switch_space(&first);
        }
        self.notify(format!(
            "Espace « {} » supprimé (onglets archivés).",
            space.name
        ));
        self.schedule_save();
        self.push();
    }

    // — Session privée —

    /// Contexte de la session privée, seulement quand le proxy Tor est confirmé.
    ///
    /// Le contexte est créé une fois ; ses préférences (dont le proxy) ne peuvent être posées
    /// qu'après son initialisation (`on_private_context_ready`). D'ici là, aucune page privée
    /// n'est chargée : rien ne peut partir en dehors de Tor.
    fn private_context(&mut self) -> Option<RequestContext> {
        if self.private.context.is_none() && !self.private.creating {
            tor::socks_port()?;
            // Contexte en mémoire uniquement : aucun cache, cookie ni historique sur le disque.
            let settings = RequestContextSettings {
                accept_language_list: s("en-US,en"),
                ..Default::default()
            };
            let mut handler = crate::handlers::NmPrivateContextHandler::new();
            self.private.creating = true;
            self.private.context =
                request_context_create_context(Some(&settings), Some(&mut handler));
            self.private.creating = false;
        }
        if self.private.ready {
            self.private.context.clone()
        } else {
            None
        }
    }

    fn enter_private(&mut self) {
        tor::start();
        self.private.on = true;
        self.split = None;
        self.page = None;
        if self.private.tabs.is_empty() {
            let id = self.state.alloc_id();
            self.private.tabs.push(Tab {
                id,
                title: String::new(),
                url: String::new(),
                last_active: now(),
            });
            self.private.active = Some(id);
        }
        // Prépare le contexte dès maintenant pour que la première page parte vite.
        let _ = self.private_context();
        self.show_active();
    }

    fn leave_private(&mut self) {
        self.private.on = false;
        self.split = None;
        self.show_active();
    }

    /// ⌘ ⇧ W : ferme tous les onglets privés et oublie le contexte (rien n'a touché le disque).
    fn wipe_private(&mut self) {
        let ids: Vec<u64> = self.private.tabs.iter().map(|t| t.id).collect();
        for id in ids {
            self.destroy_tab_view(id);
        }
        self.private.tabs.clear();
        self.private.active = None;
        self.private.downloads.clear();
        self.private.ready = false;
        if let Some(ctx) = self.private.context.take() {
            ctx.close_all_connections(None);
        }
        self.private.on = false;
        self.split = None;
        self.toast = Some("Session privée effacée.".into());
        self.show_active();
    }

    fn new_tor_circuit(&mut self) {
        if tor::socks_port().is_none() {
            self.notify("Tor n'est pas démarré : ouvrez une session privée.");
            return;
        }
        tor::new_identity();
        if let Some(ctx) = &self.private.context {
            ctx.close_all_connections(None);
        }
        if let Some(browser) = self
            .private
            .active
            .and_then(|id| self.tab_views.get(&id)?.browser.clone())
        {
            browser.reload();
        }
        self.notify("Nouveau circuit Tor.");
    }

    // — Téléchargements —

    fn download_updated(&mut self, u: DownloadUpdate) {
        let private = u
            .browser_id
            .and_then(|b| self.roles.get(&b).copied())
            .is_some_and(|r| matches!(r, Role::Tab(t) if self.is_private_tab(t)));
        match (&u.callback, u.status) {
            (Some(cb), "in_progress") => {
                self.download_callbacks.insert(u.id, cb.clone());
            }
            _ => {
                self.download_callbacks.remove(&u.id);
            }
        }
        let list = if private {
            &mut self.private.downloads
        } else {
            &mut self.state.downloads
        };
        let previous = list.iter().position(|d| d.id == u.id);
        let entry = Download {
            id: u.id,
            url: u.url,
            name: u.name,
            path: u.path,
            received: u.received,
            total: u.total,
            status: u.status.into(),
            started: previous.map(|i| list[i].started).unwrap_or_else(now),
        };
        let was = previous.map(|i| list[i].status.clone());
        match previous {
            Some(i) => list[i] = entry.clone(),
            None => list.insert(0, entry.clone()),
        }
        list.truncate(200);
        if was.as_deref() != Some(entry.status.as_str()) {
            let name = if entry.name.is_empty() {
                "fichier".to_string()
            } else {
                entry.name.clone()
            };
            self.toast = Some(match entry.status.as_str() {
                "in_progress" => format!("Téléchargement de {name}… (⌘ ⇧ J)"),
                "complete" => format!("{name} téléchargé."),
                "canceled" => format!("{name} : téléchargement annulé."),
                _ => format!("{name} : téléchargement interrompu."),
            });
            if !private {
                self.schedule_save();
            }
        }
        self.schedule_push();
    }

    fn find_download(&self, id: u32) -> Option<&Download> {
        self.state
            .downloads
            .iter()
            .chain(self.private.downloads.iter())
            .find(|d| d.id == id)
    }

    // — Données de navigation —

    fn clear_data(&mut self, what: &str) {
        let Some(ctx) = self.global_context() else {
            return;
        };
        match what {
            "cookies" => {
                if let Some(manager) = ctx.cookie_manager(None) {
                    manager.delete_cookies(None, None, None);
                }
                self.notify("Cookies supprimés.");
            }
            "cache" => {
                ctx.clear_http_cache(None);
                self.notify("Cache vidé.");
            }
            "archive" => {
                self.state.archived.clear();
                self.schedule_save();
                self.notify("Archive vidée.");
            }
            "all" => {
                if let Some(manager) = ctx.cookie_manager(None) {
                    manager.delete_cookies(None, None, None);
                }
                ctx.clear_http_cache(None);
                ctx.clear_http_auth_credentials(None);
                self.state.archived.clear();
                self.state.downloads.retain(|d| d.status == "in_progress");
                self.schedule_save();
                self.notify("Cookies, cache, archive et historique des téléchargements effacés.");
            }
            _ => {}
        }
    }

    // — Superpositions —

    fn open_popup(&mut self, kind: PopupKind, prefill: String, new_tab: bool) {
        self.popup_kind = Some(kind);
        self.popup_prefill = prefill;
        self.popup_new_tab = new_tab;
        if let Some(overlay) = &self.popup_overlay {
            overlay.set_visible(1);
        }
        self.apply_layout();
        self.push();
        if let Some(host) = self.popup_browser.as_ref().and_then(|b| b.host()) {
            host.set_focus(1);
        }
        self.schedule_rounding();
    }

    fn close_popup(&mut self) {
        if self.popup_kind.take().is_none() {
            return;
        }
        self.popup_closed_at = Some(Instant::now());
        if let Some(overlay) = &self.popup_overlay {
            overlay.set_visible(0);
        }
        self.push();
        let target = if self.page.is_none() {
            self.active_browser()
                .or_else(|| self.chrome_browser.clone())
        } else {
            self.chrome_browser.clone()
        };
        if let Some(host) = target.and_then(|b| b.host()) {
            host.set_focus(1);
        }
    }

    fn toggle_popup(&mut self, kind: PopupKind) {
        let just_closed = self
            .popup_closed_at
            .is_some_and(|t| t.elapsed().as_millis() < 250);
        if self.popup_kind == Some(kind) || (just_closed && self.popup_kind.is_none()) {
            self.close_popup();
        } else {
            self.open_popup(kind, String::new(), kind == PopupKind::Cmd);
        }
    }

    fn open_page(&mut self, page: Page) {
        self.close_popup();
        self.page = Some(page);
        self.show_active();
    }

    fn close_page(&mut self) {
        if self.page.take().is_some() {
            self.show_active();
        }
    }

    fn popup_rect(&self, kind: PopupKind) -> Rect {
        let c = self.content_rect.clone();
        let (vw, vh) = self.viewport;
        match kind {
            PopupKind::Cmd => {
                let width = (c.width - 48).clamp(320, 680);
                let height = self.popup_height.clamp(80, (c.height - 120).max(120));
                Rect {
                    x: c.x + (c.width - width) / 2,
                    y: c.y + 96,
                    width,
                    height,
                }
            }
            PopupKind::Theme => {
                let width = (vw - 32).clamp(300, 640);
                let height = self.popup_height.clamp(200, (vh - 80).max(200));
                Rect {
                    x: 16,
                    y: (vh - 8 - 54 - height).max(8),
                    width,
                    height,
                }
            }
        }
    }

    fn apply_layout(&self) {
        if let Some(overlay) = &self.content_overlay {
            let rect = match (self.fullscreen_tab, &self.window) {
                (Some(_), Some(window)) => {
                    let b = window.bounds();
                    Rect {
                        x: 0,
                        y: 0,
                        width: b.width,
                        height: b.height,
                    }
                }
                _ => self.content_rect.clone(),
            };
            if rect.width > 0 && rect.height > 0 {
                overlay.set_bounds(Some(&rect));
            }
        }
        if let (Some(kind), Some(overlay)) = (self.popup_kind, &self.popup_overlay) {
            overlay.set_bounds(Some(&self.popup_rect(kind)));
        }
    }

    fn radius(&self) -> (f64, f64, f64) {
        use state::Radius::*;
        // (contenu, barre de commande, popover du thème) — DA §8
        match self.state.settings.radius {
            Droit => (4.0, 6.0, 8.0),
            Doux => (14.0, 18.0, 22.0),
            Rond => (22.0, 26.0, 30.0),
        }
    }

    fn schedule_rounding(&self) {
        defer_ms(60, || {
            with(|ui| ui.round_now());
        });
        defer_ms(400, || {
            with(|ui| ui.round_now());
        });
    }

    fn round_now(&self) {
        let Some(window) = &self.window else { return };
        let (content, cmd, theme) = self.radius();
        let mut rules = Vec::new();
        if self.fullscreen_tab.is_none() {
            let c = &self.content_rect;
            rules.push((c.width, c.height, content));
            // Écran partagé : deux moitiés séparées de 8 px.
            rules.push(((c.width - 8) / 2, c.height, content));
            rules.push(((c.width - 8) - (c.width - 8) / 2, c.height, content));
        }
        if let Some(kind) = self.popup_kind {
            let r = self.popup_rect(kind);
            rules.push((
                r.width,
                r.height,
                if kind == PopupKind::Cmd { cmd } else { theme },
            ));
        }
        crate::mac::round_web_views(window.window_handle().cast(), &rules);
    }

    // — État envoyé à l'interface —

    fn snapshot(&self) -> Json {
        let runtime: serde_json::Map<String, Json> = self
            .runtime
            .iter()
            .map(|(id, rt)| {
                (
                    id.to_string(),
                    json!({ "loading": rt.loading, "canBack": rt.can_back, "canFwd": rt.can_fwd, "blocked": rt.blocked }),
                )
            })
            .collect();
        let current = self.current_tab();
        let engines: Vec<Json> = state::SEARCH_ENGINES
            .iter()
            .map(|(k, name, _)| json!({ "key": k, "name": name }))
            .collect();
        json!({
            "t": "state",
            "state": &self.state,
            "runtime": runtime,
            "activeTab": self.active_tab_id(),
            "current": current.map(|t| json!({ "id": t.id, "url": t.url, "title": t.title })),
            "private": {
                "on": self.private.on,
                "tabs": &self.private.tabs,
                "active": self.private.active,
                "network": tor::status_json(),
                "downloads": &self.private.downloads,
            },
            "popup": {
                "kind": match self.popup_kind { Some(PopupKind::Cmd) => "cmd", Some(PopupKind::Theme) => "theme", None => "" },
                "prefill": self.popup_prefill,
                "newTab": self.popup_new_tab,
            },
            "page": self.page.as_ref().map(Page::json),
            "split": self.split.map(|(a, b)| json!([a, b])),
            "editing": self.editing,
            "peek": self.sidebar_peek,
            "filters": blocker::status_json(),
            "engines": engines,
            "about": {
                "version": env!("CARGO_PKG_VERSION"),
                "engine": "Chromium 156 (CEF 156.0.30)",
            },
            "toast": self.toast,
        })
    }

    fn push(&self) {
        let code = format!("window.nimaigai&&nimaigai.receive({})", self.snapshot());
        let code = s(&code);
        for browser in [&self.chrome_browser, &self.popup_browser]
            .into_iter()
            .flatten()
        {
            if let Some(frame) = browser.main_frame() {
                frame.execute_java_script(Some(&code), None, 0);
            }
        }
    }

    fn schedule_push(&mut self) {
        if self.push_scheduled {
            return;
        }
        self.push_scheduled = true;
        defer_ms(30, || {
            with(|ui| {
                ui.push_scheduled = false;
                ui.push();
                ui.toast = None;
                ui.editing = None;
            });
        });
    }

    fn schedule_save(&mut self) {
        if self.save_scheduled {
            return;
        }
        self.save_scheduled = true;
        defer_ms(800, || {
            with(|ui| {
                ui.save_scheduled = false;
                if let Err(err) = state::save(&ui.state) {
                    eprintln!("[nimaigai] sauvegarde impossible : {err}");
                }
            });
        });
    }

    fn after_change(&mut self) {
        self.schedule_save();
        self.schedule_push();
    }

    // — Dispatch des messages —

    fn handle_message(&mut self, msg: &Json, from_popup: bool) {
        let t = msg["t"].as_str().unwrap_or_default();
        let text = |key: &str| msg[key].as_str().unwrap_or_default().trim().to_owned();
        let id = || msg["id"].as_u64();
        let name = || {
            let n = text("name");
            (!n.is_empty()).then(|| n.chars().take(60).collect::<String>())
        };
        match t {
            "ready" => {
                self.push();
                if !from_popup {
                    self.schedule_rounding();
                }
            }
            "layout" => {
                let n = |k: &str| msg[k].as_f64().unwrap_or(0.0).round() as i32;
                self.content_rect = Rect {
                    x: n("x"),
                    y: n("y"),
                    width: n("w"),
                    height: n("h"),
                };
                self.viewport = (n("vw"), n("vh"));
                self.apply_layout();
                self.schedule_rounding();
            }
            "popup.size" => {
                self.popup_height = msg["h"].as_f64().unwrap_or(400.0).ceil() as i32;
                self.apply_layout();
                self.schedule_rounding();
            }
            "popup.close" => self.close_popup(),
            "cmd.open" => self.open_popup(
                PopupKind::Cmd,
                text("prefill"),
                msg["newTab"].as_bool().unwrap_or(true),
            ),
            "theme.toggle" => self.toggle_popup(PopupKind::Theme),
            "go" => {
                let new_tab = msg["newTab"].as_bool().unwrap_or(false);
                if let Some(url) =
                    state::resolve_input(&text("text"), &self.state.settings.search_url)
                {
                    self.close_popup();
                    self.navigate(url, new_tab);
                }
            }
            "open" => {
                let url = text("url");
                if is_web_url(&url) {
                    self.close_popup();
                    if msg["newTab"].as_bool().unwrap_or(false) {
                        self.new_tab(Some(url));
                    } else {
                        self.open_pinned(url);
                    }
                }
            }
            "site.open" => {
                if let Some(site) = id().and_then(|i| self.state.find_site(i)).cloned() {
                    self.open_pinned(site.url);
                }
            }
            // Onglets
            "tab.activate" => {
                if let Some(i) = id() {
                    self.close_popup();
                    self.activate_tab(i);
                }
            }
            "tab.close" => {
                if let Some(i) = id() {
                    self.close_tab(i);
                }
            }
            "tab.new" => {
                self.close_popup();
                self.new_tab(None);
            }
            "tab.duplicate" => {
                if let Some(tab) = id()
                    .and_then(|i| self.find_tab(i))
                    .filter(|t| !t.url.is_empty())
                {
                    let url = tab.url.clone();
                    self.new_tab(Some(url));
                }
            }
            "tab.copy" => {
                let url = id()
                    .and_then(|i| self.find_tab(i))
                    .map(|t| t.url.clone())
                    .unwrap_or_default();
                self.copy_text(&url);
            }
            "tab.fav" => self.add_favorite(id()),
            "copy" => {
                let text = msg["text"].as_str().unwrap_or_default().to_owned();
                self.copy_text(&text);
            }
            "tab.pin" => match msg["folder"].as_u64() {
                Some(folder) => self.add_site_to_folder(folder, id()),
                None => self.new_folder(id()),
            },
            "tab.split" => {
                if let (Some(other), Some(current)) = (id(), self.current_tab().map(|t| t.id))
                    && other != current
                {
                    self.split = Some((current, other));
                    self.page = None;
                    self.show_active();
                } else {
                    self.toggle_split();
                }
            }
            "tabs.clear" => {
                let ids: Vec<u64> = self.tabs().iter().map(|t| t.id).collect();
                for i in ids {
                    self.close_tab(i);
                }
                self.notify("Onglets du jour rangés dans l'archive (Bibliothèque).");
            }
            "tab.reopen" => self.reopen_last(),
            // Favoris
            "fav.add" => self.add_favorite(None),
            "fav.remove" => {
                if let Some(i) = msg["index"].as_u64().map(|i| i as usize)
                    && i < self.state.favorites.len()
                {
                    self.state.favorites.remove(i);
                    self.after_change();
                }
            }
            "fav.move" => {
                let (from, to) = (msg["from"].as_u64(), msg["to"].as_u64());
                if let (Some(from), Some(to)) = (from, to) {
                    let (from, to) = (from as usize, to as usize);
                    let len = self.state.favorites.len();
                    if from < len && to < len {
                        let f = self.state.favorites.remove(from);
                        self.state.favorites.insert(to, f);
                        self.after_change();
                    }
                }
            }
            "fav.rename" => {
                if let (Some(i), Some(n)) = (msg["index"].as_u64(), name())
                    && let Some(f) = self.state.favorites.get_mut(i as usize)
                {
                    f.title = n;
                    self.after_change();
                }
            }
            // Dossiers
            "folder.new" => self.new_folder(None),
            "folder.toggle" => {
                if let Some(f) = id().and_then(|i| self.state.find_folder_mut(i)) {
                    f.open = !f.open;
                    self.after_change();
                }
            }
            "folder.rename" => {
                if let (Some(i), Some(n)) = (id(), name())
                    && let Some(f) = self.state.find_folder_mut(i)
                {
                    f.name = n;
                    self.after_change();
                }
            }
            "folder.color" => {
                let color = text("color");
                if state::FOLDER_COLORS.contains(&color.as_str())
                    && let Some(f) = id().and_then(|i| self.state.find_folder_mut(i))
                {
                    f.color = color;
                    self.after_change();
                }
            }
            "folder.delete" => {
                if let Some(i) = id() {
                    for space in &mut self.state.spaces {
                        space.folders.retain(|f| f.id != i);
                    }
                    self.after_change();
                }
            }
            "folder.addsite" => {
                if let Some(folder) = id() {
                    self.add_site_to_folder(folder, None);
                }
            }
            "site.remove" => {
                if let Some(i) = id() {
                    for f in self
                        .state
                        .spaces
                        .iter_mut()
                        .flat_map(|s| s.folders.iter_mut())
                    {
                        f.sites.retain(|s| s.id != i);
                    }
                    self.after_change();
                }
            }
            "site.rename" => {
                if let (Some(i), Some(n)) = (id(), name()) {
                    for site in self
                        .state
                        .spaces
                        .iter_mut()
                        .flat_map(|s| s.folders.iter_mut())
                        .flat_map(|f| f.sites.iter_mut())
                        .filter(|s| s.id == i)
                    {
                        site.title = n.clone();
                    }
                    self.after_change();
                }
            }
            "site.newtab" => {
                if let Some(site) = id().and_then(|i| self.state.find_site(i)).cloned() {
                    self.new_tab(Some(site.url));
                }
            }
            // Espaces
            "space.switch" => self.switch_space(&text("id")),
            "space.new" => self.new_space(),
            "space.rename" => {
                if let (Some(n), Some(sp)) = (name(), self.state.space_mut(&text("id"))) {
                    sp.name = n;
                    self.after_change();
                }
            }
            "space.icon" => {
                let icon = text("icon");
                const ICONS: [&str; 8] = [
                    "home", "book", "code", "star", "globe", "heart", "music", "game",
                ];
                if ICONS.contains(&icon.as_str())
                    && let Some(sp) = self.state.space_mut(&text("id"))
                {
                    sp.icon = icon;
                    self.after_change();
                }
            }
            "space.delete" => self.delete_space(&text("id")),
            // Thème
            "theme.set" => {
                if let Ok(theme) = serde_json::from_value::<SpaceTheme>(msg["theme"].clone()) {
                    self.state.active_mut().theme = theme.sanitized();
                    self.schedule_save();
                    self.push();
                }
            }
            "theme.reset" => {
                let index = self
                    .state
                    .spaces
                    .iter()
                    .position(|s| s.id == self.state.active_space)
                    .unwrap_or(0);
                self.state.active_mut().theme = SpaceTheme::preset(index);
                self.schedule_save();
                self.push();
            }
            "settings.set" => {
                self.apply_settings_patch(&msg["patch"]);
                blocker::configure(&self.state.settings);
                self.schedule_save();
                self.push();
                self.schedule_rounding();
            }
            // Navigation
            "nav" => self.nav(&text("dir")),
            "split.toggle" => self.toggle_split(),
            // Session privée
            "private.toggle" => {
                if self.private.on {
                    self.leave_private();
                } else {
                    self.enter_private();
                }
            }
            "private.quit" => self.wipe_private(),
            "tor.newcircuit" => self.new_tor_circuit(),
            "url.copy" => {
                let url = self
                    .current_tab()
                    .map(|t| t.url.clone())
                    .unwrap_or_default();
                self.copy_text(&url);
            }
            "sidebar.toggle" => {
                self.state.settings.sidebar_hidden = !self.state.settings.sidebar_hidden;
                self.sidebar_peek = false;
                self.after_change();
            }
            "sidebar.peek" => {
                let on = msg["on"].as_bool().unwrap_or(false);
                if on != self.sidebar_peek {
                    self.sidebar_peek = on;
                    self.push();
                }
            }
            "blocker.site" => {
                // Active / désactive le bloqueur sur le site de la page courante.
                let host = self
                    .current_tab()
                    .map(|t| host_of(&t.url))
                    .unwrap_or_default();
                if !host.is_empty() {
                    let list = &mut self.state.settings.blocker_allowlist;
                    let enabled_now = if let Some(i) = list.iter().position(|h| *h == host) {
                        list.remove(i);
                        true
                    } else {
                        list.push(host.clone());
                        false
                    };
                    blocker::configure(&self.state.settings);
                    self.toast = Some(if enabled_now {
                        format!("Bloqueur réactivé sur {host}.")
                    } else {
                        format!("Bloqueur désactivé sur {host}.")
                    });
                    self.nav("reload");
                    self.after_change();
                }
            }
            "filters.update" => {
                blocker::refresh_now();
                self.notify("Mise à jour des listes de filtres…");
            }
            "data.clear" => self.clear_data(&text("what")),
            // Pages internes
            "page.open" => {
                let page = match text("page").as_str() {
                    "settings" => Some(Page::Settings(text("section"))),
                    "library" => Some(Page::Library(if text("tab").is_empty() {
                        "downloads".into()
                    } else {
                        text("tab")
                    })),
                    "board" => id()
                        .filter(|i| self.state.boards.iter().any(|b| b.id == *i))
                        .map(Page::Board),
                    "tutorial" => Some(Page::Tutorial),
                    _ => None,
                };
                if let Some(page) = page {
                    self.open_page(page);
                }
            }
            "page.close" => self.close_page(),
            "tutorial.done" => {
                self.state.settings.tutorial_done = true;
                self.page = None;
                self.schedule_save();
                self.show_active();
            }
            // Bibliothèque
            "archive.restore" => {
                if let Some(i) = id()
                    && let Some(pos) = self.state.archived.iter().position(|a| a.id == i)
                {
                    let a = self.state.archived.remove(pos);
                    if self.state.space(&a.space).is_some() && !self.private.on {
                        self.state.active_space = a.space.clone();
                    }
                    self.private.on = false;
                    self.new_tab(Some(a.url));
                }
            }
            "archive.delete" => {
                if let Some(i) = id() {
                    self.state.archived.retain(|a| a.id != i);
                    self.after_change();
                }
            }
            "download.open" | "download.reveal" => {
                let reveal = t == "download.reveal";
                let path = msg["id"]
                    .as_u64()
                    .and_then(|i| self.find_download(i as u32))
                    .map(|d| d.path.clone())
                    .unwrap_or_default();
                if !open_path(&path, reveal) {
                    self.notify("Fichier introuvable (déplacé ou supprimé ?).");
                }
            }
            "download.cancel" => {
                if let Some(cb) = msg["id"]
                    .as_u64()
                    .and_then(|i| self.download_callbacks.get(&(i as u32)))
                {
                    cb.cancel();
                }
            }
            "download.remove" => {
                if let Some(i) = msg["id"].as_u64().map(|i| i as u32) {
                    self.state
                        .downloads
                        .retain(|d| d.id != i || d.status == "in_progress");
                    self.private
                        .downloads
                        .retain(|d| d.id != i || d.status == "in_progress");
                    self.after_change();
                }
            }
            "downloads.clear" => {
                self.state.downloads.retain(|d| d.status == "in_progress");
                self.private.downloads.retain(|d| d.status == "in_progress");
                self.after_change();
            }
            // Tableaux créatifs
            "board.new" => {
                let id = self.state.alloc_id();
                let n = self.state.boards.len() + 1;
                self.state.boards.insert(
                    0,
                    Board {
                        id,
                        name: name().unwrap_or_else(|| format!("Tableau {n}")),
                        created: now(),
                        items: Vec::new(),
                        arrows: Vec::new(),
                    },
                );
                self.schedule_save();
                self.open_page(Page::Board(id));
            }
            "board.save" => {
                if let Ok(board) = serde_json::from_value::<Board>(msg["board"].clone()) {
                    let valid = board.items.len() <= 2000
                        && board
                            .items
                            .iter()
                            .all(|i| i.src.len() <= 4 * 1024 * 1024 && i.text.len() <= 20_000);
                    if !valid {
                        self.notify("Tableau trop volumineux : modification ignorée.");
                    } else if let Some(existing) = self.state.board_mut(board.id) {
                        let max_item = board.items.iter().map(|i| i.id).max().unwrap_or(0);
                        *existing = board;
                        if max_item > self.state.next_id {
                            self.state.next_id = max_item;
                        }
                        self.schedule_save();
                    }
                }
            }
            "board.rename" => {
                if let (Some(i), Some(n)) = (id(), name())
                    && let Some(b) = self.state.board_mut(i)
                {
                    b.name = n;
                    self.after_change();
                }
            }
            "board.delete" => {
                if let Some(i) = id() {
                    self.state.boards.retain(|b| b.id != i);
                    if self.page == Some(Page::Board(i)) {
                        self.page = Some(Page::Library("boards".into()));
                    }
                    self.after_change();
                    self.show_active();
                }
            }
            "action" => self.action(&text("name")),
            _ => eprintln!("[nimaigai] message inconnu : {t}"),
        }
    }

    fn apply_settings_patch(&mut self, patch: &Json) {
        let settings = &mut self.state.settings;
        if let Some(v) = patch
            .get("density")
            .cloned()
            .and_then(|v| serde_json::from_value(v).ok())
        {
            settings.density = v;
        }
        if let Some(v) = patch
            .get("radius")
            .cloned()
            .and_then(|v| serde_json::from_value(v).ok())
        {
            settings.radius = v;
        }
        let flag = |k: &str| patch[k].as_bool();
        if let Some(v) = flag("highlightFolders") {
            settings.highlight_folders = v;
        }
        if let Some(v) = flag("showFolderCounts") {
            settings.show_folder_counts = v;
        }
        if let Some(v) = flag("torWarningSeen") {
            settings.tor_warning_seen = v;
        }
        if let Some(v) = flag("blockerEnabled") {
            settings.blocker_enabled = v;
        }
        if let Some(v) = flag("fingerprint") {
            settings.fingerprint_protection = v;
        }
        if let Some(v) = flag("gpc") {
            settings.gpc = v;
        }
        if let Some(v) = flag("autoArchive") {
            settings.auto_archive = v;
        }
        if let Some(v) = flag("sidebarHidden") {
            settings.sidebar_hidden = v;
        }
        if let Some(v) = patch["searchEngine"].as_str()
            && state::SEARCH_ENGINES.iter().any(|(k, _, _)| *k == v)
        {
            settings.search_engine = v.into();
            settings.search_url = state::search_url(v).into();
        }
        if let Some(list) = patch["blockerAllowlist"].as_array() {
            settings.blocker_allowlist = list
                .iter()
                .filter_map(|v| v.as_str())
                .map(|h| h.trim().to_ascii_lowercase())
                .filter(|h| !h.is_empty() && h.len() < 256)
                .take(500)
                .collect();
        }
        if let Some(v) = patch["commandKey"].as_str()
            && (v == "T" || v == "K")
        {
            settings.command_key = v.into();
        }
        if let Some(v) = patch["privateColor"].as_str()
            && [
                "#9A8CFF", "#3FC2B2", "#E8A93C", "#F06A8A", "#6FA8FF", "#A3A7B7",
            ]
            .contains(&v)
        {
            settings.private_color = v.into();
        }
    }

    fn nav(&mut self, dir: &str) {
        let Some(browser) = self.active_browser() else {
            return;
        };
        match dir {
            "back" => browser.go_back(),
            "forward" => browser.go_forward(),
            "reload" => browser.reload(),
            "reload.hard" => browser.reload_ignore_cache(),
            "stop" => browser.stop_load(),
            "zoom.in" | "zoom.out" | "zoom.reset" => {
                if let Some(host) = browser.host() {
                    let level = match dir {
                        "zoom.in" => host.zoom_level() + 0.5,
                        "zoom.out" => host.zoom_level() - 0.5,
                        _ => 0.0,
                    };
                    host.set_zoom_level(level.clamp(-4.0, 6.0));
                    let percent = (1.2f64.powf(level.clamp(-4.0, 6.0)) * 100.0).round();
                    self.notify(format!("Zoom : {percent} %"));
                }
            }
            "print" => {
                if let Some(host) = browser.host() {
                    host.print();
                }
            }
            "devtools" => {
                if let Some(host) = browser.host() {
                    let info = WindowInfo::default();
                    host.show_dev_tools(Some(&info), None, None, None);
                }
            }
            "source" => {
                if let Some(frame) = browser.main_frame() {
                    frame.view_source();
                }
            }
            _ => {}
        }
    }

    fn reopen_last(&mut self) {
        if self.private.on || self.state.archived.is_empty() {
            self.notify("Aucun onglet fermé à rouvrir.");
            return;
        }
        let a = self.state.archived.remove(0);
        self.new_tab(Some(a.url));
    }

    fn copy_text(&mut self, text: &str) {
        if text.is_empty() {
            self.notify("Aucune adresse à copier.");
            return;
        }
        let ok = std::process::Command::new("/usr/bin/pbcopy")
            .stdin(std::process::Stdio::piped())
            .spawn()
            .and_then(|mut child| {
                use std::io::Write;
                if let Some(mut stdin) = child.stdin.take() {
                    stdin.write_all(text.as_bytes())?;
                }
                child.wait()
            })
            .is_ok_and(|status| status.success());
        self.notify(if ok {
            "Adresse copiée."
        } else {
            "Copie impossible."
        });
    }

    /// Actions de la barre de commande (DA §11) : toutes ouvrent une vraie fonction.
    fn action(&mut self, name: &str) {
        self.close_popup();
        match name {
            "theme" => self.toggle_popup(PopupKind::Theme),
            "private" => self.enter_private(),
            "copy-url" => {
                let url = self
                    .current_tab()
                    .map(|t| t.url.clone())
                    .unwrap_or_default();
                self.copy_text(&url);
            }
            "settings" => self.open_page(Page::Settings(String::new())),
            "downloads" => self.open_page(Page::Library("downloads".into())),
            "library" => self.open_page(Page::Library("archive".into())),
            "boards" => self.open_page(Page::Library("boards".into())),
            "easel" => self.handle_message(&json!({ "t": "board.new" }), false),
            "split" => self.toggle_split(),
            "folder.new" => self.new_folder(None),
            "space.new" => self.new_space(),
            "fav.add" => self.add_favorite(None),
            "tutorial" => self.open_page(Page::Tutorial),
            "reopen" => self.reopen_last(),
            "devtools" => self.nav("devtools"),
            "print" => self.nav("print"),
            "source" => self.nav("source"),
            "zoom.in" | "zoom.out" | "zoom.reset" => self.nav(name),
            "filters.update" => {
                blocker::refresh_now();
                self.notify("Mise à jour des listes de filtres…");
            }
            _ => eprintln!("[nimaigai] action inconnue : {name}"),
        }
    }

    // — Raccourcis clavier (DA §11) —

    fn handle_shortcut(&mut self, sc: Shortcut) -> bool {
        const VK_ESCAPE: i32 = 0x1B;
        const VK_LEFT: i32 = 0x25;
        const VK_RIGHT: i32 = 0x27;
        const VK_OEM_4: i32 = 0xDB; // [
        const VK_OEM_6: i32 = 0xDD; // ]
        const VK_OEM_PLUS: i32 = 0xBB;
        const VK_OEM_MINUS: i32 = 0xBD;
        const VK_OEM_COMMA: i32 = 0xBC;
        let key = |c: char| c as i32;

        if sc.key == VK_ESCAPE && !sc.cmd {
            if self.popup_kind.is_some() {
                self.close_popup();
                return true;
            }
            if self.page.is_some() && self.page != Some(Page::Tutorial) {
                // Laisse l'interface gérer Échap dans ses propres champs.
                return false;
            }
            return false;
        }
        if sc.ctrl && sc.shift && sc.key == VK_OEM_PLUS {
            self.toggle_split();
            return true;
        }
        if !sc.cmd || sc.ctrl || sc.alt {
            return false;
        }
        let command_key = key(self
            .state
            .settings
            .command_key
            .chars()
            .next()
            .unwrap_or('T'));
        match (sc.shift, sc.key) {
            (false, k) if k == command_key => {
                if self.popup_kind == Some(PopupKind::Cmd) {
                    self.close_popup();
                } else if self.page.is_none()
                    && self
                        .active_tab_id()
                        .is_some_and(|id| !self.tab_views.contains_key(&id))
                {
                    // Déjà sur la page d'accueil : la barre de commande y est.
                    self.push();
                } else {
                    self.open_popup(PopupKind::Cmd, String::new(), true);
                }
            }
            (false, k) if k == key('N') => self.new_tab(None),
            (false, k) if k == key('L') => {
                let url = self
                    .current_tab()
                    .map(|t| t.url.clone())
                    .unwrap_or_default();
                self.open_popup(PopupKind::Cmd, url, false);
            }
            (false, k) if k == key('W') => {
                if self.page.is_some() {
                    self.close_page();
                } else if let Some(id) = self.active_tab_id() {
                    self.close_tab(id);
                }
            }
            (false, k) if k == key('R') => self.nav("reload"),
            (true, k) if k == key('R') => self.nav("reload.hard"),
            (false, VK_OEM_4) | (false, VK_LEFT) => self.nav("back"),
            (false, VK_OEM_6) | (false, VK_RIGHT) => self.nav("forward"),
            (false, VK_OEM_PLUS) => self.nav("zoom.in"),
            (false, VK_OEM_MINUS) => self.nav("zoom.out"),
            (false, k) if k == key('0') => self.nav("zoom.reset"),
            (false, k) if k == key('P') => self.nav("print"),
            (false, k) if k == key('S') => {
                self.state.settings.sidebar_hidden = !self.state.settings.sidebar_hidden;
                self.sidebar_peek = false;
                self.after_change();
            }
            (false, k) if k == key('D') => self.add_favorite(None),
            (false, k) if k == key('Y') => self.action("library"),
            (false, VK_OEM_COMMA) => self.action("settings"),
            (false, k) if (key('1')..=key('9')).contains(&k) => {
                let index = (k - key('1')) as usize;
                if let Some(id) = self.state.spaces.get(index).map(|s| s.id.clone()) {
                    self.switch_space(&id);
                }
            }
            (true, k) if k == key('T') => self.reopen_last(),
            (true, k) if k == key('N') => self.enter_private(),
            (true, k) if k == key('W') => {
                if self.private.on || !self.private.tabs.is_empty() {
                    self.wipe_private();
                } else {
                    return false;
                }
            }
            (true, k) if k == key('L') => self.new_tor_circuit(),
            (true, k) if k == key('K') => self.toggle_popup(PopupKind::Theme),
            (true, k) if k == key('C') => {
                let url = self
                    .current_tab()
                    .map(|t| t.url.clone())
                    .unwrap_or_default();
                self.copy_text(&url);
            }
            (true, k) if k == key('J') => self.action("downloads"),
            (true, k) if k == key('E') => self.action("easel"),
            (true, k) if k == key('D') => self.new_folder(None),
            (true, k) if k == key('I') => self.nav("devtools"),
            (true, k) if k == key('U') => self.nav("source"),
            _ => return false,
        }
        true
    }
}

/// Même page, à la barre oblique finale près.
fn same_page(a: &str, b: &str) -> bool {
    !a.is_empty() && a.trim_end_matches('/') == b.trim_end_matches('/')
}

/// Hôte d'une adresse web, sans « www. ».
pub fn host_of(url: &str) -> String {
    url.split("://")
        .nth(1)
        .unwrap_or("")
        .split(['/', ':', '?', '#'])
        .next()
        .unwrap_or("")
        .trim_start_matches("www.")
        .to_ascii_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meme_page() {
        assert!(same_page("https://lichess.org/", "https://lichess.org"));
        assert!(!same_page("", ""));
        assert!(!same_page("https://a.org/x", "https://a.org/y"));
    }

    #[test]
    fn hotes() {
        assert_eq!(host_of("https://www.YouTube.com/watch?v=1"), "youtube.com");
        assert_eq!(host_of("http://localhost:3000/x"), "localhost");
        assert_eq!(host_of("file:///tmp/a"), "");
    }

    #[test]
    fn archivage_12h() {
        let mut state = State::default();
        state.spaces[0].tabs = vec![
            Tab {
                id: 1,
                title: "vieux".into(),
                url: "https://a.org/".into(),
                last_active: 1,
            },
            Tab {
                id: 2,
                title: "récent".into(),
                url: "https://b.org/".into(),
                last_active: now(),
            },
        ];
        state.spaces[0].active_tab = Some(1);
        archive_old_tabs(&mut state);
        assert_eq!(state.spaces[0].tabs.len(), 1);
        assert_eq!(state.spaces[0].active_tab, Some(2));
        assert_eq!(state.archived.len(), 1);
        assert_eq!(state.archived[0].url, "https://a.org/");
    }
}
