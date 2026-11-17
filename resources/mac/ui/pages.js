/* Pages internes : Paramètres, Bibliothèque, tutoriel (le Tableau créatif est dans board.js). */
'use strict';

function pageHeader(title, subtitle, actions) {
  return h('header', { class: 'page-head' },
    h('button', { class: 'btn btn-outline page-back', title: 'Retour (Échap)', onclick: () => send({ t: 'page.close' }) }, icon(ICON.back, 15, 2), 'Retour'),
    h('div', { style: { flex: '1', minWidth: '0' } },
      h('h1', { class: 'page-title', text: title }),
      subtitle && h('p', { class: 'page-sub', text: subtitle })),
    actions || null);
}

function card(title, ...rows) {
  return h('section', { class: 'card settings-card' }, title && h('h2', { class: 'card-title', text: title }), ...rows);
}

function row(label, desc, control) {
  return h('div', { class: 'settings-row' },
    h('div', { style: { flex: '1', minWidth: '0' } },
      h('div', { class: 'row-label', text: label }),
      desc && h('div', { class: 'row-desc', text: desc })),
    control);
}

const set = (patch) => send({ t: 'settings.set', patch });

// — Paramètres —

const SETTINGS_SECTIONS = [
  ['appearance', 'Apparence'], ['spaces', 'Espaces'], ['search', 'Recherche'], ['privacy', 'Vie privée'],
  ['private', 'Session privée'], ['tabs', 'Onglets'], ['shortcuts', 'Raccourcis'], ['about', 'À propos'],
];

function renderSettings(root, page) {
  const st = S.state.settings;
  const section = page.section || 'appearance';
  const go = (key) => send({ t: 'page.open', page: 'settings', section: key });
  const nav = h('nav', { class: 'settings-nav' }, SETTINGS_SECTIONS.map(([key, label]) =>
    h('button', { class: 'settings-nav-item', 'aria-current': String(key === section), text: label, onclick: () => go(key) })));
  let body;
  switch (section) {
    case 'spaces': body = settingsSpaces(); break;
    case 'search': body = settingsSearch(st); break;
    case 'privacy': body = settingsPrivacy(st); break;
    case 'private': body = settingsPrivate(st); break;
    case 'tabs': body = settingsTabs(st); break;
    case 'shortcuts': body = settingsShortcuts(st); break;
    case 'about': body = settingsAbout(); break;
    default: body = settingsAppearance(st);
  }
  root.replaceChildren(
    pageHeader('Paramètres', 'Tout est réglable, rien n’est obligatoire.'),
    h('div', { class: 'settings-layout' }, nav, h('div', { class: 'settings-body' }, body)));
}

function settingsAppearance(st) {
  return [
    card('Formes et densité',
      row('Densité', 'Hauteur des lignes de la barre latérale et de la barre de commande.', segmented('Densité', [['confort', 'Confortable'], ['compact', 'Compacte']], st.density, (v) => set({ density: v }))),
      row('Arrondis', 'Rayon des angles du cadre, des cartes et des boutons.', segmented('Arrondis', [['droit', 'Droits'], ['doux', 'Doux'], ['rond', 'Ronds']], st.radius, (v) => set({ radius: v })))),
    card('Barre latérale',
      toggle('Masquer la barre latérale', 'Elle réapparaît en approchant la souris du bord gauche (⌘ S).', st.sidebar_hidden, (v) => set({ sidebarHidden: v })),
      toggle('Surligner les dossiers', 'Fond coloré pour chaque dossier, comme les étiquettes du Finder.', st.highlight_folders, (v) => set({ highlightFolders: v })),
      toggle('Compteurs de dossiers', 'Nombre de sites affiché à droite de chaque dossier.', st.show_folder_counts, (v) => set({ showFolderCounts: v }))),
    card('Thème de l’espace actif',
      row(`Espace « ${activeSpace().name} »`, 'Couleurs (roue chromatique, 1 à 3 points), mode clair/sombre, texture du cadre.', h('button', { class: 'btn btn-outline', text: 'Modifier le thème (⌘ ⇧ K)', onclick: () => send({ t: 'theme.toggle' }) }))),
  ];
}

