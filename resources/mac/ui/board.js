/* Tableau créatif (DA §12.4) : toile pointillée infinie, notes, textes, liens, images, flèches.
 * Outils en bas au centre, zoom en bas à gauche, mini barre d'actions au-dessus de l'objet choisi.
 * Les modifications sont enregistrées par Rust (board.save) 400 ms après la dernière action. */
'use strict';

const NOTE_COLORS = [['yellow', '#FFE38A', 'Jaune'], ['pink', '#FFC9D8', 'Rose'], ['blue', '#CFE3FF', 'Bleu'], ['green', '#CFF2D9', 'Vert']];
const BOARD_TOOLS = [
  ['select', ICON.cursor, 'Sélection (V)', 'v'], ['note', ICON.note, 'Note (N)', 'n'], ['text', ICON.text, 'Texte (T)', 't'],
  ['link', ICON.link, 'Lien (L)', 'l'], ['image', ICON.image, 'Image (I)', 'i'], ['arrow', ICON.arrow, 'Flèche entre deux objets (A)', 'a'],
];
const ITEM_DEFAULTS = { note: [200, 160], text: [260, 60], link: [260, 72], image: [320, 220] };

let boardEditor = null;

function renderBoard(root, page) {
  const board = S.state.boards.find((b) => b.id === page.id);
  if (!board) {
    root.replaceChildren(pageHeader('Tableau introuvable', 'Il a peut-être été supprimé.'));
    return;
  }
  if (!boardEditor || boardEditor.id !== board.id || !root.contains(boardEditor.el)) {
    boardEditor = new BoardEditor(board);
    root.replaceChildren(boardEditor.el);
    boardEditor.fit();
  } else {
    boardEditor.refresh(board);
  }
}

function leaveBoard() {
  if (boardEditor) { boardEditor.flush(); boardEditor = null; }
}

class BoardEditor {
  constructor(board) {
    this.id = board.id;
    this.board = JSON.parse(JSON.stringify(board));
    this.tool = 'select';
    this.selected = null;       // id d'objet
    this.selectedArrow = null;  // index de flèche
    this.arrowFrom = null;
    this.editing = null;
    this.zoom = 1; this.panX = 0; this.panY = 0;
    this.saveTimer = null;
    this.dirty = false;

    this.nameEl = h('input', { class: 'board-name', type: 'text', value: board.name, maxlength: '60', 'aria-label': 'Nom du tableau',
      onkeydown: (e) => { e.stopPropagation(); if (e.key === 'Enter' || e.key === 'Escape') e.target.blur(); },
      onchange: (e) => { const v = e.target.value.trim(); if (v) send({ t: 'board.rename', id: this.id, name: v }); } });
    this.world = h('div', { class: 'board-world' });
    this.svg = document.createElementNS(SVGNS, 'svg');
    this.svg.setAttribute('class', 'board-arrows');
    this.world.append(this.svg);
    this.selBar = h('div', { class: 'board-selbar', hidden: true });
    this.canvas = h('div', { class: 'board-canvas easel-canvas', tabindex: '0' }, this.world, this.selBar);
    this.fileInput = h('input', { type: 'file', accept: 'image/*', hidden: true, onchange: (e) => this.addImageFiles(e.target.files, this.pendingPoint) });
    this.toolbar = h('div', { class: 'board-tools', role: 'toolbar', 'aria-label': 'Outils' });
    this.zoomLabel = h('span', { class: 'board-zoom-value' });
    const zoomBar = h('div', { class: 'board-zoom' },
      iconBtn('Zoom arrière', ICON.minus, () => this.zoomBy(1 / 1.2)),
      this.zoomLabel,
      iconBtn('Zoom avant', ICON.plus, () => this.zoomBy(1.2)),
      h('button', { class: 'btn', text: 'Ajuster', onclick: () => this.fit() }));
    this.el = h('div', { class: 'board-page' },
      h('header', { class: 'page-head board-head' },
        h('button', { class: 'btn btn-outline page-back', title: 'Retour (Échap)', onclick: () => { this.flush(); send({ t: 'page.close' }); } }, icon(ICON.back, 15, 2), 'Retour'),
        this.nameEl,
        h('div', { style: { flex: '1' } }),
        h('span', { class: 'row-desc board-hint', text: 'Double-clic pour écrire · molette pour se déplacer · ⌘ + molette pour zoomer · coller une image ou un lien' }),
        h('button', { class: 'btn btn-outline', text: 'Ajouter la page actuelle', disabled: !(S.current && S.current.url && /^https?:/.test(S.current.url)), onclick: () => this.addCurrentPage() }),
        h('button', { class: 'btn btn-outline', text: 'Bibliothèque', onclick: () => { this.flush(); send({ t: 'page.open', page: 'library', tab: 'boards' }); } }),
        iconBtn('Supprimer le tableau', ICON.trash, () => confirmThen(`Supprimer le tableau « ${this.board.name} » ?`, () => send({ t: 'board.delete', id: this.id })))),
      h('div', { class: 'board-stage' }, this.canvas, this.toolbar, zoomBar, this.fileInput));
    this.bindEvents();
    this.renderTools();
    this.render();
  }

