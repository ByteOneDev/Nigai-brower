/* Démarrage des deux vues : « chrome » (fenêtre) et « popup » (barre de commande, thème). */
'use strict';

function startChrome(app) {
  app.classList.add('chrome-view');
  app.append(
    h('div', { class: 'frame-wallpaper', 'aria-hidden': 'true' }),
    h('div', { class: 'frame-color', 'aria-hidden': 'true' }),
    h('div', { class: 'frame-texture', 'aria-hidden': 'true' }));
  const side = h('aside', { class: 'sidebar', 'aria-label': 'Barre latérale', onmouseleave: () => { if (S && S.peek) send({ t: 'sidebar.peek', on: false }); } });
  const peekEdge = h('div', { class: 'peek-edge', 'aria-hidden': 'true', onmouseenter: () => send({ t: 'sidebar.peek', on: true }) });
  const cmd = new CmdBar(false);
  const notice = h('div', { class: 'notice', hidden: true });
  const hint = h('div', { class: 'home-hint' });
  const home = h('div', { class: 'home' }, cmd.el, notice, hint);
  const pageRoot = h('div', { class: 'page-root', hidden: true });
  const content = h('main', { class: 'content', id: 'content' }, home, pageRoot);
  app.append(peekEdge, side, content);

  const sendLayout = () => {
    const r = content.getBoundingClientRect();
    send({ t: 'layout', x: r.left, y: r.top, w: r.width, h: r.height, vw: innerWidth, vh: innerHeight });
  };
  new ResizeObserver(sendLayout).observe(content);
  addEventListener('resize', sendLayout);
  matchMedia('(prefers-color-scheme: dark)').addEventListener('change', () => S && render());

  // Échap ferme la page interne (Paramètres, Bibliothèque) quand aucun champ n'est en cours.
  document.addEventListener('keydown', (e) => {
    if (e.key !== 'Escape' || !S || !S.page || e.defaultPrevented) return;
    if (S.page.kind === 'board' || S.page.kind === 'tutorial') return;
    if (dialogEl || menuEl) { closeDialog(); closeMenu(); return; }
    send({ t: 'page.close' });
  });

  let wasHome = false;
  function render() {
    applyTheme(app);
    const page = S.page;
    const fullPage = page && (page.kind === 'library' || page.kind === 'board');
    const hidden = S.state.settings.sidebar_hidden && !S.peek;
    app.toggleAttribute('data-sidebar-hidden', !!(hidden || fullPage));
    app.toggleAttribute('data-peek', !!(S.state.settings.sidebar_hidden && S.peek && !fullPage));
    app.dataset.page = page ? page.kind : '';
    peekEdge.hidden = !(S.state.settings.sidebar_hidden && !fullPage);
    // Pas de redessin pendant un renommage en place : la saisie serait perdue.
    if (!side.querySelector('.inline-rename')) renderSidebar(side);

    const focusedSearch = document.activeElement && document.activeElement.classList.contains('library-search');
    if (page) {
      home.hidden = true;
      pageRoot.hidden = false;
      content.classList.add('page-mode');
      if (page.kind !== 'board') leaveBoard();
      if (page.kind !== 'tutorial') clearTutorialFocus();
      switch (page.kind) {
        case 'settings': renderSettings(pageRoot, page); break;
        case 'library': renderLibrary(pageRoot, page); break;
        case 'board': renderBoard(pageRoot, page); break;
        case 'tutorial': renderTutorial(pageRoot); break;
      }
      if (focusedSearch) {
        const s2 = pageRoot.querySelector('.library-search');
        if (s2) { s2.focus(); s2.setSelectionRange(s2.value.length, s2.value.length); }
      }
      wasHome = false;
    } else {
      leaveBoard();
      clearTutorialFocus();
      pageRoot.hidden = true;
      pageRoot.replaceChildren();
      content.classList.remove('page-mode');
      const isHome = !(S.current && S.current.url);
      home.hidden = !isHome;
      if (isHome) {
        cmd.update();
        const priv = S.private.on;
        if (priv && !S.state.settings.tor_warning_seen) {
          notice.replaceChildren(
            h('h2', { text: 'Session privée via Tor' }),
            h('p', { text: "Tout le trafic de cette session passe par le réseau Tor : votre adresse IP est masquée et rien n'est écrit sur le disque. Les pages se chargent en revanche nettement plus lentement." }),
            h('p', { text: "Tor masque l'adresse, pas tout : pour un anonymat critique, Tor Browser reste la référence." }),
            h('div', { class: 'actions' }, h('button', { class: 'btn btn-primary', text: 'Compris', onclick: () => send({ t: 'settings.set', patch: { torWarningSeen: true } }) })));
          notice.hidden = false;
        } else if (!priv && !S.state.favorites.length && !activeSpace().folders.length) {
          notice.replaceChildren(
            h('h2', { text: 'Votre navigateur est vide, et c’est voulu' }),
            h('p', { text: `Tapez une adresse ci-dessus (${cmdKey()} à tout moment). Ensuite : ⌘ D ajoute la page aux favoris, « + Dossier » range vos sites, et les espaces en bas séparent perso et travail.` }),
            h('div', { class: 'actions' }, h('button', { class: 'btn btn-outline', text: 'Voir le tutoriel', onclick: () => send({ t: 'page.open', page: 'tutorial' }) })));
          notice.hidden = false;
        } else {
          notice.hidden = true;
        }
        hint.textContent = priv ? torLine()[1] + " · plus lent qu'une navigation normale" : '';
        if (!wasHome) cmd.reset('');
        if (!S.popup.kind && !dialogEl && document.activeElement !== cmd.input && !document.activeElement.closest('.sidebar')) cmd.focus(false);
      }
      wasHome = isHome;
    }
    requestAnimationFrame(sendLayout);
  }
  return render;
}

function startPopup(app) {
  app.classList.add('popup-view');
  const cmd = new CmdBar(true);
  const picker = new ThemePicker(app);
  const root = h('div');
  app.append(root);
  new ResizeObserver(() => send({ t: 'popup.size', h: root.getBoundingClientRect().height })).observe(root);
  addEventListener('blur', () => { if (S && S.popup.kind) send({ t: 'popup.close' }); });
  addEventListener('keydown', (e) => { if (e.key === 'Escape') send({ t: 'popup.close' }); });

  let lastKey = '';
  return function render() {
    applyTheme(app);
    const kind = S.popup.kind;
    const key = kind + '|' + S.popup.prefill;
    if (key !== lastKey) {
      lastKey = key;
      if (kind === 'cmd') {
        root.replaceChildren(cmd.el);
        cmd.reset(S.popup.prefill);
        setTimeout(() => cmd.focus(true), 0);
      } else if (kind === 'theme') {
        picker.sel = 0;
        root.replaceChildren(picker.el);
      } else {
        root.replaceChildren();
      }
    }
    if (kind === 'cmd') cmd.update();
    if (kind === 'theme') picker.sync();
  };
}

const appEl = document.getElementById('app');
const render = VIEW === 'popup' ? startPopup(appEl) : startChrome(appEl);
window.nimaigai = Object.freeze({
  receive(msg) {
    if (!msg || msg.t !== 'state') return;
    S = msg;
    render();
  },
});
send({ t: 'ready', view: VIEW });
