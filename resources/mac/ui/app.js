/* Interface de Nimaigai — base commune, barre latérale, barre de commande, roue chromatique.
 * Deux vues partagent ces fichiers :
 *  - ?view=chrome : cadre + barre latérale + accueil + pages internes (remplit la fenêtre)
 *  - ?view=popup  : barre de commande ou sélecteur de thème (superposé aux pages)
 * L'état vient de Rust (nimaigai.receive) ; les intentions repartent par console.log.
 * Aucune donnée venant des pages (titres, adresses) ne passe par innerHTML.
 * Ordre de chargement : app.js, menu.js, pages.js, board.js, main.js. */
'use strict';

const VIEW = new URLSearchParams(location.search).get('view') === 'popup' ? 'popup' : 'chrome';
const PREFIX = '\u0001nmg';
const send = (msg) => console.log(PREFIX + JSON.stringify(msg));
let S = null;

// — Utilitaires DOM —

function h(tag, props, ...kids) {
  const el = document.createElement(tag);
  for (const [k, v] of Object.entries(props || {})) {
    if (v == null || v === false) continue;
    if (k === 'class') el.className = v;
    else if (k === 'text') el.textContent = v;
    else if (k === 'style') Object.assign(el.style, v);
    else if (k === 'vars') for (const [name, val] of Object.entries(v)) el.style.setProperty(name, val);
    else if (k.startsWith('on')) el.addEventListener(k.slice(2), v);
    else el.setAttribute(k, v === true ? '' : String(v));
  }
  for (const kid of kids.flat()) {
    if (kid == null || kid === false) continue;
    el.append(kid instanceof Node ? kid : String(kid));
  }
  return el;
}

const SVGNS = 'http://www.w3.org/2000/svg';
function icon(d, size = 17, stroke = 1.8) {
  const svg = document.createElementNS(SVGNS, 'svg');
  for (const [k, v] of Object.entries({ viewBox: '0 0 24 24', width: size, height: size, fill: 'none', stroke: 'currentColor', 'stroke-width': stroke, 'stroke-linecap': 'round', 'stroke-linejoin': 'round', 'aria-hidden': 'true' })) svg.setAttribute(k, v);
  for (const part of [].concat(d)) {
    const p = document.createElementNS(SVGNS, 'path');
    p.setAttribute('d', part);
    svg.append(p);
  }
  return svg;
}

function folderIcon() {
  const svg = document.createElementNS(SVGNS, 'svg');
  svg.setAttribute('viewBox', '0 0 24 24'); svg.setAttribute('width', 18); svg.setAttribute('height', 18); svg.setAttribute('aria-hidden', 'true');
  const back = document.createElementNS(SVGNS, 'path');
  back.setAttribute('class', 'folder-back');
  back.setAttribute('d', 'M2.5 6.5a2 2 0 0 1 2-2h4.2l2 2h8.8a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2h-15a2 2 0 0 1-2-2z');
  const front = document.createElementNS(SVGNS, 'path');
  front.setAttribute('class', 'folder-front');
  front.setAttribute('d', 'M2.5 9.5h19v8a2 2 0 0 1-2 2h-15a2 2 0 0 1-2-2z');
  svg.append(back, front);
  return svg;
}

const ICON = {
  sidebar: 'M6 4h12a3 3 0 0 1 3 3v10a3 3 0 0 1-3 3H6a3 3 0 0 1-3-3V7a3 3 0 0 1 3-3zM9 4v16',
  back: 'M15 6l-6 6 6 6',
  fwd: 'M9 6l6 6-6 6',
  reload: ['M20 12a8 8 0 1 1-2.34-5.66', 'M20 4v5h-5'],
  close: 'M6 6l12 12M18 6L6 18',
  search: ['M11 4a7 7 0 1 0 0 14a7 7 0 1 0 0-14z', 'M20 20l-3.5-3.5'],
  shield: 'M12 3l7 3v6c0 4.5-3 7.5-7 9-4-1.5-7-4.5-7-9V6z',
  shieldOff: ['M12 3l7 3v6c0 4.5-3 7.5-7 9-4-1.5-7-4.5-7-9V6z', 'M4 4l16 16'],
  lock: ['M7 11V8a5 5 0 0 1 10 0v3', 'M5 11h14v9H5z'],
  plus: 'M12 5v14M5 12h14',
  minus: 'M5 12h14',
  chevron: 'M9 6l6 6-6 6',
  home: 'M4 11l8-7 8 7M6 10v10h12V10',
  book: 'M5 4h10a4 4 0 0 1 4 4v12H9a4 4 0 0 1-4-4zM5 16a4 4 0 0 1 4-4h10',
  code: 'M8 8l-4 4 4 4M16 8l4 4-4 4',
  star: 'M12 3l2.7 5.6 6.1.9-4.4 4.3 1 6.1L12 17l-5.4 2.9 1-6.1L3.2 9.5l6.1-.9z',
  globe: 'M12 3a9 9 0 1 0 0 18a9 9 0 1 0 0-18zM3 12h18M12 3c2.5 2.5 3.5 5.5 3.5 9s-1 6.5-3.5 9c-2.5-2.5-3.5-5.5-3.5-9s1-6.5 3.5-9z',
  heart: 'M12 20s-7-4.4-7-10a4 4 0 0 1 7-2.6A4 4 0 0 1 19 10c0 5.6-7 10-7 10z',
  music: 'M9 18V5l11-2v13M9 18a3 3 0 1 1-6 0 3 3 0 0 1 6 0zM20 16a3 3 0 1 1-6 0 3 3 0 0 1 6 0z',
  game: 'M6 8h12a4 4 0 0 1 4 4v2a3 3 0 0 1-5.4 1.8L15 14H9l-1.6 1.8A3 3 0 0 1 2 14v-2a4 4 0 0 1 4-4zM7 10v4M5 12h4M16 11h.01M18 13h.01',
  palette: 'M12 3a9 9 0 1 0 0 18c1.2 0 2-.8 2-2 0-.6-.2-1-.5-1.4-.3-.4-.5-.8-.5-1.3 0-1 .8-1.8 1.8-1.8H17a4 4 0 0 0 4-4c0-4.2-4-7.5-9-7.5z',
  mask: 'M3 10c0-1.5 1-3 3-3h12c2 0 3 1.5 3 3 0 4-2.5 6-5 6-1.6 0-2.5-1.5-4-1.5S9.6 16 8 16c-2.5 0-5-2-5-6z',
  gear: 'M12 9a3 3 0 1 0 0 6a3 3 0 1 0 0-6zM12 2.5v3M12 18.5v3M4.6 4.6l2.1 2.1M17.3 17.3l2.1 2.1M2.5 12h3M18.5 12h3M4.6 19.4l2.1-2.1M17.3 6.7l2.1-2.1',
  down: 'M12 4v11M7 10l5 5 5-5M5 20h14',
  easel: 'M4 4h16v11H4zM8 20l4-5 4 5M9 8h3M9 11h6',
  split: 'M5 4h14a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2zM12 4v16',
  archive: 'M3 5h18v4H3zM5 9v10h14V9M10 13h4',
  library: 'M4 4h4v16H4zM10 4h4v16h-4zM16 5l3.5-.8 3 15.6-3.5.8z',
  copy: 'M9 9h10v10H9zM5 15V5h10',
  circuit: ['M4 12a8 8 0 0 1 13.66-5.66', 'M20 12a8 8 0 0 1-13.66 5.66', 'M18 3v4h-4', 'M6 21v-4h4'],
  exit: 'M15 4h4v16h-4M10 8l-4 4 4 4M6 12h10',
  pin: 'M9 4h6l-1 6 3 3v2H7v-2l3-3zM12 15v5',
  folderPlus: 'M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2zM12 10v6M9 13h6',
  starPlus: 'M12 3l2.7 5.6 6.1.9-4.4 4.3 1 6.1L12 17l-5.4 2.9 1-6.1L3.2 9.5l6.1-.9z',
  restore: ['M4 12a8 8 0 1 0 2.34-5.66', 'M4 4v5h5'],
  edit: 'M4 20h4L19 9l-4-4L4 16zM14 6l4 4',
  trash: 'M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13',
  external: 'M14 4h6v6M20 4l-9 9M18 14v5a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V7a1 1 0 0 1 1-1h5',
  finder: 'M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z',
  help: 'M12 3a9 9 0 1 0 0 18a9 9 0 1 0 0-18zM9.5 9a2.5 2.5 0 1 1 3.5 2.3c-.6.3-1 .9-1 1.6V14M12 17h.01',
  zoomIn: ['M11 4a7 7 0 1 0 0 14a7 7 0 1 0 0-14z', 'M20 20l-3.5-3.5M11 8v6M8 11h6'],
  zoomOut: ['M11 4a7 7 0 1 0 0 14a7 7 0 1 0 0-14z', 'M20 20l-3.5-3.5M8 11h6'],
  print: 'M7 9V4h10v5M7 17H5a1 1 0 0 1-1-1v-6a1 1 0 0 1 1-1h14a1 1 0 0 1 1 1v6a1 1 0 0 1-1 1h-2M7 14h10v6H7z',
  tools: 'M14.7 6.3a4 4 0 0 0-5.4 5.4L4 17l3 3 5.3-5.3a4 4 0 0 0 5.4-5.4l-2.5 2.5-2.5-.5-.5-2.5z',
  note: 'M5 4h14v11l-5 5H5zM14 20v-5h5',
  text: 'M5 6V4h14v2M12 4v16M9 20h6',
  link: ['M10 14a4 4 0 0 0 5.66 0l3-3a4 4 0 0 0-5.66-5.66l-1 1', 'M14 10a4 4 0 0 0-5.66 0l-3 3a4 4 0 0 0 5.66 5.66l1-1'],
  image: 'M4 5h16v14H4zM4 16l5-5 4 4 3-3 4 4M15 9h.01',
  arrow: 'M5 19L19 5M10 5h9v9',
  cursor: 'M5 3l14 8-6 2-2 6z',
  duplicate: 'M8 8h11v11H8zM5 16V5h11',
  sort: 'M7 4v16M4 7l3-3 3 3M17 20V4M14 17l3 3 3-3',
};
const SPACE_ICONS = { home: ICON.home, book: ICON.book, code: ICON.code, star: ICON.star, globe: ICON.globe, heart: ICON.heart, music: ICON.music, game: ICON.game };
const FOLDER_COLORS = [['blue', 'Bleu'], ['amber', 'Ambre'], ['green', 'Vert'], ['pink', 'Framboise'], ['teal', 'Sarcelle'], ['gold', 'Or'], ['rose', 'Rose'], ['violet', 'Violet']];
const PRIVATE_COLORS = [['#9A8CFF', 'Lavande'], ['#3FC2B2', 'Menthe'], ['#E8A93C', 'Ambre'], ['#F06A8A', 'Rose'], ['#6FA8FF', 'Ciel'], ['#A3A7B7', 'Acier']];