  refresh(board) {
    // L'état local fait foi pendant l'édition ; on ne reprend que le nom.
    if (!this.dirty && !this.editing) this.board = JSON.parse(JSON.stringify(board));
    this.board.name = board.name;
    if (document.activeElement !== this.nameEl) this.nameEl.value = board.name;
    // Pendant la saisie d'une note, on ne redessine pas (le texte en cours serait perdu).
    if (!this.editing) this.render();
  }

  // — Coordonnées —
  toWorld(clientX, clientY) {
    const r = this.canvas.getBoundingClientRect();
    return { x: (clientX - r.left - this.panX) / this.zoom, y: (clientY - r.top - this.panY) / this.zoom };
  }
  centerWorld() {
    const r = this.canvas.getBoundingClientRect();
    return this.toWorld(r.left + r.width / 2, r.top + r.height / 2);
  }
  item(id) { return this.board.items.find((i) => i.id === id); }
  nextId() { return Math.max(0, ...this.board.items.map((i) => i.id)) + 1; }

  // — Enregistrement —
  save() {
    this.dirty = true;
    clearTimeout(this.saveTimer);
    this.saveTimer = setTimeout(() => this.flush(), 400);
  }
  flush() {
    clearTimeout(this.saveTimer);
    if (!this.dirty) return;
    this.dirty = false;
    send({ t: 'board.save', board: this.board });
  }

  // — Ajouts —
  add(kind, x, y, extra) {
    const [w, hgt] = ITEM_DEFAULTS[kind];
    const it = Object.assign({ id: this.nextId(), kind, x: Math.round(x - w / 2), y: Math.round(y - hgt / 2), w, h: hgt, color: kind === 'note' ? 'yellow' : '', text: '', url: '', src: '' }, extra || {});
    this.board.items.push(it);
    this.selected = it.id;
    this.selectedArrow = null;
    this.tool = 'select';
    this.renderTools();
    this.render();
    this.save();
    return it;
  }

  addCurrentPage() {
    const c = this.centerWorld();
    this.add('link', c.x, c.y, { url: S.current.url, text: S.current.title || prettyUrl(S.current.url) });
  }

  addLink(point) {
    promptText('Adresse du lien', 'https://', (value) => {
      const url = /^https?:\/\//i.test(value) ? value : 'https://' + value;
      if (!parseUrl(url)) return;
      this.add('link', point.x, point.y, { url, text: prettyUrl(url) });
    });
  }

  addImageFiles(files, point) {
    const file = files && [...files].find((f) => f.type.startsWith('image/'));
    this.fileInput.value = '';
    if (!file) return;
    const reader = new FileReader();
    reader.onload = () => {
      const img = new Image();
      img.onload = () => {
        // Réduit l'image (1600 px max) pour garder un état léger.
        const scale = Math.min(1, 1600 / Math.max(img.width, img.height));
        const c = document.createElement('canvas');
        c.width = Math.round(img.width * scale); c.height = Math.round(img.height * scale);
        c.getContext('2d').drawImage(img, 0, 0, c.width, c.height);
        const src = file.type === 'image/png' && c.width * c.height < 500000 ? c.toDataURL('image/png') : c.toDataURL('image/jpeg', 0.85);
        const p = point || this.centerWorld();
        const w = Math.min(420, c.width), hgt = Math.round(w * c.height / c.width);
        const it = this.add('image', p.x, p.y, { src, text: file.name, w, h: hgt });
        it.x = Math.round(p.x - w / 2); it.y = Math.round(p.y - hgt / 2);
        this.render();
      };
      img.src = reader.result;
    };
    reader.readAsDataURL(file);
  }

