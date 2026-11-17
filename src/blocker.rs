//! Bloqueur de pisteurs : moteur `adblock` (celui de Brave) avec EasyList et EasyPrivacy.
//!
//! Les listes sont téléchargées au premier lancement puis tous les 4 jours, et gardées dans
//! `~/Library/Application Support/Nimaigai/filtres/`. Chaque requête d'une page web passe par
//! `on_before_resource_load` (thread IO de Chromium) avant de partir.

use adblock::{
    Engine,
    lists::{FilterSet, ParseOptions},
    request::Request as AbRequest,
};
use cef::*;
use std::{
    fs,
    path::PathBuf,
    sync::{
        Arc, RwLock,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, SystemTime},
};

const LISTS: &[(&str, &str)] = &[
    ("easylist", "https://easylist.to/easylist/easylist.txt"),
    (
        "easyprivacy",
        "https://easylist.to/easylist/easyprivacy.txt",
    ),
];
const MAX_AGE: Duration = Duration::from_secs(4 * 24 * 3600);

static ENGINE: RwLock<Option<Arc<Engine>>> = RwLock::new(None);

/// Réglages lus sur le thread IO à chaque requête.
static ENABLED: AtomicBool = AtomicBool::new(true);
static GPC: AtomicBool = AtomicBool::new(true);
static UPDATING: AtomicBool = AtomicBool::new(false);
static ALLOWLIST: RwLock<Vec<String>> = RwLock::new(Vec::new());

fn lists_dir() -> PathBuf {
    crate::state::data_dir().join("filtres")
}

/// Applique les réglages de l'utilisateur (bloqueur, sites autorisés, GPC).
pub fn configure(settings: &crate::state::Settings) {
    ENABLED.store(settings.blocker_enabled, Ordering::Relaxed);
    GPC.store(settings.gpc, Ordering::Relaxed);
    *ALLOWLIST.write().unwrap_or_else(|e| e.into_inner()) = settings.blocker_allowlist.clone();
}

fn set_engine(engine: Engine) {
    *ENGINE.write().unwrap_or_else(|e| e.into_inner()) = Some(Arc::new(engine));
}

wrap_task! {
    struct FiltersUpdated;

    impl Task {
        fn execute(&self) {
            crate::ui::on_filters_updated();
        }
    }
}

fn notify_ui() {
    let mut task = FiltersUpdated::new();
    post_task(ThreadId::UI, Some(&mut task));
}

/// Charge les listes en cache tout de suite (avant la première page, pour qu'aucune requête
/// ne passe pendant le démarrage), puis les met à jour en arrière-plan si besoin.
pub fn start() {
    let dir = lists_dir();
    if let Some(engine) = build_engine(&dir) {
        set_engine(engine);
    }
    spawn_refresh(false);
}

/// Mise à jour immédiate demandée depuis les Paramètres.
pub fn refresh_now() {
    spawn_refresh(true);
}

fn spawn_refresh(force: bool) {
    if UPDATING.swap(true, Ordering::SeqCst) {
        return;
    }
    let spawned = std::thread::Builder::new()
        .name("filtres".into())
        .spawn(move || {
            let dir = lists_dir();
            if refresh_lists(&dir, force)
                && let Some(engine) = build_engine(&dir)
            {
                set_engine(engine);
            }
            UPDATING.store(false, Ordering::SeqCst);
            notify_ui();
        });
    if let Err(err) = spawned {
        UPDATING.store(false, Ordering::SeqCst);
        eprintln!("[nimaigai] mise à jour des filtres non démarrée : {err}");
    }
}

/// État des listes pour la page Paramètres.
pub fn status_json() -> serde_json::Value {
    let dir = lists_dir();
    let updated = LISTS
        .iter()
        .filter_map(|(name, _)| {
            fs::metadata(dir.join(format!("{name}.txt")))
                .and_then(|m| m.modified())
                .ok()
        })
        .filter_map(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .min();
    serde_json::json!({
        "loaded": ENGINE.read().map(|g| g.is_some()).unwrap_or(false),
        "updating": UPDATING.load(Ordering::Relaxed),
        "updated": updated,
        "lists": LISTS.iter().map(|(name, _)| *name).collect::<Vec<_>>(),
    })
}

fn build_engine(dir: &std::path::Path) -> Option<Engine> {
    let mut set = FilterSet::new(false);
    let mut any = false;
    for (name, _) in LISTS {
        if let Ok(text) = fs::read_to_string(dir.join(format!("{name}.txt"))) {
            set.add_filter_list(text, ParseOptions::default());
            any = true;
        }
    }
    any.then(|| Engine::new_with_filter_set(set))
}

/// Retourne vrai si au moins une liste a été mise à jour.
fn refresh_lists(dir: &std::path::Path, force: bool) -> bool {
    if fs::create_dir_all(dir).is_err() {
        return false;
    }
    let mut updated = false;
    for (name, url) in LISTS {
        let path = dir.join(format!("{name}.txt"));
        let fresh = fs::metadata(&path)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| SystemTime::now().duration_since(t).ok())
            .is_some_and(|age| age < MAX_AGE);
        if fresh && !force {
            continue;
        }
        match download(url) {
            // Une vraie liste fait plusieurs dizaines de milliers de lignes.
            Ok(text) if text.lines().count() > 1000 && text.starts_with('[') => {
                let tmp = path.with_extension("tmp");
                if fs::write(&tmp, text).is_ok() && fs::rename(&tmp, &path).is_ok() {
                    updated = true;
                }
            }
            Ok(_) => eprintln!("[nimaigai] liste {name} invalide, ignorée"),
            Err(err) => eprintln!("[nimaigai] liste {name} non téléchargée : {err}"),
        }
    }
    updated
}