// — Couleurs (mêmes formules que la DA §4.1) —

function hslHex(hue, sat, light) {
  sat /= 100; light /= 100;
  const k = (n) => (n + hue / 30) % 12, a = sat * Math.min(light, 1 - light);
  const f = (n) => light - a * Math.max(-1, Math.min(k(n) - 3, Math.min(9 - k(n), 1)));
  const t = (x) => ('0' + Math.round(x * 255).toString(16)).slice(-2);
  return ('#' + t(f(0)) + t(f(8)) + t(f(4))).toUpperCase();
}
function luminance(color) {
  if (!/^#[0-9a-f]{6}$/i.test(color)) return 0.1;
  return [1, 3, 5].map((i) => { const v = parseInt(color.substr(i, 2), 16) / 255; return v <= 0.03928 ? v / 12.92 : Math.pow((v + 0.055) / 1.055, 2.4); })
    .reduce((acc, v, i) => acc + v * [0.2126, 0.7152, 0.0722][i], 0);
}
const colorOf = (p, dark) => hslHex(p.h, Math.round(p.s * 0.9 + 4), dark ? 64 : 54);
const isDarkScheme = () => matchMedia('(prefers-color-scheme: dark)').matches;

function activeSpace() {
  const st = S.state;
  return st.spaces.find((s) => s.id === st.active_space) || st.spaces[0];
}
function effectiveMode(theme) {
  return theme.mode === 'auto' ? (isDarkScheme() ? 'sombre' : 'clair') : theme.mode;
}

function applyTheme(app) {
  const st = S.state, sp = activeSpace(), th = sp.theme, priv = S.private.on;
  const mode = effectiveMode(th);
  Object.assign(app.dataset, {
    mode, session: priv ? 'prive' : 'normale', space: sp.id, points: String(th.points.length),
    style: th.style, density: st.settings.density, radius: st.settings.radius,
    highlight: st.settings.highlight_folders ? 'on' : 'off',
  });
  th.points.forEach((p, i) => { app.style.setProperty('--h' + (i + 1), p.h); app.style.setProperty('--s' + (i + 1), p.s); });
  app.style.setProperty('--texture-amount', th.amount / 100);
  if (priv) {
    app.style.setProperty('--accent', st.settings.private_color);
    app.style.removeProperty('--on-accent');
  } else {
    app.style.removeProperty('--accent');
    const acc = colorOf(th.points[0], mode === 'sombre');
    app.style.setProperty('--on-accent', luminance(acc) > 0.32 ? '#111216' : '#FFFFFF');
  }
}

// — Adresses, dates, monogrammes —

function parseUrl(url) { try { return new URL(url); } catch (_) { return null; } }
function hostOf(url) { const u = parseUrl(url); return u ? u.hostname.replace(/^www\./, '') : url; }
function prettyUrl(url) {
  const u = parseUrl(url);
  if (!u) return url;
  if (!/^https?:$/.test(u.protocol)) return url;
  let path = u.pathname === '/' ? '' : u.pathname;
  try { path = decodeURIComponent(path); } catch (_) {}
  return u.hostname.replace(/^www\./, '') + path + (u.search ? '?…' : '');
}
function looksLikeUrl(q) {
  if (/^(https?|file|about):/i.test(q)) return true;
  if (/\s/.test(q)) return false;
  const host = q.split(/[/:?#]/)[0];
  return /^localhost$/i.test(host) || (host.includes('.') && !host.startsWith('.') && !host.endsWith('.'));
}
function monoFor(url) {
  const host = hostOf(url) || '?';
  const label = host.split('.').filter((p) => p.length > 1)[0] || host;
  let hash = 0;
  for (const c of host) hash = (hash * 31 + c.charCodeAt(0)) >>> 0;
  return { t: (label[0] || '?').toUpperCase() + (label[1] || ''), bg: `hsl(${hash % 360} 42% 42%)`, fg: '#FFFFFF' };
}
function monogram(m, small) {
  return h('span', { class: 'monogram' + (small ? ' sm' : ''), style: { background: m.bg, color: m.fg }, text: m.t });
}
function favMono(f) {
  return { t: f.mono, bg: f.color, fg: luminance(f.color) > 0.5 ? '#111216' : '#FFFFFF' };
}
const DAY = 86400;
function dayLabel(ts) {
  const d = new Date(ts * 1000), today = new Date();
  const start = (x) => new Date(x.getFullYear(), x.getMonth(), x.getDate()).getTime() / 1000;
  const diff = Math.round((start(today) - start(d)) / DAY);
  if (diff <= 0) return "Aujourd'hui";
  if (diff === 1) return 'Hier';
  if (diff < 7) return d.toLocaleDateString('fr-FR', { weekday: 'long' }).replace(/^./, (c) => c.toUpperCase());
  return d.toLocaleDateString('fr-FR', { day: 'numeric', month: 'long', year: d.getFullYear() === today.getFullYear() ? undefined : 'numeric' });
}
function timeLabel(ts) { return new Date(ts * 1000).toLocaleTimeString('fr-FR', { hour: '2-digit', minute: '2-digit' }); }
function sizeLabel(bytes) {
  if (!(bytes > 0)) return '';
  const units = ['o', 'Ko', 'Mo', 'Go'];
  let i = 0, v = bytes;
  while (v >= 1024 && i < units.length - 1) { v /= 1024; i++; }
  return (v >= 10 || i === 0 ? Math.round(v) : v.toFixed(1)).toString().replace('.', ',') + ' ' + units[i];
}
function groupBy(list, keyOf) {
  const groups = [];
  for (const item of list) {
    const key = keyOf(item);
    const last = groups[groups.length - 1];
    if (last && last.key === key) last.items.push(item);
    else groups.push({ key, items: [item] });
  }
  return groups;
}

function iconBtn(label, path, onclick, disabled, extra) {
  return h('button', Object.assign({ class: 'icon-btn', 'aria-label': label, title: label, onclick, disabled: !!disabled }, extra || {}), icon(path));
}

function toggle(label, desc, on, onchange) {
  return h('button', { class: 'toggle', 'aria-pressed': String(!!on), onclick: () => onchange(!on) },
    h('span', { style: { flex: '1', display: 'flex', flexDirection: 'column' } },
      h('span', { style: { fontWeight: '600', fontSize: '13px' }, text: label }),
      desc && h('span', { style: { fontSize: '12px', color: 'var(--text-muted)' }, text: desc })),
    h('span', { class: 'track', 'aria-hidden': 'true' }, h('span', { class: 'knob' })));
}

function segmented(label, options, current, onpick) {
  return h('div', { class: 'segmented', role: 'group', 'aria-label': label },
    options.map(([value, text]) => h('button', { 'aria-pressed': String(value === current), onclick: () => onpick(value), text })));
}

function torLine() {
  const n = S.private.network || { status: 'off' };
  switch (n.status) {
    case 'ready': return ['ready', 'Connecté via Tor'];
    case 'connecting': return ['connecting', `Connexion à Tor… ${n.progress || 0} %`];
    case 'error': return ['error', 'Tor indisponible : ' + (n.detail || 'erreur inconnue')];
    default: return ['off', 'Tor arrêté (démarre avec la session privée)'];
  }
}

function cmdKey() { return '⌘ ' + (S && S.state.settings.command_key === 'K' ? 'K' : 'T'); }

// — Actions de la barre de commande (DA §11) —

function actions(priv) {
  const cur = S.current && S.current.url;
  const list = priv
    ? [
        ['Réseau', ICON.circuit, 'Nouveau circuit Tor', '⌘ ⇧ L', { t: 'tor.newcircuit' }],
        ['Actions', ICON.exit, 'Tout effacer et quitter la session privée', '⌘ ⇧ W', { t: 'private.quit' }],
        ['Actions', ICON.home, 'Revenir aux espaces (garder la session)', '', { t: 'private.toggle' }],
        ['Actions', ICON.plus, 'Nouvel onglet privé', '⌘ N', { t: 'tab.new' }],
        cur && ['Actions', ICON.copy, "Copier l'URL", '⌘ ⇧ C', { t: 'url.copy' }],
        cur && ['Actions', ICON.split, "Diviser l'écran", '⌃ ⇧ =', { t: 'split.toggle' }],
      ]
    : [
        ['Actions', ICON.gear, 'Ouvrir les paramètres', '⌘ ,', { t: 'action', name: 'settings' }],
        ['Actions', ICON.down, 'Téléchargements', '⌘ ⇧ J', { t: 'action', name: 'downloads' }],
        ['Actions', ICON.easel, 'Nouveau tableau créatif', '⌘ ⇧ E', { t: 'action', name: 'easel' }],
        ['Actions', ICON.palette, "Changer le thème de l'espace", '⌘ ⇧ K', { t: 'action', name: 'theme' }],
        ['Actions', ICON.split, "Diviser l'écran", '⌃ ⇧ =', { t: 'action', name: 'split' }],
        ['Actions', ICON.mask, 'Nouvelle session privée (Tor)', '⌘ ⇧ N', { t: 'action', name: 'private' }],
        cur && ['Actions', ICON.starPlus, 'Ajouter aux favoris', '⌘ D', { t: 'action', name: 'fav.add' }],
        ['Actions', ICON.folderPlus, 'Nouveau dossier', '⌘ ⇧ D', { t: 'action', name: 'folder.new' }],
        ['Actions', ICON.plus, 'Nouvel espace', '', { t: 'action', name: 'space.new' }],
        cur && ['Actions', ICON.copy, "Copier l'URL", '⌘ ⇧ C', { t: 'action', name: 'copy-url' }],
        ['Actions', ICON.archive, 'Onglets archivés', '⌘ Y', { t: 'action', name: 'library' }],
        ['Actions', ICON.restore, 'Rouvrir le dernier onglet fermé', '⌘ ⇧ T', { t: 'action', name: 'reopen' }],
        ['Actions', ICON.library, 'Tableaux créatifs', 'Bibliothèque', { t: 'action', name: 'boards' }],
        cur && ['Page', ICON.zoomIn, 'Zoom avant', '⌘ +', { t: 'action', name: 'zoom.in' }],
        cur && ['Page', ICON.zoomOut, 'Zoom arrière', '⌘ −', { t: 'action', name: 'zoom.out' }],
        cur && ['Page', ICON.search, 'Taille réelle', '⌘ 0', { t: 'action', name: 'zoom.reset' }],
        cur && ['Page', ICON.print, 'Imprimer', '⌘ P', { t: 'action', name: 'print' }],
        cur && ['Page', ICON.code, 'Afficher le code source', '⌘ ⇧ U', { t: 'action', name: 'source' }],
        cur && ['Page', ICON.tools, 'Outils de développement', '⌘ ⇧ I', { t: 'action', name: 'devtools' }],
        ['Aide', ICON.help, 'Tutoriel : comment fonctionne Nimaigai', '', { t: 'action', name: 'tutorial' }],
        ['Aide', ICON.shield, 'Mettre à jour les listes de filtres', '', { t: 'action', name: 'filters.update' }],
      ];
  return list.filter(Boolean).map(([group, ic, label, hint, msg]) => ({ group, icon: ic, label, hint, msg }));
}

// — Barre de commande —

class CmdBar {
  constructor(popup) {
    this.popup = popup;
    this.q = '';
    this.sel = 0;
    this.items = [];
    this.input = h('input', {
      type: 'text', spellcheck: 'false', autocomplete: 'off', 'aria-label': 'Rechercher, ouvrir ou lancer une commande',
      oninput: () => { this.q = this.input.value; this.sel = 0; this.renderList(); },
      onkeydown: (e) => this.key(e),
    });
    this.kbd = h('span', { class: 'kbd', text: '⌘ T' });
    this.list = h('div', { class: 'cmdbar-list', role: 'listbox' });
    this.status = h('span');
    this.el = h('div', { class: 'cmdbar', role: 'dialog', 'aria-label': 'Barre de commande' },
      h('div', { class: 'cmdbar-head' }, h('span', { style: { color: 'var(--text-muted)', display: 'grid' } }, icon(ICON.search, 20, 2)), this.input, this.kbd),
      this.list,
      h('div', { class: 'cmdbar-foot' }, h('span', { text: '↑ ↓ naviguer' }), h('span', { text: '↵ ouvrir' }), h('span', { text: 'esc fermer' }), h('div', { style: { flex: '1' } }), this.status));
  }

  reset(prefill) {
    this.input.value = prefill || '';
    this.q = this.input.value;
    this.sel = 0;
    this.update();
  }

  focus(selectAll) {
    this.input.focus();
    if (selectAll) this.input.select();
  }

  update() {
    const priv = S.private.on;
    this.kbd.textContent = cmdKey();
    this.input.placeholder = priv ? 'Recherche privée, adresse .onion ou commande…' : 'Rechercher, ouvrir ou lancer une commande…';
    const engine = (S.engines.find((e) => e.key === S.state.settings.search_engine) || S.engines[0]).name;
    this.status.textContent = priv ? torLine()[1] : 'Recherche : ' + engine;
    this.renderList();
  }

  computeItems() {
    const q = this.q.trim(), ql = q.toLowerCase(), priv = S.private.on;
    const newTab = this.popup ? !!S.popup.newTab : false;
    const match = (s) => !ql || (s || '').toLowerCase().includes(ql);
    const items = [];
    if (q) {
      const isUrl = looksLikeUrl(q);
      items.push({ group: 'Web', icon: isUrl ? ICON.globe : ICON.search, label: isUrl ? `Ouvrir ${q}` : `Rechercher « ${q} » sur le web`, hint: newTab ? 'Nouvel onglet' : '', run: () => send({ t: 'go', text: q, newTab }) });
    }
    const tabs = (priv ? S.private.tabs : activeSpace().tabs).filter((t) => t.url && (match(t.title) || match(t.url)));
    for (const t of tabs.slice(0, 6)) {
      items.push({ group: priv ? 'Onglets privés' : 'Onglets ouverts', mono: monoFor(t.url), label: t.title || prettyUrl(t.url), hint: hostOf(t.url), run: () => send({ t: 'tab.activate', id: t.id }) });
    }
    if (q || !tabs.length) {
      for (const a of actions(priv).filter((a) => match(a.label))) {
        items.push({ group: a.group, icon: a.icon, label: a.label, hint: a.hint, run: () => send(a.msg) });
      }
    } else {
      // Sans saisie : les actions les plus courantes seulement (le reste apparaît en tapant).
      for (const a of actions(priv).slice(0, priv ? 4 : 6)) items.push({ group: a.group, icon: a.icon, label: a.label, hint: a.hint, run: () => send(a.msg) });
    }
    if (q && !priv) {
      const sites = [...S.state.favorites.map((f) => ({ title: f.title, url: f.url })), ...activeSpace().folders.flatMap((f) => f.sites)];
      for (const site of sites.filter((x) => match(x.title) || match(x.url)).slice(0, 5)) {
        items.push({ group: 'Sites', mono: monoFor(site.url), label: site.title, hint: hostOf(site.url), run: () => send({ t: 'open', url: site.url }) });
      }
      for (const b of S.state.boards.filter((b) => match(b.name)).slice(0, 4)) {
        items.push({ group: 'Tableaux', icon: ICON.easel, label: b.name, hint: `${b.items.length} élément${b.items.length > 1 ? 's' : ''}`, run: () => send({ t: 'page.open', page: 'board', id: b.id }) });
      }
      for (const a of S.state.archived.filter((a) => match(a.title) || match(a.url)).slice(0, 4)) {
        items.push({ group: 'Archive', mono: monoFor(a.url), label: a.title || prettyUrl(a.url), hint: 'Restaurer', run: () => send({ t: 'archive.restore', id: a.id }) });
      }
    }
    return items;
  }

  renderList() {
    this.items = this.computeItems();
    if (this.sel >= this.items.length) this.sel = 0;
    const out = [];
    let last = null;
    this.items.forEach((it, i) => {
      if (it.group !== last) { out.push(h('div', { class: 'cmd-group-title', text: it.group })); last = it.group; }
      const lead = it.mono ? monogram(it.mono) : h('span', { class: 'cmd-icon' }, icon(it.icon, 15, 1.9));
      out.push(h('div', {
        class: 'cmd-item', role: 'option', 'aria-selected': String(i === this.sel),
        onmousemove: () => { if (this.sel !== i) { this.sel = i; this.renderList(); } },
        onmousedown: (e) => { e.preventDefault(); it.run(); if (!this.popup) this.reset(''); },
      }, lead, h('span', { class: 'ellipsis', style: { flex: '1', fontWeight: '500' }, text: it.label }), h('span', { class: 'cmd-hint', text: (it.hint || '') + (i === this.sel ? '  ↵' : '') })));
    });
    if (!this.items.length) out.push(h('div', { class: 'cmd-empty', text: 'Aucun résultat' }));
    this.list.replaceChildren(...out);
    const selected = this.list.querySelector('[aria-selected="true"]');
    if (selected) selected.scrollIntoView({ block: 'nearest' });
  }

  key(e) {
    const n = this.items.length;
    if (e.key === 'ArrowDown' && n) { e.preventDefault(); this.sel = (this.sel + 1) % n; this.renderList(); }
    else if (e.key === 'ArrowUp' && n) { e.preventDefault(); this.sel = (this.sel - 1 + n) % n; this.renderList(); }
    else if (e.key === 'Enter') {
      e.preventDefault();
      if (this.items[this.sel]) { this.items[this.sel].run(); if (!this.popup) this.reset(''); }
    } else if (e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      if (this.popup) send({ t: 'popup.close' });
      else this.reset('');
    }
  }
}

// — Sélecteur de thème (roue chromatique, DA §11) —

const PRESETS = [[230, 72, 'Indigo'], [265, 70, 'Violet'], [315, 68, 'Magenta'], [10, 75, 'Corail'], [38, 85, 'Ambre'], [145, 60, 'Vert'], [180, 70, 'Sarcelle'], [205, 78, 'Ciel'], [220, 6, 'Graphite']];
const STYLES = [['lisse', 'Lisse', '', 0], ['grain', 'Granulé', 'texture-grain', 0.6], ['papier', 'Papier', 'texture-papier', 0.55], ['pointille', 'Pointillé', 'texture-pointille', 0.2], ['quadrillage', 'Quadrillage', 'texture-quadrillage', 0.12], ['hachures', 'Hachures', 'texture-hachures', 0.14]];
const WHEEL_R = 118, WHEEL_IN = 112;

class ThemePicker {
  constructor(app) {
    this.app = app;
    this.sel = 0;
    this.dragging = false;
    this.T = null;
    this.el = h('section', { class: 'theme-popover', 'aria-label': "Thème de l'espace" });
    this.wheel = h('button', { class: 'wheel', style: { alignSelf: 'center' }, 'aria-label': 'Roue chromatique. Flèches pour ajuster la couleur sélectionnée.' });
    this.wheel.addEventListener('pointerdown', (e) => { this.dragging = true; this.wheel.setPointerCapture(e.pointerId); this.fromPointer(e, true); });
    this.wheel.addEventListener('pointermove', (e) => { if (this.dragging) this.fromPointer(e, false); });
    this.wheel.addEventListener('pointerup', () => { this.dragging = false; });
    this.wheel.addEventListener('keydown', (e) => this.wheelKey(e));
  }

  sync() {
    if (!this.dragging) this.T = JSON.parse(JSON.stringify(activeSpace().theme));
    if (this.sel >= this.T.points.length) this.sel = 0;
    this.render();
  }

  commit() {
    activeSpace().theme = JSON.parse(JSON.stringify(this.T));
    applyTheme(this.app);
    this.render();
    send({ t: 'theme.set', theme: this.T });
  }

  fromPointer(e, pick) {
    const r = this.wheel.getBoundingClientRect(), scale = r.width / (2 * WHEEL_R);
    const dx = e.clientX - (r.left + r.width / 2), dy = e.clientY - (r.top + r.height / 2);
    if (pick) {
      let best = -1, bestD = 22 * scale;
      this.T.points.forEach((p, i) => {
        const a = p.h * Math.PI / 180, d = (p.s / 100) * WHEEL_IN * scale;
        const dd = Math.hypot(dx - d * Math.sin(a), dy + d * Math.cos(a));
        if (dd < bestD) { bestD = dd; best = i; }
      });
      if (best >= 0) this.sel = best;
    }
    let ang = Math.atan2(dx, -dy) * 180 / Math.PI;
    if (ang < 0) ang += 360;
    this.T.points[this.sel] = { h: Math.round(ang) % 360, s: Math.round(Math.min(1, Math.hypot(dx, dy) / (WHEEL_IN * scale)) * 100) };
    this.commit();
  }

  wheelKey(e) {
    const map = { ArrowRight: [5, 0], ArrowLeft: [-5, 0], ArrowUp: [0, 5], ArrowDown: [0, -5] };
    if (e.key === 'Tab' && this.T.points.length > 1 && !e.shiftKey) {
      if (this.sel < this.T.points.length - 1) { e.preventDefault(); this.sel += 1; this.render(); }
      return;
    }
    if (!map[e.key]) return;
    e.preventDefault();
    const p = this.T.points[this.sel];
    p.h = (p.h + map[e.key][0] + 360) % 360;
    p.s = Math.max(0, Math.min(100, p.s + map[e.key][1]));
    this.commit();
  }

  render() {
    const T = this.T, dark = effectiveMode(T) === 'sombre', st = S.state.settings, sp = activeSpace();
    const sel = T.points[this.sel], selHex = colorOf(sel, dark);

    this.wheel.replaceChildren(...T.points.map((p, i) => {
      const r = p.h * Math.PI / 180, d = (p.s / 100) * WHEEL_IN;
      return h('span', { class: 'wheel-handle' + (i === this.sel ? ' is-selected' : ''), style: { left: (WHEEL_R + d * Math.sin(r)) + 'px', top: (WHEEL_R - d * Math.cos(r)) + 'px', background: colorOf(p, dark) } });
    }));

    const swatches = T.points.map((p, i) => h('button', { class: 'swatch', 'aria-pressed': String(i === this.sel), 'aria-label': 'Couleur ' + (i + 1), style: { background: colorOf(p, dark) }, onclick: () => { this.sel = i; this.render(); } }));
    const presets = PRESETS.map(([hue, sat, name]) => h('button', { class: 'swatch', 'aria-label': name, title: name, style: { width: '22px', height: '22px', background: colorOf({ h: hue, s: sat }, dark) }, onclick: () => { T.points[this.sel] = { h: hue, s: sat }; this.commit(); } }));
    const addBtn = h('button', { class: 'icon-btn btn-outline', style: { width: '28px', height: '28px' }, 'aria-label': 'Ajouter une couleur', title: 'Ajouter une couleur (dégradé)', disabled: T.points.length >= 3, onclick: () => {
      const l = T.points[T.points.length - 1];
      T.points.push({ h: (l.h + 50) % 360, s: Math.max(40, l.s) });
      this.sel = T.points.length - 1;
      this.commit();
    } }, icon(ICON.plus, 14));
    const removeBtn = h('button', { class: 'icon-btn btn-outline', style: { width: '28px', height: '28px' }, 'aria-label': 'Retirer la couleur sélectionnée', title: 'Retirer la couleur sélectionnée', disabled: T.points.length <= 1, onclick: () => {
      T.points.splice(this.sel, 1);
      this.sel = 0;
      this.commit();
    } }, icon(ICON.minus, 14));

    const left = h('div', { style: { flex: '0 0 248px', display: 'flex', flexDirection: 'column', gap: '14px' } },
      this.wheel,
      h('div', { style: { display: 'flex', alignItems: 'center', gap: '8px' } },
        h('span', { class: 'label-muted', style: { flex: '1' }, text: `Couleurs (${T.points.length}/3)` }),
        h('span', { style: { display: 'flex', gap: '8px' } }, swatches), addBtn, removeBtn),
      h('div', { role: 'group', 'aria-label': 'Couleurs prédéfinies', style: { display: 'flex', justifyContent: 'space-between' } }, presets),
      h('div', { style: { display: 'flex', alignItems: 'center', gap: '10px', height: '34px', padding: '0 12px', borderRadius: '10px', background: 'var(--surface-kbd)' } },
        h('span', { 'aria-hidden': 'true', style: { width: '14px', height: '14px', borderRadius: '4px', background: selHex } }),
        h('span', { style: { fontFamily: 'var(--font-mono)', fontSize: '12.5px', fontWeight: '600' }, text: selHex }),
        h('span', { style: { flex: '1', textAlign: 'right', fontSize: '12px', color: 'var(--text-muted)' }, text: `Teinte ${sel.h}° · Sat. ${sel.s} %` })));

    const amount = h('input', { class: 'range', type: 'range', min: '0', max: '100', value: String(T.amount), 'aria-label': 'Intensité du motif', oninput: (e) => { T.amount = Number(e.target.value); this.commit(); } });
    const styleGrid = h('div', { class: 'style-grid', role: 'group', 'aria-label': 'Style du cadre' },
      STYLES.map(([value, label, cls, op]) => h('button', { class: 'style-chip', 'aria-pressed': String(T.style === value), onclick: () => { T.style = value; this.commit(); } },
        h('span', { class: 'preview' }, h('span', { class: cls, style: { opacity: String(op) } })),
        h('span', { style: { fontSize: '12px', fontWeight: '600', textAlign: 'center' }, text: label }))));

    const right = h('div', { style: { flex: '1 1 300px', minWidth: '0', display: 'flex', flexDirection: 'column', gap: '14px' } },
      segmented('Mode', [['clair', 'Clair'], ['auto', 'Auto'], ['sombre', 'Sombre']], T.mode, (v) => { T.mode = v; this.commit(); }),
      h('div', { style: { display: 'flex', flexDirection: 'column', gap: '8px' } }, h('span', { class: 'label-muted', text: 'Style du cadre' }), styleGrid),
      h('div', { style: { display: 'flex', flexDirection: 'column', gap: '6px' } },
        h('div', { style: { display: 'flex', justifyContent: 'space-between' } }, h('span', { class: 'label-muted', text: 'Intensité du motif' }), h('span', { class: 'label-muted', style: { fontWeight: '400' }, text: T.amount + ' %' })),
        amount),
      h('div', { style: { display: 'flex', flexDirection: 'column', gap: '10px', paddingTop: '10px', borderTop: '1px solid var(--line)' } },
        h('div', { style: { display: 'flex', alignItems: 'center', gap: '12px' } }, h('span', { style: { flex: '1', fontWeight: '600', fontSize: '13px' }, text: 'Densité' }),
          segmented('Densité', [['confort', 'Confortable'], ['compact', 'Compacte']], st.density, (v) => send({ t: 'settings.set', patch: { density: v } }))),
        h('div', { style: { display: 'flex', alignItems: 'center', gap: '12px' } }, h('span', { style: { flex: '1', fontWeight: '600', fontSize: '13px' }, text: 'Arrondis' }),
          segmented('Arrondis', [['droit', 'Droits'], ['doux', 'Doux'], ['rond', 'Ronds']], st.radius, (v) => send({ t: 'settings.set', patch: { radius: v } })))));

    this.el.replaceChildren(
      h('div', { style: { display: 'flex', alignItems: 'center', gap: '10px' } },
        h('span', { 'aria-hidden': 'true', style: { width: '28px', height: '28px', borderRadius: '8px', background: 'var(--frame)' } }),
        h('div', { style: { flex: '1', display: 'flex', flexDirection: 'column' } },
          h('h2', { style: { margin: '0', fontSize: '14px', fontWeight: '600' }, text: `Thème de l'espace ${sp.name}` }),
          h('span', { style: { fontSize: '12px', color: 'var(--text-muted)' }, text: 'Chaque espace garde son propre thème' })),
        iconBtn('Fermer le sélecteur de thème', ICON.close, () => send({ t: 'popup.close' }))),
      h('div', { style: { display: 'flex', flexWrap: 'wrap', gap: '22px' } }, left, right),
      h('div', { class: 'theme-foot' },
        h('button', { class: 'btn btn-outline', text: 'Réinitialiser cet espace', onclick: () => send({ t: 'theme.reset' }) }),
        h('div', { style: { flex: '1' } }),
        h('button', { class: 'btn', text: 'Plus de réglages', onclick: () => send({ t: 'action', name: 'settings' }) })));
  }
}

// — Barre latérale (vue « chrome ») —

function tabMenu(t, e) {
  const folders = activeSpace().folders;
  const items = [];
  if (t.url && !S.private.on) {
    items.push({ label: 'Ajouter aux favoris', icon: ICON.starPlus, run: () => send({ t: 'tab.fav', id: t.id }) });
    items.push({ label: 'Épingler dans un dossier', icon: ICON.pin, sub: [
      ...folders.map((f) => ({ label: f.name, icon: ICON.finder, run: () => send({ t: 'tab.pin', id: t.id, folder: f.id }) })),
      { label: 'Nouveau dossier…', icon: ICON.folderPlus, run: () => send({ t: 'tab.pin', id: t.id }) },
    ] });
  }
  if (t.url && t.id !== S.activeTab) items.push({ label: "Diviser l'écran avec cet onglet", icon: ICON.split, run: () => send({ t: 'tab.split', id: t.id }) });
  if (t.url) {
    items.push({ label: 'Dupliquer', icon: ICON.duplicate, run: () => send({ t: 'tab.duplicate', id: t.id }) });
    items.push({ label: "Copier l'adresse", icon: ICON.copy, run: () => send({ t: 'tab.copy', id: t.id }) });
  }
  items.push({ separator: true });
  items.push({ label: "Fermer l'onglet", icon: ICON.close, danger: true, run: () => send({ t: 'tab.close', id: t.id }) });
  showMenu(e, items);
}

function folderMenu(f, e) {
  showMenu(e, [
    { label: 'Renommer', icon: ICON.edit, run: () => startRename(`[data-folder="${f.id}"] .folder-name`, f.name, (name) => send({ t: 'folder.rename', id: f.id, name })) },
    { label: 'Couleur', icon: ICON.palette, sub: FOLDER_COLORS.map(([key, name]) => ({ label: name, swatch: `var(--folder-${key})`, checked: f.color === key, run: () => send({ t: 'folder.color', id: f.id, color: key }) })) },
    S.current && S.current.url && { label: 'Épingler la page actuelle ici', icon: ICON.pin, run: () => send({ t: 'folder.addsite', id: f.id }) },
    { separator: true },
    { label: 'Supprimer le dossier', icon: ICON.trash, danger: true, run: () => confirmThen(`Supprimer le dossier « ${f.name} » et ses ${f.sites.length} site(s) ?`, () => send({ t: 'folder.delete', id: f.id })) },
  ].filter(Boolean));
}

function siteMenu(site, e) {
  showMenu(e, [
    { label: 'Ouvrir dans un nouvel onglet', icon: ICON.external, run: () => send({ t: 'site.newtab', id: site.id }) },
    { label: 'Renommer', icon: ICON.edit, run: () => startRename(`[data-site="${site.id}"] .site-name`, site.title, (name) => send({ t: 'site.rename', id: site.id, name })) },
    { label: "Copier l'adresse", icon: ICON.copy, run: () => send({ t: 'copy', text: site.url }) },
    { separator: true },
    { label: 'Retirer du dossier', icon: ICON.trash, danger: true, run: () => send({ t: 'site.remove', id: site.id }) },
  ]);
}

function favMenu(f, i, e) {
  const n = S.state.favorites.length;
  showMenu(e, [
    { label: 'Ouvrir dans un nouvel onglet', icon: ICON.external, run: () => send({ t: 'open', url: f.url, newTab: true }) },
    { label: 'Renommer', icon: ICON.edit, run: () => promptText('Nom du favori', f.title, (name) => send({ t: 'fav.rename', index: i, name })) },
    i > 0 && { label: 'Déplacer vers la gauche', icon: ICON.back, run: () => send({ t: 'fav.move', from: i, to: i - 1 }) },
    i < n - 1 && { label: 'Déplacer vers la droite', icon: ICON.fwd, run: () => send({ t: 'fav.move', from: i, to: i + 1 }) },
    { separator: true },
    { label: 'Retirer des favoris', icon: ICON.trash, danger: true, run: () => send({ t: 'fav.remove', index: i }) },
  ].filter(Boolean));
}

function spaceMenu(sp, e) {
  showMenu(e, [
    { label: 'Renommer', icon: ICON.edit, run: () => promptText("Nom de l'espace", sp.name, (name) => send({ t: 'space.rename', id: sp.id, name })) },
    { label: 'Icône', icon: ICON.star, sub: Object.entries(SPACE_ICONS).map(([key, path]) => ({ label: { home: 'Maison', book: 'Livre', code: 'Code', star: 'Étoile', globe: 'Globe', heart: 'Cœur', music: 'Musique', game: 'Jeu' }[key], icon: path, checked: sp.icon === key, run: () => send({ t: 'space.icon', id: sp.id, icon: key }) })) },
    { label: 'Modifier le thème', icon: ICON.palette, run: () => { send({ t: 'space.switch', id: sp.id }); send({ t: 'theme.toggle' }); } },
    { separator: true },
    S.state.spaces.length > 1 && { label: "Supprimer l'espace", icon: ICON.trash, danger: true, run: () => confirmThen(`Supprimer l'espace « ${sp.name} » ? Ses onglets iront dans l'archive, ses dossiers seront supprimés.`, () => send({ t: 'space.delete', id: sp.id })) },
  ].filter(Boolean));
}

let lastEditKey = '';

function renderSidebar(side) {
  const st = S.state, sp = activeSpace(), priv = S.private.on, cur = S.current;
  const rt = (cur && S.runtime[String(cur.id)]) || {};
  const hasPage = !!(cur && cur.url) && !S.page;
  const out = [];

  out.push(h('div', { class: 'toolbar' },
    h('div', { class: 'window-buttons-space', 'aria-hidden': 'true' }),
    priv && h('span', { class: 'private-badge', text: 'Privé' }),
    iconBtn('Masquer la barre latérale (⌘ S)', ICON.sidebar, () => send({ t: 'sidebar.toggle' })),
    h('div', { style: { flex: '1' } }),
    iconBtn('Précédent (⌘ [)', ICON.back, () => send({ t: 'nav', dir: 'back' }), !(hasPage && rt.canBack)),
    iconBtn('Suivant (⌘ ])', ICON.fwd, () => send({ t: 'nav', dir: 'forward' }), !(hasPage && rt.canFwd)),
    rt.loading && hasPage
      ? iconBtn('Arrêter le chargement', ICON.close, () => send({ t: 'nav', dir: 'stop' }))
      : iconBtn('Actualiser (⌘ R)', ICON.reload, () => send({ t: 'nav', dir: 'reload' }), !hasPage)));

  const url = cur && cur.url ? cur.url : '';
  const secure = /^https:/i.test(url), insecure = /^http:/i.test(url);
  const blocked = rt.blocked || 0;
  const host = hostOf(url);
  const allowed = !!url && st.settings.blocker_allowlist.includes(host.toLowerCase());
  const blockerOn = st.settings.blocker_enabled && !allowed;
  const shieldTitle = !st.settings.blocker_enabled ? 'Bloqueur désactivé (Paramètres)'
    : allowed ? `Bloqueur désactivé sur ${host} — cliquer pour le réactiver`
    : blocked ? `${blocked} pisteur${blocked > 1 ? 's' : ''} bloqué${blocked > 1 ? 's' : ''} — cliquer pour désactiver sur ce site`
    : 'Aucun pisteur bloqué sur cette page — cliquer pour désactiver sur ce site';
  out.push(h('div', { class: 'url-field', 'data-tuto': 'url', role: 'button', tabindex: '0', 'aria-label': `Rechercher ou saisir une adresse (⌘ L)`, onclick: () => send({ t: 'cmd.open', prefill: url, newTab: false }), onkeydown: (e) => { if (e.key === 'Enter' || e.key === ' ') send({ t: 'cmd.open', prefill: url, newTab: false }); } },
    h('span', { style: { color: 'var(--text-muted)', display: 'grid' } }, icon(secure ? ICON.lock : ICON.search, 15, 2)),
    insecure && h('span', { class: 'insecure', text: 'Non sécurisé' }),
    h('span', { class: 'url-text ellipsis' + (url ? '' : ' placeholder'), text: url ? prettyUrl(url) : 'Rechercher ou saisir une URL' }),
    url && /^https?:/.test(url) && h('button', { class: 'shield' + (blockerOn ? (blocked ? '' : ' off') : ' disabled'), 'data-tuto': 'shield', title: shieldTitle, 'aria-label': shieldTitle, onclick: (e) => { e.stopPropagation(); if (st.settings.blocker_enabled) send({ t: 'blocker.site' }); else send({ t: 'page.open', page: 'settings', section: 'privacy' }); } },
      icon(blockerOn ? ICON.shield : ICON.shieldOff, 15, 1.9), blockerOn && blocked ? String(blocked) : '')));

  const favs = st.favorites.map((f, i) => h('button', { class: 'fav', 'aria-label': f.title, title: f.title, onclick: () => send({ t: 'open', url: f.url }), oncontextmenu: (e) => { e.preventDefault(); favMenu(f, i, e); } }, monogram(favMono(f))));
  if (favs.length < 8) {
    favs.push(h('button', { class: 'fav fav-add', title: url ? 'Ajouter la page actuelle aux favoris (⌘ D)' : 'Ouvrez une page puis cliquez ici pour l’ajouter aux favoris', 'aria-label': 'Ajouter aux favoris', disabled: !url || priv, onclick: () => send({ t: 'fav.add' }) }, icon(ICON.plus, 16, 2)));
  }
  out.push(h('nav', { class: 'favorites', 'data-tuto': 'favorites', 'aria-label': 'Favoris' }, favs));

  const list = [];
  if (!priv) {
    list.push(h('div', { class: 'section-label' }, h('span', { class: 'ellipsis', style: { flex: '1' }, text: `${sp.name} · Épinglés` }),
      h('button', { class: 'link', title: 'Nouveau dossier (⌘ ⇧ D)', text: '+ Dossier', onclick: () => send({ t: 'folder.new' }) })));
    if (!sp.folders.length) {
      list.push(h('div', { class: 'empty-hint', text: 'Rangez vos sites dans des dossiers : clic droit sur un onglet › Épingler dans un dossier.' }));
    }
    for (const f of sp.folders) {
      const row = h('button', { class: 'folder-row', 'aria-expanded': String(f.open), onclick: () => send({ t: 'folder.toggle', id: f.id }), oncontextmenu: (e) => { e.preventDefault(); folderMenu(f, e); } },
        h('span', { class: 'chevron', style: { display: 'grid' } }, icon(ICON.chevron, 12, 2.4)),
        folderIcon(),
        h('span', { class: 'ellipsis folder-name', style: { flex: '1' }, text: f.name }),
        st.settings.show_folder_counts && h('span', { class: 'folder-badge', text: String(f.sites.length) }));
      const kids = f.open && h('div', { class: 'folder-children' },
        f.sites.length ? f.sites.map((site) => h('button', { class: 'child-row', 'data-site': site.id, title: site.url, onclick: () => send({ t: 'site.open', id: site.id }), oncontextmenu: (e) => { e.preventDefault(); siteMenu(site, e); } }, monogram(monoFor(site.url), true), h('span', { class: 'ellipsis site-name', text: site.title || prettyUrl(site.url) })))
          : h('div', { class: 'empty-hint', style: { padding: '4px 8px' }, text: 'Dossier vide' }));
      list.push(h('div', { 'data-folder': f.id, vars: { '--folder': `var(--folder-${f.color})` } }, row, kids));
    }
  } else {
    const [state, text] = torLine();
    list.push(h('div', { class: 'tor-status' }, h('span', { class: 'status-dot ' + (state === 'ready' ? '' : state) }), h('span', { class: 'ellipsis', text }),
      state === 'ready' && h('button', { class: 'link', text: 'Nouveau circuit', title: '⌘ ⇧ L', onclick: () => send({ t: 'tor.newcircuit' }) })));
  }

  const tabs = priv ? S.private.tabs : sp.tabs;
  const split = S.split || [];
  list.push(h('div', { class: 'section-label', style: { marginTop: '6px' } },
    h('span', { text: priv ? 'Onglets privés' : "Aujourd'hui" }), h('span', { class: 'rule' }),
    tabs.length > 0 && !priv && h('button', { class: 'link', text: 'Effacer', title: "Ranger les onglets du jour dans l'archive", onclick: () => send({ t: 'tabs.clear' }) })));
  for (const t of tabs) {
    const r = S.runtime[String(t.id)] || {};
    const title = t.title || (t.url ? prettyUrl(t.url) : 'Nouvel onglet');
    const current = t.id === S.activeTab && !S.page;
    list.push(h('div', { class: 'tab-row' + (r.loading ? ' loading' : '') + (split.includes(t.id) ? ' in-split' : ''), role: 'button', tabindex: '0', title: t.url || 'Nouvel onglet', 'aria-current': String(current),
      onclick: () => send({ t: 'tab.activate', id: t.id }), onkeydown: (e) => { if (e.key === 'Enter') send({ t: 'tab.activate', id: t.id }); },
      onauxclick: (e) => { if (e.button === 1) send({ t: 'tab.close', id: t.id }); },
      oncontextmenu: (e) => { e.preventDefault(); tabMenu(t, e); } },
      t.url ? monogram(monoFor(t.url), true) : h('span', { style: { display: 'grid', color: 'var(--icon)' } }, icon(ICON.search, 16, 2)),
      h('span', { class: 'tab-title ellipsis', text: title }),
      split.includes(t.id) && h('span', { class: 'split-badge', title: 'Écran partagé', 'aria-label': 'Écran partagé' }, icon(ICON.split, 12, 2)),
      h('button', { class: 'close', 'aria-label': "Fermer l'onglet", title: 'Fermer (⌘ W)', onclick: (e) => { e.stopPropagation(); send({ t: 'tab.close', id: t.id }); } }, icon(ICON.close, 13, 2))));
  }
  list.push(h('button', { class: 'tab-row', style: { color: 'var(--icon)' }, onclick: () => send({ t: 'cmd.open', newTab: true }) },
    h('span', { style: { display: 'grid', color: 'var(--accent-ink)' } }, icon(ICON.plus, 18, 2)),
    h('span', { style: { flex: '1' }, text: priv ? 'Nouvel onglet privé' : 'Nouvel onglet' }), h('span', { class: 'cmd-hint', text: cmdKey() })));
  out.push(h('section', { class: 'site-list', 'data-tuto': 'list', 'aria-label': 'Liste des sites' }, list));

  if (S.toast) out.push(h('div', { class: 'toast', role: 'status', text: S.toast }));
  if (priv) out.push(h('button', { class: 'btn btn-danger btn-outline leave-private', text: 'Quitter la session privée', title: 'Tout effacer (⌘ ⇧ W)', onclick: () => send({ t: 'private.quit' }) }));

  const pageKind = S.page && S.page.kind;
  out.push(h('div', { class: 'space-bar', 'data-tuto': 'spaces' },
    h('div', { class: 'space-list' },
      st.spaces.map((s, i) => h('button', { class: 'space-btn', 'aria-pressed': String(!priv && s.id === sp.id), 'aria-label': `Espace ${s.name}`, title: `${s.name} (⌘ ${i + 1}) — clic droit pour modifier`, onclick: () => send({ t: 'space.switch', id: s.id }), oncontextmenu: (e) => { e.preventDefault(); spaceMenu(s, e); } }, icon(SPACE_ICONS[s.icon] || ICON.globe))),
      h('button', { class: 'space-btn', 'aria-label': 'Nouvel espace', title: 'Nouvel espace', onclick: () => send({ t: 'space.new' }) }, icon(ICON.plus, 16, 2))),
    h('div', { style: { flex: '1' } }),
    h('button', { class: 'space-btn', 'data-tuto': 'theme', 'aria-pressed': String(S.popup.kind === 'theme'), 'aria-label': "Thème de l'espace", title: "Thème de l'espace (⌘ ⇧ K)", onclick: () => send({ t: 'theme.toggle' }) }, icon(ICON.palette)),
    h('button', { class: 'space-btn', 'data-tuto': 'library', 'aria-pressed': String(pageKind === 'library' || pageKind === 'board'), 'aria-label': 'Bibliothèque', title: 'Bibliothèque : téléchargements, archive, tableaux (⌘ Y)', onclick: () => send(pageKind === 'library' ? { t: 'page.close' } : { t: 'page.open', page: 'library', tab: 'downloads' }) }, icon(ICON.library)),
    h('button', { class: 'space-btn', 'data-tuto': 'private', 'aria-pressed': String(priv), 'aria-label': 'Session privée', title: 'Session privée via Tor (⌘ ⇧ N)', onclick: () => send({ t: 'private.toggle' }) }, icon(ICON.mask, 18)),
    h('button', { class: 'space-btn', 'data-tuto': 'settings', 'aria-pressed': String(pageKind === 'settings'), 'aria-label': 'Paramètres', title: 'Paramètres (⌘ ,)', onclick: () => send(pageKind === 'settings' ? { t: 'page.close' } : { t: 'page.open', page: 'settings' }) }, icon(ICON.gear))));

  side.replaceChildren(...out);

  // Nouveau dossier ou nouvel espace : on propose tout de suite de le nommer (une seule fois).
  const editKey = S.editing ? S.editing.kind + ':' + S.editing.id : '';
  if (!editKey || editKey === lastEditKey) return;
  lastEditKey = editKey;
  if (S.editing.kind === 'folder') {
    const f = sp.folders.find((x) => x.id === S.editing.id);
    if (f) startRename(`[data-folder="${f.id}"] .folder-name`, f.name, (name) => send({ t: 'folder.rename', id: f.id, name }));
  } else if (S.editing.kind === 'space') {
    const s = st.spaces.find((x) => x.id === S.editing.id);
    if (s) promptText("Nom du nouvel espace", s.name, (name) => send({ t: 'space.rename', id: s.id, name }));
  }
}