  removeSelected() {
    if (this.selected != null) {
      const id = this.selected;
      this.board.items = this.board.items.filter((i) => i.id !== id);
      this.board.arrows = this.board.arrows.filter((a) => a.from !== id && a.to !== id);
      this.selected = null;
    } else if (this.selectedArrow != null) {
      this.board.arrows.splice(this.selectedArrow, 1);
      this.selectedArrow = null;
    } else return;
    this.render();
    this.save();
  }

  duplicateSelected() {
    const it = this.item(this.selected);
    if (!it) return;
    const copy = Object.assign({}, it, { id: this.nextId(), x: it.x + 24, y: it.y + 24 });
    this.board.items.push(copy);
    this.selected = copy.id;
    this.render();
    this.save();
  }

  // — Vue —
  zoomBy(factor, clientX, clientY) {
    const r = this.canvas.getBoundingClientRect();
    const cx = clientX != null ? clientX - r.left : r.width / 2, cy = clientY != null ? clientY - r.top : r.height / 2;
    const z = Math.max(0.2, Math.min(3, this.zoom * factor));
    this.panX = cx - (cx - this.panX) * (z / this.zoom);
    this.panY = cy - (cy - this.panY) * (z / this.zoom);
    this.zoom = z;
    this.applyView();
  }

  fit() {
    const r = this.canvas.getBoundingClientRect();
    if (!r.width) { requestAnimationFrame(() => this.fit()); return; }
    const items = this.board.items;
    if (!items.length) { this.zoom = 1; this.panX = r.width / 2; this.panY = r.height / 2; this.applyView(); return; }
    const minX = Math.min(...items.map((i) => i.x)), minY = Math.min(...items.map((i) => i.y));
    const maxX = Math.max(...items.map((i) => i.x + i.w)), maxY = Math.max(...items.map((i) => i.y + i.h));
    const z = Math.max(0.2, Math.min(1, Math.min((r.width - 120) / (maxX - minX || 1), (r.height - 160) / (maxY - minY || 1))));
    this.zoom = z;
    this.panX = r.width / 2 - ((minX + maxX) / 2) * z;
    this.panY = r.height / 2 - ((minY + maxY) / 2) * z;
    this.applyView();
  }

  applyView() {
    this.world.style.transform = `translate(${this.panX}px, ${this.panY}px) scale(${this.zoom})`;
    this.canvas.style.backgroundSize = `${22 * this.zoom}px ${22 * this.zoom}px`;
    this.canvas.style.backgroundPosition = `${this.panX}px ${this.panY}px`;
    this.zoomLabel.textContent = Math.round(this.zoom * 100) + ' %';
    this.placeSelBar();
  }

  renderTools() {
    this.toolbar.replaceChildren(...BOARD_TOOLS.map(([key, path, label]) => h('button', { class: 'icon-btn board-tool', 'aria-pressed': String(this.tool === key), 'aria-label': label, title: label, onclick: () => {
      this.tool = key;
      this.arrowFrom = null;
      this.renderTools();
      this.canvas.dataset.tool = key;
    } }, icon(path))));
    this.canvas.dataset.tool = this.tool;
  }

  render() {
    const nodes = this.board.items.map((it) => this.renderItem(it));
    this.world.replaceChildren(this.svg, ...nodes);
    this.renderArrows();
    this.applyView();
  }