function settingsSpaces() {
  const rows = S.state.spaces.map((sp, i) => h('div', { class: 'list-row' },
    h('span', { class: 'list-icon', style: { background: hslHex(sp.theme.points[0].h, Math.round(sp.theme.points[0].s * 0.9 + 4), 54), color: '#fff' } }, icon(SPACE_ICONS[sp.icon] || ICON.globe, 15, 2)),
    h('div', { style: { flex: '1', minWidth: '0' } },
      h('div', { class: 'row-label', text: sp.name }),
      h('div', { class: 'row-desc', text: `⌘ ${i + 1} · ${sp.folders.length} dossier(s) · ${sp.tabs.length} onglet(s)` })),
    h('button', { class: 'btn btn-outline', text: 'Renommer', onclick: () => promptText("Nom de l'espace", sp.name, (name) => send({ t: 'space.rename', id: sp.id, name })) }),
    h('button', { class: 'btn btn-outline', text: 'Thème', onclick: () => { send({ t: 'space.switch', id: sp.id }); send({ t: 'theme.toggle' }); } }),
    S.state.spaces.length > 1 && h('button', { class: 'btn btn-danger', text: 'Supprimer', onclick: () => confirmThen(`Supprimer l'espace « ${sp.name} » ? Ses onglets iront dans l'archive.`, () => send({ t: 'space.delete', id: sp.id })) })));
  return [
    card('Espaces', h('p', { class: 'row-desc', text: 'Chaque espace a ses dossiers, ses onglets et son thème. Les favoris sont communs. Clic droit sur un bouton d’espace (en bas de la barre latérale) pour le modifier.' }), ...rows,
      h('div', { style: { display: 'flex', justifyContent: 'flex-end' } }, h('button', { class: 'btn btn-primary', text: 'Nouvel espace', onclick: () => send({ t: 'space.new' }) }))),
  ];
}

function settingsSearch(st) {
  return [
    card('Moteur de recherche',
      h('p', { class: 'row-desc', text: 'Utilisé quand la barre de commande ne reçoit pas une adresse.' }),
      h('div', { class: 'choice-list' }, S.engines.map((e) => h('button', { class: 'choice', 'aria-pressed': String(st.search_engine === e.key), onclick: () => set({ searchEngine: e.key }) },
        h('span', { class: 'radio', 'aria-hidden': 'true' }), h('span', { text: e.name }),
        e.key === 'google' && h('span', { class: 'row-desc', style: { marginLeft: 'auto' }, text: 'moins respectueux de la vie privée' }))))),
  ];
}