fn download(url: &str) -> Result<String, ureq::Error> {
    ureq::get(url)
        .header("User-Agent", "Mozilla/5.0")
        .call()?
        .body_mut()
        .with_config()
        .limit(20 * 1024 * 1024)
        .read_to_string()
}

fn request_type(rt: ResourceType) -> &'static str {
    match rt {
        ResourceType::MAIN_FRAME => "document",
        ResourceType::SUB_FRAME => "subdocument",
        ResourceType::STYLESHEET => "stylesheet",
        ResourceType::SCRIPT => "script",
        ResourceType::IMAGE | ResourceType::FAVICON => "image",
        ResourceType::FONT_RESOURCE => "font",
        ResourceType::OBJECT | ResourceType::PLUGIN_RESOURCE => "object",
        ResourceType::MEDIA => "media",
        ResourceType::XHR => "xmlhttprequest",
        ResourceType::PING => "ping",
        ResourceType::CSP_REPORT => "csp_report",
        _ => "other",
    }
}

/// Décide si une requête doit être bloquée. `source` est l'adresse de la page.
pub fn should_block(url: &str, source: &str, kind: &str, method: &str) -> bool {
    if !(url.starts_with("http://") || url.starts_with("https://"))
        || !ENABLED.load(Ordering::Relaxed)
    {
        return false;
    }
    let source_host = crate::ui::host_of(source);
    if !source_host.is_empty()
        && ALLOWLIST
            .read()
            .map(|list| list.contains(&source_host))
            .unwrap_or(false)
    {
        return false;
    }
    let engine = ENGINE.read().ok().and_then(|g| g.clone());
    let Some(engine) = engine else { return false };
    match AbRequest::new(url, source, kind, method) {
        Ok(req) => engine.check_network_request(&req).should_block(),
        Err(_) => false,
    }
}

wrap_task! {
    struct NotifyBlocked {
        browser_id: i32,
    }

    impl Task {
        fn execute(&self) {
            crate::ui::on_blocked(self.browser_id);
        }
    }
}

wrap_resource_request_handler! {
    pub struct NmResourceRequestHandler {
        browser_id: i32,
    }

    impl ResourceRequestHandler {
        fn on_before_resource_load(
            &self,
            browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            request: Option<&mut Request>,
            _callback: Option<&mut Callback>,
        ) -> ReturnValue {
            let Some(request) = request else { return ReturnValue::CONTINUE };
            let url = CefString::from(&request.url()).to_string();
            if !(url.starts_with("http://") || url.starts_with("https://")) {
                return ReturnValue::CONTINUE;
            }
            // Global Privacy Control : « ne vendez pas et ne partagez pas mes données ».
            if GPC.load(Ordering::Relaxed) {
                request.set_header_by_name(Some(&CefString::from("Sec-GPC")), Some(&CefString::from("1")), 1);
            }

            let rt = request.resource_type();
            if rt == ResourceType::MAIN_FRAME {
                return ReturnValue::CONTINUE;
            }
            let source = browser
                .and_then(|b| b.main_frame())
                .map(|f| CefString::from(&f.url()).to_string())
                .unwrap_or_default();
            let method = CefString::from(&request.method()).to_string();
            if should_block(&url, &source, request_type(rt), &method) {
                let mut task = NotifyBlocked::new(self.browser_id);
                post_task(ThreadId::UI, Some(&mut task));
                return ReturnValue::CANCEL;
            }
            ReturnValue::CONTINUE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn regles_de_base() {
        let mut set = FilterSet::new(false);
        set.add_filter_list(
            "||tracker.example^\n@@||tracker.example/ok.js".into(),
            ParseOptions::default(),
        );
        let engine = Engine::new_with_filter_set(set);
        let check = |url: &str| {
            engine
                .check_network_request(
                    &AbRequest::new(url, "https://site.org/", "script", "GET").unwrap(),
                )
                .should_block()
        };
        assert!(check("https://tracker.example/pixel.js"));
        assert!(!check("https://tracker.example/ok.js"));
        assert!(!check("https://site.org/app.js"));
    }
}

#[cfg(test)]
mod tests_listes_reelles {
    use super::*;

    /// Utilise les listes téléchargées par l'application (ignoré si absentes).
    #[test]
    #[ignore]
    fn listes_reelles() {
        let start = std::time::Instant::now();
        let Some(engine) = build_engine(&lists_dir()) else {
            return;
        };
        eprintln!("moteur construit en {:?}", start.elapsed());
        for (url, source) in [
            (
                "https://www.google-analytics.com/collect?v=1&t=pageview",
                "file:///tmp/t.html",
            ),
            (
                "https://www.googletagmanager.com/gtag/js?id=G-TEST",
                "https://site.org/",
            ),
            (
                "https://googleads.g.doubleclick.net/pagead/viewthroughconversion/1/",
                "https://site.org/",
            ),
        ] {
            let req = AbRequest::new(url, source, "script", "GET");
            eprintln!(
                "{url} ← {source} : {:?}",
                req.as_ref()
                    .map(|r| engine.check_network_request(r).should_block())
                    .map_err(|e| format!("{e:?}"))
            );
        }
    }
}