  renderItem(it) {
    const selected = it.id === this.selected;
    const el = h('div', { class: `board-item kind-${it.kind}` + (selected ? ' selected' : '') + (this.arrowFrom === it.id ? ' arrow-from' : ''), 'data-id': it.id,
      style: { left: it.x + 'px', top: it.y + 'px', width: it.w + 'px', height: it.h + 'px' } });
    if (it.kind === 'note') {
      const color = (NOTE_COLORS.find((c) => c[0] === it.color) || NOTE_COLORS[0])[1];
      el.append(h('div', { class: 'easel-note board-note', style: { background: color, transform: 'none' }, text: it.text, 'data-placeholder': 'Double-clic pour écrire' }));
    } else if (it.kind === 'text') {
      el.append(h('div', { class: 'board-text', text: it.text, 'data-placeholder': 'Texte' }));
    } else if (it.kind === 'link') {
      el.append(h('div', { class: 'board-link', title: it.url + ' — double-clic pour ouvrir' }, monogram(monoFor(it.url)),
        h('div', { style: { minWidth: '0', flex: '1' } }, h('div', { class: 'row-label ellipsis', text: it.text || prettyUrl(it.url) }), h('div', { class: 'row-desc ellipsis', text: hostOf(it.url) }))));
    } else if (it.kind === 'image') {
      el.append(h('img', { src: it.src, alt: it.text || 'Image', draggable: 'false' }));
    }
    if (selected) el.append(h('span', { class: 'board-resize', 'data-resize': '1', 'aria-hidden': 'true' }));
    return el;
  }

  renderArrows() {
    const ns = SVGNS;
    this.svg.replaceChildren();
    const defs = document.createElementNS(ns, 'defs');
    const marker = document.createElementNS(ns, 'marker');
    for (const [k, v] of Object.entries({ id: 'arrowhead', viewBox: '0 0 10 10', refX: '9', refY: '5', markerWidth: '8', markerHeight: '8', orient: 'auto-start-reverse' })) marker.setAttribute(k, v);
    const tip = document.createElementNS(ns, 'path');
    tip.setAttribute('d', 'M0 0L10 5L0 10z');
    tip.setAttribute('fill', 'currentColor');
    marker.append(tip);
    defs.append(marker);
    this.svg.append(defs);
    this.board.arrows.forEach((a, index) => {
      const A = this.item(a.from), B = this.item(a.to);
      if (!A || !B) return;
      const [x1, y1] = edgePoint(A, B), [x2, y2] = edgePoint(B, A);
      const g = document.createElementNS(ns, 'g');
      g.setAttribute('class', 'board-arrow' + (index === this.selectedArrow ? ' selected' : ''));
      const hit = document.createElementNS(ns, 'line');
      const line = document.createElementNS(ns, 'line');
      for (const l of [hit, line]) { l.setAttribute('x1', x1); l.setAttribute('y1', y1); l.setAttribute('x2', x2); l.setAttribute('y2', y2); }
      hit.setAttribute('class', 'arrow-hit');
      line.setAttribute('class', 'arrow-line');
      line.setAttribute('marker-end', 'url(#arrowhead)');
      hit.addEventListener('pointerdown', (e) => { e.stopPropagation(); this.selected = null; this.selectedArrow = index; this.render(); });
      g.append(line, hit);
      this.svg.append(g);
    });
  }

  placeSelBar() {
    const it = this.item(this.selected);
    if (!it || this.editing) { this.selBar.hidden = true; return; }
    const actions = [];
    if (it.kind === 'note') for (const [key, hex, name] of NOTE_COLORS) {
      actions.push(h('button', { class: 'swatch', title: name, 'aria-label': name, 'aria-pressed': String(it.color === key), style: { width: '20px', height: '20px', background: hex }, onclick: () => { it.color = key; this.render(); this.save(); } }));
    }
    if (it.kind === 'note' || it.kind === 'text' || it.kind === 'link') actions.push(iconBtn(it.kind === 'link' ? 'Renommer' : 'Écrire', ICON.edit, () => it.kind === 'link' ? promptText('Titre du lien', it.text, (v) => { it.text = v; this.render(); this.save(); }) : this.startEdit(it.id)));
    if (it.kind === 'link') actions.push(iconBtn('Ouvrir dans un nouvel onglet', ICON.external, () => send({ t: 'open', url: it.url, newTab: true })));
    actions.push(iconBtn('Relier par une flèche', ICON.arrow, () => { this.tool = 'arrow'; this.arrowFrom = it.id; this.renderTools(); this.render(); }));
    actions.push(iconBtn('Dupliquer', ICON.duplicate, () => this.duplicateSelected()));
    actions.push(iconBtn('Supprimer (⌫)', ICON.trash, () => this.removeSelected()));
    this.selBar.replaceChildren(...actions);
    this.selBar.hidden = false;
    const x = it.x * this.zoom + this.panX + (it.w * this.zoom) / 2;
    const y = it.y * this.zoom + this.panY;
    this.selBar.style.left = x + 'px';
    this.selBar.style.top = Math.max(8, y - 48) + 'px';
  }

