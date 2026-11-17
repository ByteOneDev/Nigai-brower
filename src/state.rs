//! Modèle persistant du navigateur : espaces, thèmes, dossiers, favoris, onglets, archive,
//! téléchargements et tableaux créatifs.
//!
//! Reprend le contrat `SpaceTheme` de la DA (§15). Tout est sérialisé en JSON dans
//! `~/Library/Application Support/Nimaigai/state.json`. La session privée n'est jamais écrite.

use serde::{Deserialize, Serialize};
use std::{fs, io, path::PathBuf};

pub const STATE_VERSION: u32 = 2;

/// Nombre maximal d'onglets gardés dans l'archive.
pub const ARCHIVE_LIMIT: usize = 300;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct HueSat {
    /// Teinte, 0 à 359 (angle depuis le haut, sens horaire).
    pub h: u16,
    /// Saturation, 0 à 100 (distance au centre de la roue).
    pub s: u8,
}

impl HueSat {
    pub const fn new(h: u16, s: u8) -> Self {
        Self { h, s }
    }

    pub fn clamped(self) -> Self {
        Self {
            h: self.h % 360,
            s: self.s.min(100),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Clair,
    Auto,
    Sombre,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FrameStyle {
    Lisse,
    Grain,
    Papier,
    Pointille,
    Quadrillage,
    Hachures,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SpaceTheme {
    /// 1 à 3 points ; le premier est l'accent.
    pub points: Vec<HueSat>,
    pub mode: Mode,
    pub style: FrameStyle,
    /// Intensité du motif, 0 à 100.
    pub amount: u8,
}

impl SpaceTheme {
    /// Ramène un thème venu de l'interface dans les bornes de la DA.
    pub fn sanitized(mut self) -> Self {
        self.points.truncate(3);
        if self.points.is_empty() {
            self.points.push(HueSat::new(230, 72));
        }
        self.points = self.points.into_iter().map(HueSat::clamped).collect();
        self.amount = self.amount.min(100);
        self
    }

    /// Thème de départ d'un nouvel espace, choisi parmi les couleurs prédéfinies de la DA.
    pub fn preset(index: usize) -> Self {
        const PRESETS: [(u16, u8, FrameStyle); 8] = [
            (22, 78, FrameStyle::Papier),
            (230, 72, FrameStyle::Grain),
            (150, 55, FrameStyle::Quadrillage),
            (265, 70, FrameStyle::Grain),
            (38, 85, FrameStyle::Pointille),
            (180, 70, FrameStyle::Lisse),
            (315, 68, FrameStyle::Hachures),
            (205, 78, FrameStyle::Grain),
        ];
        let (h, s, style) = PRESETS[index % PRESETS.len()];
        Self {
            points: vec![HueSat::new(h, s)],
            mode: Mode::Clair,
            style,
            amount: 45,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Site {
    pub id: u64,
    pub title: String,
    pub url: String,
}

/// Couleurs de dossiers de la DA (§4.4).
pub const FOLDER_COLORS: [&str; 8] = [
    "blue", "amber", "green", "pink", "teal", "gold", "rose", "violet",
];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Folder {
    pub id: u64,
    pub name: String,
    /// Clé de couleur de la palette des dossiers (voir `FOLDER_COLORS`).
    pub color: String,
    pub open: bool,
    pub sites: Vec<Site>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Tab {
    pub id: u64,
    pub title: String,
    /// Vide pour un nouvel onglet qui affiche la page d'accueil (barre de commande).
    pub url: String,
    /// Horodatage (secondes Unix) de la dernière activation, pour l'archivage après 12 h.
    #[serde(default)]
    pub last_active: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Space {
    pub id: String,
    pub name: String,
    /// Picto du bouton d'espace : home, book, code, star, globe, heart, music, game.
    pub icon: String,
    pub theme: SpaceTheme,
    pub folders: Vec<Folder>,
    pub tabs: Vec<Tab>,
    pub active_tab: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Favorite {
    pub title: String,
    pub url: String,
    pub mono: String,
    pub color: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ArchivedTab {
    pub id: u64,
    pub title: String,
    pub url: String,
    pub space: String,
    /// Secondes Unix.
    pub archived_at: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Download {
    pub id: u32,
    pub url: String,
    pub name: String,
    pub path: String,
    pub received: i64,
    pub total: i64,
    /// in_progress, complete, canceled, interrupted
    pub status: String,
    /// Secondes Unix.
    pub started: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BoardItem {
    pub id: u64,
    /// note, text, link, image
    pub kind: String,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    #[serde(default)]
    pub color: String,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub url: String,
    /// Image : data URL (réduite dans l'interface avant envoi).
    #[serde(default)]
    pub src: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BoardArrow {
    pub from: u64,
    pub to: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Board {
    pub id: u64,
    pub name: String,
    pub created: u64,
    pub items: Vec<BoardItem>,
    #[serde(default)]
    pub arrows: Vec<BoardArrow>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Density {
    Confort,
    Compact,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Radius {
    Droit,
    Doux,
    Rond,
}

/// Moteurs de recherche proposés : (clé, nom, URL avec `%s`).
pub const SEARCH_ENGINES: [(&str, &str, &str); 6] = [
    ("duckduckgo", "DuckDuckGo", "https://duckduckgo.com/?q=%s"),
    (
        "startpage",
        "Startpage",
        "https://www.startpage.com/do/search?q=%s",
    ),
    (
        "brave",
        "Brave Search",
        "https://search.brave.com/search?q=%s",
    ),
    ("qwant", "Qwant", "https://www.qwant.com/?q=%s"),
    ("ecosia", "Ecosia", "https://www.ecosia.org/search?q=%s"),
    ("google", "Google", "https://www.google.com/search?q=%s"),
];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub density: Density,
    pub radius: Radius,
    pub translucent: bool,
    pub highlight_folders: bool,
    pub show_folder_counts: bool,
    pub sidebar_hidden: bool,
    /// Couleur de la session privée (hexadécimal, palette §4.3).
    pub private_color: String,
    /// Moteur de recherche : URL avec `%s` à la place de la requête.
    pub search_url: String,
    /// Clé du moteur dans `SEARCH_ENGINES`.
    pub search_engine: String,
    /// Avertissement « Tor est plus lent » déjà accepté.
    pub tor_warning_seen: bool,
    pub blocker_enabled: bool,
    /// Sites (hôtes) sur lesquels le bloqueur est désactivé.
    pub blocker_allowlist: Vec<String>,
    pub fingerprint_protection: bool,
    pub gpc: bool,
    /// Archive automatique des onglets inactifs depuis 12 h.
    pub auto_archive: bool,
    /// Touche de la barre de commande avec ⌘ : « T » ou « K ».
    pub command_key: String,
    pub tutorial_done: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            density: Density::Confort,
            radius: Radius::Doux,
            translucent: false,
            highlight_folders: true,
            show_folder_counts: true,
            sidebar_hidden: false,
            private_color: "#9A8CFF".into(),
            search_url: SEARCH_ENGINES[0].2.into(),
            search_engine: SEARCH_ENGINES[0].0.into(),
            tor_warning_seen: false,
            blocker_enabled: true,
            blocker_allowlist: Vec::new(),
            fingerprint_protection: true,
            gpc: true,
            auto_archive: true,
            command_key: "T".into(),
            tutorial_done: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct State {
    pub version: u32,
    pub spaces: Vec<Space>,
    pub active_space: String,
    pub favorites: Vec<Favorite>,
    pub settings: Settings,
    pub next_id: u64,
    #[serde(default)]
    pub archived: Vec<ArchivedTab>,
    #[serde(default)]
    pub downloads: Vec<Download>,
    #[serde(default)]
    pub boards: Vec<Board>,
}

pub fn new_space(id: String, name: String, icon: &str, theme: SpaceTheme) -> Space {
    Space {
        id,
        name,
        icon: icon.into(),
        theme,
        folders: Vec::new(),
        tabs: Vec::new(),
        active_tab: None,
    }
}

impl Default for State {
    /// Un seul espace vide, sans favoris ni dossiers : tout se construit à l'usage.
    fn default() -> Self {
        Self {
            version: STATE_VERSION,
            spaces: vec![new_space(
                "perso".into(),
                "Perso".into(),
                "home",
                SpaceTheme::preset(0),
            )],
            active_space: "perso".into(),
            favorites: Vec::new(),
            settings: Settings::default(),
            next_id: 100,
            archived: Vec::new(),
            downloads: Vec::new(),
            boards: Vec::new(),
        }
    }
}

impl State {
    pub fn alloc_id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }

    pub fn space(&self, id: &str) -> Option<&Space> {
        self.spaces.iter().find(|s| s.id == id)
    }

    pub fn space_mut(&mut self, id: &str) -> Option<&mut Space> {
        self.spaces.iter_mut().find(|s| s.id == id)
    }

    pub fn active(&self) -> &Space {
        self.space(&self.active_space)
            .or_else(|| self.spaces.first())
            .expect("au moins un espace")
    }

    pub fn active_mut(&mut self) -> &mut Space {
        let id = if self.space(&self.active_space).is_some() {
            self.active_space.clone()
        } else {
            self.spaces[0].id.clone()
        };
        self.space_mut(&id).expect("au moins un espace")
    }

    /// Retrouve l'onglet `id` dans n'importe quel espace.
    pub fn find_tab_mut(&mut self, id: u64) -> Option<&mut Tab> {
        self.spaces
            .iter_mut()
            .flat_map(|s| s.tabs.iter_mut())
            .find(|t| t.id == id)
    }

    pub fn find_site(&self, id: u64) -> Option<&Site> {
        self.spaces
            .iter()
            .flat_map(|s| s.folders.iter())
            .flat_map(|f| f.sites.iter())
            .find(|s| s.id == id)
    }

    pub fn find_folder_mut(&mut self, id: u64) -> Option<&mut Folder> {
        self.spaces
            .iter_mut()
            .flat_map(|s| s.folders.iter_mut())
            .find(|f| f.id == id)
    }

    pub fn board_mut(&mut self, id: u64) -> Option<&mut Board> {
        self.boards.iter_mut().find(|b| b.id == id)
    }

    /// Range un onglet fermé dans l'archive (les plus récents d'abord).
    pub fn archive_tab(&mut self, tab: &Tab, space: &str, at: u64) {
        if tab.url.is_empty() {
            return;
        }
        self.archived.retain(|a| a.url != tab.url);
        self.archived.insert(
            0,
            ArchivedTab {
                id: tab.id,
                title: tab.title.clone(),
                url: tab.url.clone(),
                space: space.into(),
                archived_at: at,
            },
        );
        self.archived.truncate(ARCHIVE_LIMIT);
    }

    /// Corrige un état chargé depuis le disque : ids, bornes, espace actif, migrations.
    pub fn repair(mut self) -> Self {
        if self.version < 2 {
            self = self.remove_examples();
        }
        if self.spaces.is_empty() {
            return Self::default();
        }
        let mut max_id = self.next_id;
        for space in &mut self.spaces {
            space.theme = space.theme.clone().sanitized();
            for folder in &space.folders {
                max_id = max_id.max(folder.id);
                for s in &folder.sites {
                    max_id = max_id.max(s.id);
                }
            }
            for t in &space.tabs {
                max_id = max_id.max(t.id);
            }
            if let Some(active) = space.active_tab
                && !space.tabs.iter().any(|t| t.id == active)
            {
                space.active_tab = space.tabs.last().map(|t| t.id);
            }
        }
        for b in &self.boards {
            max_id = max_id.max(b.id);
            for i in &b.items {
                max_id = max_id.max(i.id);
            }
        }
        for a in &self.archived {
            max_id = max_id.max(a.id);
        }
        // Les ids sous 100 restent réservés (anciens exemples).
        self.next_id = max_id.max(100);
        if self.space(&self.active_space).is_none() {
            self.active_space = self.spaces[0].id.clone();
        }
        if !SEARCH_ENGINES
            .iter()
            .any(|(k, _, _)| *k == self.settings.search_engine)
        {
            self.settings.search_engine = SEARCH_ENGINES[0].0.into();
        }
        self.settings.search_url = search_url(&self.settings.search_engine).into();
        if self.settings.command_key != "K" {
            self.settings.command_key = "T".into();
        }
        self.version = STATE_VERSION;
        self
    }

    /// Migration v1 → v2 : retire le contenu d'exemple installé par la première version
    /// (favoris, dossiers et espaces de démonstration) en gardant les onglets ouverts.
    fn remove_examples(mut self) -> Self {
        const EXAMPLE_FAVORITES: [&str; 8] = [
            "https://github.com/",
            "https://www.youtube.com/",
            "https://lichess.org/",
            "https://discord.com/app",
            "https://claude.ai/",
            "https://fr.wikipedia.org/",
            "https://mail.proton.me/",
            "https://mail.google.com/",
        ];
        const EXAMPLE_FOLDERS: [(u64, &str); 3] =
            [(1, "Échecs"), (5, "Cours — Réseaux"), (8, "Navigateur")];
        self.favorites
            .retain(|f| !EXAMPLE_FAVORITES.contains(&f.url.as_str()));
        for space in &mut self.spaces {
            space.folders.retain(|f| {
                !EXAMPLE_FOLDERS
                    .iter()
                    .any(|(id, name)| f.id == *id && f.name == *name)
            });
        }
        // Les espaces d'exemple vides disparaissent ; leurs onglets rejoignent le premier espace.
        let mut orphan_tabs = Vec::new();
        self.spaces.retain_mut(|s| {
            let example = matches!(s.id.as_str(), "etudes" | "dev") && s.folders.is_empty();
            if example {
                orphan_tabs.append(&mut s.tabs);
            }
            !example
        });
        if self.spaces.is_empty() {
            self.spaces.push(new_space(
                "perso".into(),
                "Perso".into(),
                "home",
                SpaceTheme::preset(0),
            ));
        }
        let first = &mut self.spaces[0];
        if first.active_tab.is_none() {
            first.active_tab = orphan_tabs.last().map(|t| t.id);
        }
        first.tabs.extend(orphan_tabs);
        if !self.spaces.iter().any(|s| s.id == self.active_space) {
            self.active_space = self.spaces[0].id.clone();
        }
        self
    }
}

pub fn search_url(engine: &str) -> &'static str {
    SEARCH_ENGINES
        .iter()
        .find(|(k, _, _)| *k == engine)
        .map(|(_, _, url)| *url)
        .unwrap_or(SEARCH_ENGINES[0].2)
}

/// Dossier de données de l'application.
pub fn data_dir() -> PathBuf {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default();
    home.join("Library/Application Support/Nimaigai")
}

fn state_path() -> PathBuf {
    data_dir().join("state.json")
}

pub fn load() -> State {
    match fs::read(state_path()) {
        Ok(bytes) => match serde_json::from_slice::<State>(&bytes) {
            Ok(state) => state.repair(),
            Err(err) => {
                eprintln!("[nimaigai] état illisible, valeurs par défaut : {err}");
                State::default()
            }
        },
        Err(_) => State::default(),
    }
}

/// Écriture atomique : fichier temporaire puis renommage.
pub fn save(state: &State) -> io::Result<()> {
    let dir = data_dir();
    fs::create_dir_all(&dir)?;
    let tmp = dir.join("state.json.tmp");
    let json = serde_json::to_vec_pretty(state).map_err(io::Error::other)?;
    fs::write(&tmp, json)?;
    fs::rename(tmp, state_path())
}

/// Transforme une saisie de la barre de commande en URL : adresse si ça y ressemble,
/// sinon recherche avec le moteur configuré.
pub fn resolve_input(input: &str, search_url: &str) -> Option<String> {
    let text = input.trim();
    if text.is_empty() {
        return None;
    }
    let lower = text.to_ascii_lowercase();
    let has_scheme = ["http://", "https://", "file://", "about:", "view-source:"]
        .iter()
        .any(|p| lower.starts_with(p));
    if has_scheme {
        return Some(text.to_string());
    }
    let looks_like_host = !text.contains(char::is_whitespace)
        && (lower.starts_with("localhost")
            || lower
                .split(['/', ':', '?', '#'])
                .next()
                .is_some_and(|host| {
                    host.contains('.') && !host.starts_with('.') && !host.ends_with('.')
                }));
    if looks_like_host {
        return Some(format!("https://{text}"));
    }
    Some(search_url.replace("%s", &percent_encode(text)))
}

fn percent_encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len() * 3);
    for b in text.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// Monogramme et couleur d'un site, pour les favoris (DA §10 : repli sans favicon).
pub fn monogram_for(url: &str) -> (String, String) {
    let host = url
        .split("://")
        .nth(1)
        .unwrap_or(url)
        .split(['/', ':', '?', '#'])
        .next()
        .unwrap_or("")
        .trim_start_matches("www.");
    let label = host.split('.').find(|p| p.len() > 1).unwrap_or(host);
    let mut chars = label.chars();
    let mono: String = match (chars.next(), chars.next()) {
        (Some(a), Some(b)) => format!("{}{}", a.to_uppercase(), b),
        (Some(a), None) => a.to_uppercase().to_string(),
        _ => "?".into(),
    };
    let hash = host
        .bytes()
        .fold(0u32, |h, b| h.wrapping_mul(31).wrapping_add(u32::from(b)));
    let hue = hash % 360;
    (mono, format!("hsl({hue} 42% 42%)"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const DDG: &str = "https://duckduckgo.com/?q=%s";

    #[test]
    fn urls_et_recherches() {
        assert_eq!(
            resolve_input("lichess.org", DDG).unwrap(),
            "https://lichess.org"
        );
        assert_eq!(
            resolve_input("https://a.b/c", DDG).unwrap(),
            "https://a.b/c"
        );
        assert_eq!(
            resolve_input("localhost:3000", DDG).unwrap(),
            "https://localhost:3000"
        );
        assert_eq!(
            resolve_input("rust été", DDG).unwrap(),
            "https://duckduckgo.com/?q=rust+%C3%A9t%C3%A9"
        );
        assert_eq!(
            resolve_input("a.", DDG).unwrap(),
            "https://duckduckgo.com/?q=a."
        );
        assert!(resolve_input("   ", DDG).is_none());
    }

    #[test]
    fn theme_borne() {
        let t = SpaceTheme {
            points: vec![HueSat::new(400, 200); 5],
            mode: Mode::Auto,
            style: FrameStyle::Grain,
            amount: 250,
        }
        .sanitized();
        assert_eq!(t.points.len(), 3);
        assert_eq!(t.points[0], HueSat::new(40, 100));
        assert_eq!(t.amount, 100);
    }

    #[test]
    fn aller_retour_json() {
        let s = State::default();
        let json = serde_json::to_string(&s).unwrap();
        let back: State = serde_json::from_str(&json).unwrap();
        assert_eq!(s, back.repair());
    }

    #[test]
    fn etat_par_defaut_sans_exemples() {
        let s = State::default();
        assert_eq!(s.spaces.len(), 1);
        assert!(s.favorites.is_empty());
        assert!(s.spaces[0].folders.is_empty());
    }

    #[test]
    fn migration_retire_les_exemples() {
        let v1 = r##"{"version":1,"active_space":"etudes","next_id":120,
          "favorites":[{"title":"GitHub","url":"https://github.com/","mono":"GH","color":"#24292F"},
                       {"title":"Perso","url":"https://exemple.fr/","mono":"Ex","color":"#000"}],
          "settings":{"density":"confort","radius":"doux","translucent":false,"highlight_folders":true,
                      "show_folder_counts":true,"sidebar_hidden":false,"private_color":"#9A8CFF",
                      "search_url":"https://duckduckgo.com/?q=%s","tor_warning_seen":false},
          "spaces":[
            {"id":"perso","name":"Perso","icon":"home","theme":{"points":[{"h":22,"s":78}],"mode":"clair","style":"papier","amount":50},
             "folders":[{"id":1,"name":"Échecs","color":"green","open":false,"sites":[]}],"tabs":[],"active_tab":null},
            {"id":"etudes","name":"Études","icon":"book","theme":{"points":[{"h":230,"s":72}],"mode":"clair","style":"grain","amount":45},
             "folders":[{"id":5,"name":"Cours — Réseaux","color":"amber","open":true,"sites":[]}],
             "tabs":[{"id":110,"title":"YT","url":"https://www.youtube.com/","last_active":1}],"active_tab":110}]}"##;
        let s: State = serde_json::from_str(v1).unwrap();
        let s = s.repair();
        assert_eq!(s.version, STATE_VERSION);
        assert_eq!(s.favorites.len(), 1, "seul le favori personnel reste");
        assert_eq!(s.spaces.len(), 1);
        assert!(s.spaces[0].folders.is_empty());
        assert_eq!(s.spaces[0].tabs.len(), 1, "l'onglet ouvert est conservé");
        assert_eq!(s.active_space, "perso");
        assert!(s.settings.blocker_enabled);
    }

    #[test]
    fn reparation_des_ids() {
        let s = State {
            next_id: 0,
            active_space: "inconnu".into(),
            ..Default::default()
        }
        .repair();
        assert!(s.next_id >= 100);
        assert_eq!(s.active_space, "perso");
    }

    #[test]
    fn archive_sans_doublons() {
        let mut s = State::default();
        let t = Tab {
            id: 1,
            title: "A".into(),
            url: "https://a.org/".into(),
            last_active: 0,
        };
        s.archive_tab(&t, "perso", 10);
        s.archive_tab(&t, "perso", 20);
        assert_eq!(s.archived.len(), 1);
        assert_eq!(s.archived[0].archived_at, 20);
    }

    #[test]
    fn monogrammes() {
        assert_eq!(monogram_for("https://www.github.com/x").0, "Gi");
        assert_eq!(monogram_for("https://x.org").0, "Or");
    }
}
