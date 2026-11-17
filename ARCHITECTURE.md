# Nimaigai — architecture technique

Navigateur macOS en **Rust**, moteur **Chromium** via CEF (Chromium Embedded Framework, 156).
Direction artistique : [design/DA.md](design/DA.md).

## Compiler et lancer

```bash
cargo run --bin bundle            # construit target/bundle/nimaigai.app (développement)
cargo run --bin bundle -- --release
open target/bundle/nimaigai.app
```

Prérequis : Rust, `cmake`, `ninja`. La première compilation télécharge Chromium (~300 Mo).

Contrôles qualité : `cargo test --lib`, `cargo clippy --all-targets`, `cargo fmt --check`.

Diagnostic réseau : `NIMAIGAI_NETLOG=/chemin/netlog.json` enregistre toutes les requêtes de Chromium.

Tests de l'interface (compilation de développement uniquement) :
`NIMAIGAI_TEST_MSG='[{"t":"page.open","page":"settings"}]'` rejoue des actions au démarrage ;
`NIMAIGAI_TEST_PRIVATE_URL=https://check.torproject.org/api/ip` ouvre une page privée via Tor.

Guide d'utilisation : [GUIDE.md](GUIDE.md) (le même contenu que le tutoriel intégré).

## Pourquoi CEF plutôt qu'un fork de Chromium

| | Fork Chromium (façon Brave) | Rust + CEF (choix retenu) |
|---|---|---|
| Langage | C++ | Rust (hôte) + Chromium précompilé |
| Compilation | 4–8 h, ~100 Go de disque | quelques minutes |
| Télémétrie Google | à retirer patch par patch | ni UMA, ni Sync, ni clés Google ; le reste est coupé (voir plus bas) |
| Mises à jour Chromium | rebase lourd des patchs | montée de version du crate `cef` |

## Découpage

```
src/
├─ main.rs            processus principal : initialisation CEF, boucle
├─ bin/nimaigai_helper.rs  processus auxiliaires (rendu, GPU, réseau), sandbox activé
├─ bin/bundle.rs      fabrique le .app (exécutable, 5 auxiliaires, framework, interface)
├─ app.rs             App CEF : interrupteurs, démarrage, script anti-empreinte au rendu
├─ ui.rs              fenêtre, superpositions, onglets, espaces, session privée, raccourcis
├─ handlers.rs        gestionnaires CEF (affichage, chargement, clavier, téléchargements…)
├─ state.rs           modèle persistant (espaces, thèmes, dossiers, favoris, archive,
│                      téléchargements, tableaux) + migration des anciennes versions
├─ privacy.rs         interrupteurs Chromium, préférences, proxy Tor, script anti-empreinte
├─ blocker.rs         bloqueur de pisteurs (adblock-rust, EasyList + EasyPrivacy)
├─ tor.rs             client Tor arti + proxy SOCKS5 local
└─ mac.rs             NSApplication pour Chromium, coins arrondis des vues web
resources/mac/ui/     interface : app.html, navigateur.css (DA), ui.css, textures/, et
                      app.js (base, barre latérale, barre de commande, roue chromatique),
                      menu.js (menus contextuels, renommage), pages.js (Paramètres,
                      Bibliothèque, tutoriel), board.js (tableau créatif), main.js (démarrage)
```

### Disposition de la fenêtre

- Vue **chrome** (`app.html?view=chrome`) : remplit la fenêtre, dessine le cadre, les textures,
  la barre latérale et la page d'accueil. `navigateur.css` est utilisé tel quel.
- Superposition **contenu** : placée exactement sur la zone de contenu de la DA, un navigateur
  par onglet (un seul visible), coins arrondis par macOS.
- Superposition **popup** : barre de commande (⌘ T, ⌘ L) et sélecteur de thème (⌘ ⇧ K).

L'interface envoie ses intentions à Rust par `console.log` (accepté seulement depuis les vues
de l'interface) ; Rust renvoie l'état complet. Les titres et adresses venant des pages ne passent
jamais par `innerHTML`. Les pages web ne peuvent pas ouvrir les fichiers de l'interface.

## Vie privée (vérifiée au journal réseau)

- **Télémétrie et appels de fond** : mises à jour de composants redirigées vers une adresse
  morte et domaines `update.googleapis.com` / `gvt1.com` non résolus ; moteur de recherche interne
  sur DuckDuckGo (sinon Chromium interroge `www.google.com` pour le « Mode IA ») ; Privacy Sandbox,
  traduction, préchargements, prédiction réseau, rapports de plantage coupés. Au démarrage sans
  onglet, plus aucune requête vers Google.
- **Pisteurs** : EasyList + EasyPrivacy chargées avant la première page, mises à jour tous les 4 jours.
- **Cookies tiers** bloqués. En-tête **Global Privacy Control** (`Sec-GPC: 1`) sur chaque requête.
- **Empreinte** : bruit aléatoire par site et par session sur canvas, WebGL et audio ; carte
  graphique générique ; `hardwareConcurrency`/`deviceMemory` uniformisés ; API batterie et
  polices locales retirées. Limite : les Web Workers ne sont pas couverts.
- **WebRTC** n'expose pas les adresses IP locales.

## Session privée avec Tor

- Contexte Chromium séparé, **en mémoire uniquement**.
- Client Tor `arti` (Tor Project) intégré, proxy SOCKS5 sur `127.0.0.1` ; DNS résolu dans Tor ;
  adresses `.onion` acceptées ; WebRTC ne peut pas sortir hors du proxy.
- **Aucune page privée ne se charge tant que le proxy n'est pas posé et relu** sur le contexte.
- Avertissement à la première ouverture. ⌘ ⇧ L : nouveau circuit. ⌘ ⇧ W : tout effacer.

**Limite** : Tor masque l'adresse IP, mais Chromium + Tor protège moins contre l'empreinte que
Tor Browser (même limite que les fenêtres Tor de Brave). Pour un anonymat critique, Tor Browser
reste la référence.

## Choix et limites actuels

- Style **Alloy** de CEF (nécessaire pour superposer des pages) : pas encore d'extensions
  Chrome, ni de demandes d'autorisation (caméra, micro, notifications : refusées par défaut).
- Pas encore faits : favicons réels (monogrammes à la place), cadre translucide, couleur
  automatique d'après le site, captures de pages dans les tableaux, glisser-déposer des onglets.
- Contournement d'un bug du crate `cef` : une `CefString` vide est transmise comme pointeur nul,
  et Chromium refuse alors `set_preference` sans message (voir `privacy::set_preference_checked`).