  startEdit(id) {
    const it = this.item(id);
    if (!it || (it.kind !== 'note' && it.kind !== 'text')) return;
    this.editing = id;
    this.selected = id;
    const el = this.world.querySelector(`[data-id="${id}"] .board-note, [data-id="${id}"] .board-text`);
    if (!el) return;
    el.contentEditable = 'plaintext-only';
    el.focus();
    const range = document.createRange();
    range.selectNodeContents(el);
    range.collapse(false);
    const sel = getSelection();
    sel.removeAllRanges();
    sel.addRange(range);
    this.selBar.hidden = true;
    const finish = () => {
      el.removeEventListener('blur', finish);
      el.contentEditable = 'false';
      it.text = el.innerText.replace(/\n$/, '').slice(0, 20000);
      this.editing = null;
      this.render();
      this.save();
    };
    el.addEventListener('blur', finish);
    el.addEventListener('keydown', (e) => {
      e.stopPropagation();
      if (e.key === 'Escape') { e.preventDefault(); el.blur(); }
    });
  }

  // — Événements —
  bindEvents() {
    let drag = null;
    this.canvas.addEventListener('pointerdown', (e) => {
      if (e.button !== 0 || this.editing) return;
      this.canvas.focus();
      const itemEl = e.target.closest('.board-item');
      const p = this.toWorld(e.clientX, e.clientY);
      if (itemEl) {
        const id = Number(itemEl.dataset.id);
        if (this.tool === 'arrow') {
          if (this.arrowFrom == null) { this.arrowFrom = id; this.render(); }
          else if (this.arrowFrom !== id) {
            if (!this.board.arrows.some((a) => a.from === this.arrowFrom && a.to === id)) this.board.arrows.push({ from: this.arrowFrom, to: id });
            this.arrowFrom = null;
            this.tool = 'select';
            this.renderTools();
            this.render();
            this.save();
          }
          return;
        }
        this.selected = id;
        this.selectedArrow = null;
        const it = this.item(id);
        drag = { mode: e.target.dataset.resize ? 'resize' : 'move', id, start: p, orig: { x: it.x, y: it.y, w: it.w, h: it.h }, moved: false };
        this.canvas.setPointerCapture(e.pointerId);
        this.render();
        return;
      }
      // Toile vide
      if (this.tool === 'note' || this.tool === 'text') { this.add(this.tool, p.x, p.y); this.startEdit(this.selected); return; }
      if (this.tool === 'link') { this.addLink(p); return; }
      if (this.tool === 'image') { this.pendingPoint = p; this.fileInput.click(); return; }
      if (this.tool === 'arrow') { this.arrowFrom = null; this.render(); return; }
      this.selected = null;
      this.selectedArrow = null;
      drag = { mode: 'pan', sx: e.clientX, sy: e.clientY, px: this.panX, py: this.panY };
      this.canvas.setPointerCapture(e.pointerId);
      this.canvas.classList.add('panning');
      this.render();
    });
    this.canvas.addEventListener('pointermove', (e) => {
      if (!drag) return;
      if (drag.mode === 'pan') {
        this.panX = drag.px + (e.clientX - drag.sx);
        this.panY = drag.py + (e.clientY - drag.sy);
        this.applyView();
        return;
      }
      const it = this.item(drag.id);
      if (!it) return;
      const p = this.toWorld(e.clientX, e.clientY);
      const dx = p.x - drag.start.x, dy = p.y - drag.start.y;
      if (Math.abs(dx) + Math.abs(dy) > 2) drag.moved = true;
      if (drag.mode === 'move') { it.x = Math.round(drag.orig.x + dx); it.y = Math.round(drag.orig.y + dy); }
      else { it.w = Math.max(60, Math.round(drag.orig.w + dx)); it.h = Math.max(40, Math.round(drag.orig.h + dy)); }
      const el = this.world.querySelector(`[data-id="${it.id}"]`);
      if (el) Object.assign(el.style, { left: it.x + 'px', top: it.y + 'px', width: it.w + 'px', height: it.h + 'px' });
      this.renderArrows();
      this.placeSelBar();
    });
    const end = () => {
      if (drag && drag.mode !== 'pan' && drag.moved) this.save();
      drag = null;
      this.canvas.classList.remove('panning');
    };
    this.canvas.addEventListener('pointerup', end);
    this.canvas.addEventListener('pointercancel', end);
    this.canvas.addEventListener('dblclick', (e) => {
      const itemEl = e.target.closest('.board-item');
      if (!itemEl) {
        const p = this.toWorld(e.clientX, e.clientY);
        this.add('note', p.x, p.y);
        this.startEdit(this.selected);
        return;
      }
      const it = this.item(Number(itemEl.dataset.id));
      if (!it) return;
      if (it.kind === 'link') send({ t: 'open', url: it.url, newTab: true });
      else this.startEdit(it.id);
    });
    this.canvas.addEventListener('wheel', (e) => {
      e.preventDefault();
      if (e.ctrlKey || e.metaKey) this.zoomBy(Math.exp(-e.deltaY / 300), e.clientX, e.clientY);
      else { this.panX -= e.deltaX; this.panY -= e.deltaY; this.applyView(); }
    }, { passive: false });
    this.canvas.addEventListener('keydown', (e) => {
      if (this.editing) return;
      if (e.key === 'Delete' || e.key === 'Backspace') { e.preventDefault(); this.removeSelected(); return; }
      if (e.key === 'Escape') {
        e.preventDefault();
        if (this.selected != null || this.selectedArrow != null || this.arrowFrom != null) { this.selected = null; this.selectedArrow = null; this.arrowFrom = null; this.render(); }
        else { this.flush(); send({ t: 'page.close' }); }
        return;
      }
      if (e.metaKey || e.ctrlKey || e.altKey) return;
      const tool = BOARD_TOOLS.find((t) => t[3] === e.key.toLowerCase());
      if (tool) { this.tool = tool[0]; this.arrowFrom = null; this.renderTools(); }
    });
    this.canvas.addEventListener('paste', (e) => {
      if (this.editing) return;
      const data = e.clipboardData;
      if (!data) return;
      const files = [...data.files].filter((f) => f.type.startsWith('image/'));
      const c = this.centerWorld();
      if (files.length) { e.preventDefault(); this.addImageFiles(files, c); return; }
      const text = data.getData('text/plain').trim();
      if (!text) return;
      e.preventDefault();
      if (/^https?:\/\/\S+$/i.test(text)) this.add('link', c.x, c.y, { url: text, text: prettyUrl(text) });
      else this.add('note', c.x, c.y, { text: text.slice(0, 20000) });
    });
    this.canvas.addEventListener('dragover', (e) => e.preventDefault());
    this.canvas.addEventListener('drop', (e) => {
      e.preventDefault();
      const p = this.toWorld(e.clientX, e.clientY);
      if (e.dataTransfer.files.length) this.addImageFiles(e.dataTransfer.files, p);
      else {
        const url = (e.dataTransfer.getData('text/uri-list') || e.dataTransfer.getData('text/plain')).trim();
        if (/^https?:\/\//i.test(url)) this.add('link', p.x, p.y, { url, text: prettyUrl(url) });
      }
    });
  }
}

/** Point du bord du rectangle A dans la direction du centre de B (pour les flèches). */
function edgePoint(A, B) {
  const ax = A.x + A.w / 2, ay = A.y + A.h / 2, bx = B.x + B.w / 2, by = B.y + B.h / 2;
  const dx = bx - ax, dy = by - ay;
  if (!dx && !dy) return [ax, ay];
  const sx = dx ? (A.w / 2) / Math.abs(dx) : Infinity, sy = dy ? (A.h / 2) / Math.abs(dy) : Infinity;
  const s = Math.min(sx, sy);
  return [ax + dx * s, ay + dy * s];
}