function settingsPrivacy(st) {
  const f = S.filters || {};
  const updated = f.updated ? `${dayLabel(f.updated)} à ${timeLabel(f.updated)}` : 'jamais';
  const allow = st.blocker_allowlist;
  return [
    card('Bloqueur de pisteurs',
      toggle('Bloquer les pisteurs et publicités', 'Listes EasyList et EasyPrivacy, appliquées à chaque requête avant son envoi.', st.blocker_enabled, (v) => set({ blockerEnabled: v })),
      row('Listes de filtres', f.updating ? 'Mise à jour en cours…' : `${f.loaded ? 'Chargées' : 'Pas encore chargées'} · mises à jour : ${updated} (automatique tous les 4 jours)`,
        h('button', { class: 'btn btn-outline', text: 'Mettre à jour', disabled: !!f.updating, onclick: () => send({ t: 'filters.update' }) })),
      h('div', { class: 'row-label', style: { marginTop: '6px' }, text: 'Sites où le bloqueur est désactivé' }),
      allow.length
        ? h('div', { class: 'chips' }, allow.map((host) => h('span', { class: 'chip' }, host,
            h('button', { class: 'chip-x', 'aria-label': `Réactiver sur ${host}`, title: 'Réactiver le bloqueur sur ce site', onclick: () => removeAllowed(host) }, icon(ICON.close, 11, 2.4)))))
        : h('p', { class: 'row-desc', text: 'Aucun. Cliquez sur le bouclier dans le champ d’adresse pour désactiver le bloqueur sur un site.' })),
    card('Protection',
      toggle('Protection contre l’empreinte', 'Bruit aléatoire par site sur canvas, WebGL et audio ; matériel uniformisé. S’applique aux nouvelles pages.', st.fingerprint_protection, (v) => set({ fingerprint: v })),
      toggle('Global Privacy Control', 'Demande aux sites de ne pas vendre ni partager vos données (en-tête Sec-GPC).', st.gpc, (v) => set({ gpc: v })),
      row('Cookies tiers', 'Toujours bloqués.', h('span', { class: 'pill', text: 'Bloqués' })),
      row('Télémétrie', 'Aucune donnée d’usage envoyée ; les appels de fond de Chromium sont coupés.', h('span', { class: 'pill', text: 'Désactivée' }))),
    card('Effacer des données',
      row('Cookies', 'Vous serez déconnecté de tous les sites.', h('button', { class: 'btn btn-outline', text: 'Effacer', onclick: () => confirmThen('Effacer tous les cookies ? Vous serez déconnecté des sites.', () => send({ t: 'data.clear', what: 'cookies' }), 'Effacer') })),
      row('Cache', 'Fichiers temporaires des sites.', h('button', { class: 'btn btn-outline', text: 'Vider', onclick: () => send({ t: 'data.clear', what: 'cache' }) })),
      row('Archive des onglets', `${S.state.archived.length} onglet(s) archivé(s).`, h('button', { class: 'btn btn-outline', text: 'Vider', onclick: () => confirmThen("Vider l'archive des onglets ?", () => send({ t: 'data.clear', what: 'archive' }), 'Vider') })),
      row('Tout effacer', 'Cookies, cache, identifiants HTTP, archive et historique des téléchargements.', h('button', { class: 'btn btn-danger btn-outline', text: 'Tout effacer', onclick: () => confirmThen('Tout effacer ? Cookies, cache, archive et historique des téléchargements seront supprimés.', () => send({ t: 'data.clear', what: 'all' }), 'Tout effacer') }))),
  ];
}

function removeAllowed(host) {
  // Le bouclier bascule l'état du site courant ; ici on retire un site précis de la liste.
  const list = S.state.settings.blocker_allowlist.filter((h2) => h2 !== host);
  send({ t: 'settings.set', patch: { blockerAllowlist: list } });
}

function settingsPrivate(st) {
  const [state, text] = torLine();
  return [
    card('Session privée',
      h('p', { class: 'row-desc', text: 'Fenêtre toujours sombre, en mémoire uniquement : rien n’est écrit sur le disque. Tout le trafic passe par le réseau Tor (adresse IP masquée), ce qui est nettement plus lent.' }),
      row('Couleur de la session', null, h('div', { style: { display: 'flex', gap: '10px' } }, PRIVATE_COLORS.map(([hex, name]) =>
        h('button', { class: 'swatch', title: name, 'aria-label': name, 'aria-pressed': String(st.private_color === hex), style: { background: hex }, onclick: () => set({ privateColor: hex }) })))),
      row('Réseau Tor', text, h('span', { class: 'status-dot ' + (state === 'ready' ? '' : state) })),
      row('Nouveau circuit', 'Change de relais Tor (⌘ ⇧ L).', h('button', { class: 'btn btn-outline', text: 'Nouveau circuit', disabled: state !== 'ready', onclick: () => send({ t: 'tor.newcircuit' }) })),
      row('Avertissement de lenteur', 'Afficher de nouveau l’explication à l’ouverture d’une session privée.', h('button', { class: 'btn btn-outline', text: 'Réafficher', disabled: !st.tor_warning_seen, onclick: () => set({ torWarningSeen: false }) })),
      row('Ouvrir une session privée', '⌘ ⇧ N', h('button', { class: 'btn btn-primary', text: 'Ouvrir', onclick: () => send({ t: 'action', name: 'private' }) }))),
    card('Limite à connaître',
      h('p', { class: 'row-desc', text: 'Tor masque votre adresse IP, mais Chromium avec Tor protège moins contre l’empreinte du navigateur que Tor Browser. Pour un anonymat critique, Tor Browser reste la référence.' })),
  ];
}

function settingsTabs(st) {
  return [
    card('Onglets',
      toggle('Archivage automatique', 'Les onglets inactifs depuis 12 h quittent « Aujourd’hui » pour l’archive (Bibliothèque).', st.auto_archive, (v) => set({ autoArchive: v })),
      row('Archive', `${S.state.archived.length} onglet(s)`, h('button', { class: 'btn btn-outline', text: 'Ouvrir l’archive', onclick: () => send({ t: 'page.open', page: 'library', tab: 'archive' }) }))),
  ];
}

const SHORTCUTS = [
  ['Barre de commande / nouvel onglet', null], ['Modifier l’adresse', '⌘ L'], ['Nouvel onglet vide', '⌘ N'], ['Fermer l’onglet', '⌘ W'],
  ['Rouvrir le dernier onglet fermé', '⌘ ⇧ T'], ['Précédent / suivant', '⌘ [ · ⌘ ]'], ['Actualiser', '⌘ R'], ['Ajouter aux favoris', '⌘ D'],
  ['Nouveau dossier', '⌘ ⇧ D'], ['Masquer la barre latérale', '⌘ S'], ['Changer d’espace', '⌘ 1 … 9'], ['Thème de l’espace', '⌘ ⇧ K'],
  ['Paramètres', '⌘ ,'], ['Téléchargements', '⌘ ⇧ J'], ['Archive (Bibliothèque)', '⌘ Y'], ['Nouveau tableau créatif', '⌘ ⇧ E'],
  ['Diviser l’écran', '⌃ ⇧ ='], ['Zoom', '⌘ + · ⌘ − · ⌘ 0'], ['Copier l’URL', '⌘ ⇧ C'], ['Nouvelle session privée', '⌘ ⇧ N'],
  ['Nouveau circuit Tor', '⌘ ⇧ L'], ['Tout effacer et quitter la session privée', '⌘ ⇧ W'], ['Outils de développement', '⌘ ⇧ I'],
];

function settingsShortcuts(st) {
  return [
    card('Barre de commande',
      row('Raccourci', 'Ouvre la barre de commande (et un nouvel onglet).', segmented('Raccourci', [['T', '⌘ T'], ['K', '⌘ K']], st.command_key, (v) => set({ commandKey: v })))),
    card('Tous les raccourcis', h('div', { class: 'shortcut-grid' }, SHORTCUTS.map(([label, keys]) =>
      h('div', { class: 'shortcut' }, h('span', { text: label }), h('span', { class: 'kbd', text: keys || cmdKey() }))))),
  ];
}

function settingsAbout() {
  return [
    card('Nimaigai',
      row('Version', `${S.about.version} · moteur ${S.about.engine}`, null),
      row('Tutoriel', 'Le tour guidé du navigateur, à revoir quand vous voulez.', h('button', { class: 'btn btn-primary', text: 'Lancer le tutoriel', onclick: () => send({ t: 'page.open', page: 'tutorial' }) })),
      row('Données', 'Rangées dans ~/Library/Application Support/Nimaigai (état, profil, listes de filtres, état de Tor).', null),
      row('Logiciels libres', 'Chromium Embedded Framework, cef-rs, adblock-rust (Brave), Arti (Tor Project), EasyList/EasyPrivacy.', null)),
  ];
}

// — Bibliothèque (DA §12.5) —

const LIBRARY_TABS = [['downloads', 'Téléchargements'], ['archive', 'Archive'], ['boards', 'Tableaux'], ['notes', 'Notes'], ['media', 'Médias']];
let libraryQuery = '';

function renderLibrary(root, page) {
  const tab = page.tab || 'downloads';
  const search = h('input', { class: 'library-search', type: 'search', placeholder: 'Filtrer…', value: libraryQuery, oninput: (e) => { libraryQuery = e.target.value; renderLibrary(root, page); const s2 = root.querySelector('.library-search'); s2.focus(); s2.setSelectionRange(s2.value.length, s2.value.length); } });
  const tabs = h('div', { class: 'segmented library-tabs', role: 'tablist' }, LIBRARY_TABS.map(([key, label]) =>
    h('button', { role: 'tab', 'aria-pressed': String(key === tab), text: label, onclick: () => { libraryQuery = ''; send({ t: 'page.open', page: 'library', tab: key }); } })));
  let body;
  switch (tab) {
    case 'archive': body = libraryArchive(); break;
    case 'boards': body = libraryBoards(); break;
    case 'notes': body = libraryNotes(); break;
    case 'media': body = libraryMedia(); break;
    default: body = libraryDownloads();
  }
  root.replaceChildren(
    pageHeader('Bibliothèque', null, h('div', { style: { display: 'flex', gap: '8px', alignItems: 'center' } }, search)),
    tabs,
    h('div', { class: 'library-body' }, body));
}

const matchQuery = (...fields) => !libraryQuery || fields.some((f) => (f || '').toLowerCase().includes(libraryQuery.toLowerCase()));

function emptyState(title, text) {
  return h('div', { class: 'empty-state' }, h('div', { class: 'empty-title', text: title }), h('p', { class: 'row-desc', text }));
}

function fileBadge(name) {
  const ext = (name.split('.').pop() || '').toLowerCase();
  const cls = { pdf: 'file-pdf', jar: 'file-jar', png: 'file-png', jpg: 'file-png', jpeg: 'file-png', gif: 'file-png', webp: 'file-png', zip: 'file-zip', gz: 'file-zip', mp4: 'file-mp4', mov: 'file-mp4', dmg: 'file-dmg' }[ext] || 'file-dmg';
  return h('span', { class: 'file-badge ' + cls, text: (ext || '?').slice(0, 4).toUpperCase() });
}

function libraryDownloads() {
  const all = [...S.private.downloads.map((d) => Object.assign({ priv: true }, d)), ...S.state.downloads].filter((d) => matchQuery(d.name, d.url));
  if (!all.length) return emptyState('Aucun téléchargement', 'Les fichiers téléchargés vont dans votre dossier Téléchargements et apparaissent ici.');
  const running = all.filter((d) => d.status === 'in_progress');
  const done = all.filter((d) => d.status !== 'in_progress');
  const item = (d) => {
    const pct = d.total > 0 ? Math.min(100, Math.round(d.received / d.total * 100)) : null;
    const status = { in_progress: pct != null ? `${pct} % · ${sizeLabel(d.received)} sur ${sizeLabel(d.total)}` : sizeLabel(d.received), complete: sizeLabel(d.total || d.received) || 'Terminé', canceled: 'Annulé', interrupted: 'Interrompu' }[d.status] || d.status;
    return h('div', { class: 'list-row' },
      fileBadge(d.name || ''),
      h('div', { style: { flex: '1', minWidth: '0' } },
        h('div', { class: 'row-label ellipsis', text: d.name || 'Fichier' }),
        h('div', { class: 'row-desc ellipsis', text: `${status} · ${hostOf(d.url)}${d.priv ? ' · session privée' : ''}` }),
        d.status === 'in_progress' && h('div', { class: 'progress' }, h('span', { style: { width: (pct || 5) + '%' } }))),
      d.status === 'in_progress'
        ? h('button', { class: 'btn btn-outline', text: 'Annuler', onclick: () => send({ t: 'download.cancel', id: d.id }) })
        : [
            d.status === 'complete' && h('button', { class: 'btn btn-outline', text: 'Ouvrir', onclick: () => send({ t: 'download.open', id: d.id }) }),
            d.status === 'complete' && iconBtn('Afficher dans le Finder', ICON.finder, () => send({ t: 'download.reveal', id: d.id })),
            iconBtn('Retirer de la liste', ICON.close, () => send({ t: 'download.remove', id: d.id })),
          ]);
  };
  return [
    running.length ? card('En cours', ...running.map(item)) : null,
    ...groupBy(done, (d) => dayLabel(d.started)).map((g) => card(g.key, ...g.items.map(item))),
    done.length ? h('div', { style: { display: 'flex', justifyContent: 'flex-end' } }, h('button', { class: 'btn btn-outline', text: 'Effacer l’historique', onclick: () => send({ t: 'downloads.clear' }) })) : null,
  ];
}

function libraryArchive() {
  const list = S.state.archived.filter((a) => matchQuery(a.title, a.url));
  if (!list.length) return emptyState('Archive vide', 'Les onglets fermés et ceux inactifs depuis 12 h arrivent ici. Vous pouvez les restaurer à tout moment.');
  const spaceName = (id) => (S.state.spaces.find((s) => s.id === id) || { name: '' }).name;
  return groupBy(list, (a) => dayLabel(a.archived_at)).map((g) => card(g.key, ...g.items.map((a) => h('div', { class: 'list-row' },
    monogram(monoFor(a.url)),
    h('div', { style: { flex: '1', minWidth: '0' } },
      h('div', { class: 'row-label ellipsis', text: a.title || prettyUrl(a.url) }),
      h('div', { class: 'row-desc ellipsis', text: `${prettyUrl(a.url)} · ${timeLabel(a.archived_at)}${spaceName(a.space) ? ' · ' + spaceName(a.space) : ''}` })),
    h('button', { class: 'btn btn-outline', text: 'Restaurer', onclick: () => send({ t: 'archive.restore', id: a.id }) }),
    iconBtn('Supprimer de l’archive', ICON.close, () => send({ t: 'archive.delete', id: a.id }))))));
}

function libraryBoards() {
  const boards = S.state.boards.filter((b) => matchQuery(b.name));
  const tiles = boards.map((b) => h('div', { class: 'tile board-tile', role: 'button', tabindex: '0', onclick: () => send({ t: 'page.open', page: 'board', id: b.id }), onkeydown: (e) => { if (e.key === 'Enter') send({ t: 'page.open', page: 'board', id: b.id }); } },
    h('div', { class: 'board-thumb easel-canvas' }, b.items.slice(0, 6).map((it, i) => h('span', { class: 'thumb-item thumb-' + it.kind, style: { left: (10 + (i % 3) * 30) + '%', top: (14 + Math.floor(i / 3) * 40) + '%' } }))),
    h('div', { class: 'board-meta' },
      h('div', { style: { flex: '1', minWidth: '0' } }, h('div', { class: 'row-label ellipsis', text: b.name }), h('div', { class: 'row-desc', text: `${b.items.length} élément(s) · créé ${dayLabel(b.created).toLowerCase()}` })),
      iconBtn('Renommer', ICON.edit, (e) => { e.stopPropagation(); promptText('Nom du tableau', b.name, (name) => send({ t: 'board.rename', id: b.id, name })); }),
      iconBtn('Supprimer', ICON.trash, (e) => { e.stopPropagation(); confirmThen(`Supprimer le tableau « ${b.name} » ?`, () => send({ t: 'board.delete', id: b.id })); }))));
  tiles.unshift(h('button', { class: 'tile board-tile board-new', onclick: () => send({ t: 'board.new' }) }, icon(ICON.plus, 22, 2), h('span', { text: 'Nouveau tableau (⌘ ⇧ E)' })));
  return h('div', { class: 'board-grid' }, tiles);
}

function boardItems(kinds) {
  const out = [];
  for (const b of S.state.boards) for (const it of b.items) if (kinds.includes(it.kind)) out.push({ board: b, it });
  return out;
}

function libraryNotes() {
  const notes = boardItems(['note', 'text']).filter(({ it, board }) => it.text && matchQuery(it.text, board.name));
  if (!notes.length) return emptyState('Aucune note', 'Les notes et textes écrits dans vos tableaux créatifs sont rassemblés ici.');
  return h('div', { class: 'notes-grid' }, notes.map(({ board, it }) => h('div', { class: 'easel-note ' + (it.color === 'pink' ? 'pink' : 'yellow'), role: 'button', tabindex: '0', style: { transform: 'none', cursor: 'pointer' }, title: `Ouvrir « ${board.name} »`, onclick: () => send({ t: 'page.open', page: 'board', id: board.id }) },
    h('div', { class: 'note-text', text: it.text }), h('div', { class: 'note-board', text: board.name }))));
}

function libraryMedia() {
  const media = boardItems(['image']).filter(({ board }) => matchQuery(board.name));
  if (!media.length) return emptyState('Aucun média', 'Les images ajoutées à vos tableaux créatifs apparaissent ici.');
  return h('div', { class: 'media-grid' }, media.map(({ board, it }) => h('button', { class: 'media-tile', title: `Ouvrir « ${board.name} »`, onclick: () => send({ t: 'page.open', page: 'board', id: board.id }) }, h('img', { src: it.src, alt: it.text || 'Image', loading: 'lazy' }))));
}

// — Tutoriel —

const TUTORIAL = [
  { title: 'Bienvenue dans Nimaigai', target: null, text: [
    'Un navigateur où le web prend toute la place : pas de barre d’onglets, seulement une barre latérale et un cadre fin.',
    'Une seule porte d’entrée, la barre de commande. Et la couleur pour se repérer : chaque espace a la sienne.',
    'Ce tour prend une minute. Vous pourrez le relancer depuis Paramètres › À propos.' ] },
  { title: 'La barre de commande', target: 'url', text: [
    () => `${cmdKey()} ouvre la barre de commande : tapez une adresse ou une recherche, un onglet ouvert, ou une action (« thème », « favoris », « privée »…).`,
    '⌘ L ou un clic sur le champ d’adresse permet de modifier l’adresse de la page actuelle.',
    '↑ ↓ pour choisir, ↵ pour ouvrir, Échap pour fermer.' ] },
  { title: 'Favoris et dossiers', target: 'favorites', text: [
    'Les favoris sont les tuiles du haut : ⌘ D (ou la tuile +) ajoute la page actuelle. Clic droit pour renommer, déplacer ou retirer.',
    '« + Dossier » (⌘ ⇧ D) crée un dossier. Clic droit sur un onglet › Épingler dans un dossier pour y ranger un site. Clic droit sur un dossier pour le renommer ou changer sa couleur.' ] },
  { title: 'Aujourd’hui : vos onglets', target: 'list', text: [
    'Les onglets du jour sont listés ici. ⌘ W ferme l’onglet, ⌘ ⇧ T le rouvre.',
    'Après 12 h sans usage, un onglet part dans l’archive (Bibliothèque) : rien ne se perd, la liste reste courte.',
    'Clic droit sur un onglet : favoris, dossier, écran partagé (⌃ ⇧ =), dupliquer, copier l’adresse.' ] },
  { title: 'Espaces et thèmes', target: 'spaces', text: [
    'En bas, vos espaces (Perso, Travail…) : chacun a ses dossiers, ses onglets et sa couleur. ⌘ 1 à 9 pour passer de l’un à l’autre, + pour en créer un, clic droit pour le renommer ou changer son icône.',
    'Le bouton palette (⌘ ⇧ K) ouvre la roue chromatique : 1 à 3 couleurs, mode clair ou sombre, texture du cadre.' ] },
  { title: 'Vie privée, par défaut', target: 'shield', fallback: 'url', text: [
    'Le bouclier du champ d’adresse compte les pisteurs bloqués sur la page. Un clic le désactive pour ce site si une page fonctionne mal.',
    'Aussi actifs : cookies tiers bloqués, bruit anti-empreinte, Global Privacy Control, aucune télémétrie. Tout se règle dans Paramètres › Vie privée.' ] },
  { title: 'Session privée avec Tor', target: 'private', text: [
    'Le masque (⌘ ⇧ N) ouvre une session privée : toujours sombre, rien n’est écrit sur le disque, et tout passe par le réseau Tor. Votre adresse IP est masquée, mais c’est nettement plus lent.',
    '⌘ ⇧ L change de circuit Tor, ⌘ ⇧ W efface tout et quitte la session. Pour un anonymat critique, Tor Browser reste la référence.' ] },
  { title: 'Bibliothèque et tableaux', target: 'library', text: [
    'La Bibliothèque (⌘ Y) rassemble téléchargements (⌘ ⇧ J), onglets archivés, tableaux créatifs, notes et médias.',
    'Un tableau créatif (⌘ ⇧ E) est une toile infinie : notes, textes, liens, images et flèches pour organiser une recherche.' ] },
  { title: 'C’est parti', target: 'settings', text: [
    'Les Paramètres (⌘ ,) règlent l’apparence, le moteur de recherche, la vie privée, la session privée et les raccourcis.',
    () => `Pour commencer, appuyez sur ${cmdKey()} et tapez une adresse.` ] },
];
let tutorialStep = 0;

function renderTutorial(root) {
  const step = TUTORIAL[Math.min(tutorialStep, TUTORIAL.length - 1)];
  document.querySelectorAll('.tuto-focus').forEach((el) => el.classList.remove('tuto-focus'));
  const target = step.target && (document.querySelector(`[data-tuto="${step.target}"]`) || (step.fallback && document.querySelector(`[data-tuto="${step.fallback}"]`)));
  if (target) target.classList.add('tuto-focus');
  const last = tutorialStep >= TUTORIAL.length - 1;
  const next = () => { if (last) send({ t: 'tutorial.done' }); else { tutorialStep++; renderTutorial(root); } };
  const prev = () => { if (tutorialStep > 0) { tutorialStep--; renderTutorial(root); } };
  root.replaceChildren(h('div', { class: 'tutorial', role: 'dialog', 'aria-label': 'Tutoriel', tabindex: '-1', onkeydown: (e) => {
    if (e.key === 'ArrowRight' || e.key === 'Enter') { e.preventDefault(); next(); }
    else if (e.key === 'ArrowLeft') { e.preventDefault(); prev(); }
    else if (e.key === 'Escape') { e.preventDefault(); send({ t: 'tutorial.done' }); }
  } },
    h('div', { class: 'tutorial-step', text: `Étape ${tutorialStep + 1} sur ${TUTORIAL.length}` }),
    h('h1', { class: 'page-title', text: step.title }),
    step.text.map((p) => h('p', { class: 'tutorial-text', text: typeof p === 'function' ? p() : p })),
    target && h('p', { class: 'row-desc', text: '← L’élément concerné est entouré dans la barre latérale.' }),
    h('div', { class: 'tutorial-dots' }, TUTORIAL.map((_, i) => h('button', { class: 'dot', 'aria-label': `Étape ${i + 1}`, 'aria-current': String(i === tutorialStep), onclick: () => { tutorialStep = i; renderTutorial(root); } }))),
    h('div', { class: 'dialog-actions' },
      h('button', { class: 'btn', text: 'Passer le tutoriel', onclick: () => send({ t: 'tutorial.done' }) }),
      h('div', { style: { flex: '1' } }),
      tutorialStep > 0 && h('button', { class: 'btn btn-outline', text: 'Précédent', onclick: prev }),
      h('button', { class: 'btn btn-primary', text: last ? 'Commencer' : 'Suivant', onclick: next }))));
  const box = root.querySelector('.tutorial');
  if (box) box.focus();
}

function clearTutorialFocus() {
  document.querySelectorAll('.tuto-focus').forEach((el) => el.classList.remove('tuto-focus'));
}
