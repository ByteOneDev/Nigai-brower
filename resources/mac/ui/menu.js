/* Menus contextuels, renommage en place, saisie et confirmation.
 * Tout reste dans la largeur de la barre latérale : une page web superposée ne peut pas les cacher. */
'use strict';

let menuEl = null;
let dialogEl = null;

function closeMenu() {
  if (menuEl) { menuEl.remove(); menuEl = null; }
}

function closeDialog() {
  if (dialogEl) { dialogEl.remove(); dialogEl = null; }
}

/** Affiche un menu à la position de l'événement. items : {label, icon, run, sub, danger, checked, swatch, separator} */
function showMenu(e, items, title) {
  closeMenu();
  const app = document.getElementById('app');
  const x = e.clientX, y = e.clientY;
  const build = (list, heading, parent) => {
    const rows = [];
    if (heading) {
      rows.push(h('button', { class: 'ctx-item ctx-back', onclick: (ev) => { ev.stopPropagation(); render(parent, null, null); } }, h('span', { class: 'ctx-icon' }, icon(ICON.back, 14, 2)), h('span', { class: 'ellipsis', style: { flex: '1', fontWeight: '600' }, text: heading })));
      rows.push(h('div', { class: 'ctx-sep' }));
    }
    for (const it of list) {
      if (it.separator) { rows.push(h('div', { class: 'ctx-sep' })); continue; }
      const lead = it.swatch
        ? h('span', { class: 'ctx-swatch', style: { background: it.swatch } })
        : h('span', { class: 'ctx-icon' }, it.icon ? icon(it.icon, 14, 1.9) : '');
      rows.push(h('button', {
        class: 'ctx-item' + (it.danger ? ' danger' : ''), role: 'menuitem',
        onclick: (ev) => {
          ev.stopPropagation();
          if (it.sub) { render(it.sub, it.label, list); return; }
          closeMenu();
          it.run && it.run();
        },
      }, lead, h('span', { class: 'ellipsis', style: { flex: '1' }, text: it.label }),
        it.checked ? h('span', { class: 'ctx-check' }, icon('M5 12l5 5 9-10', 14, 2.2)) : null,
        it.sub ? h('span', { class: 'ctx-icon' }, icon(ICON.chevron, 12, 2.2)) : null));
    }
    return rows;
  };
  const render = (list, heading, parent) => {
    menuEl.replaceChildren(...(title && !heading ? [h('div', { class: 'ctx-title', text: title })] : []), ...build(list, heading, parent));
    // Reste dans la barre latérale et dans la fenêtre.
    const w = menuEl.offsetWidth, hgt = menuEl.offsetHeight;
    const maxX = Math.max(8, Math.min(innerWidth, 312) - w - 4);
    menuEl.style.left = Math.max(8, Math.min(x, maxX)) + 'px';
    menuEl.style.top = Math.max(8, Math.min(y, innerHeight - hgt - 8)) + 'px';
    const first = menuEl.querySelector('.ctx-item');
    if (first) first.focus();
  };
  menuEl = h('div', { class: 'ctx-menu', role: 'menu', onkeydown: (ev) => {
    const items = [...menuEl.querySelectorAll('.ctx-item')];
    const i = items.indexOf(document.activeElement);
    if (ev.key === 'Escape') { ev.stopPropagation(); closeMenu(); }
    else if (ev.key === 'ArrowDown') { ev.preventDefault(); (items[i + 1] || items[0]).focus(); }
    else if (ev.key === 'ArrowUp') { ev.preventDefault(); (items[i - 1] || items[items.length - 1]).focus(); }
  } });
  app.append(menuEl);
  render(items, null, null);
}

document.addEventListener('pointerdown', (e) => {
  if (menuEl && !menuEl.contains(e.target)) closeMenu();
}, true);
addEventListener('blur', closeMenu);

/** Remplace le texte ciblé par un champ ; Entrée valide, Échap annule. */
function startRename(selector, value, onCommit) {
  const target = document.querySelector(selector);
  if (!target) return;
  const input = h('input', { class: 'inline-rename', type: 'text', value, maxlength: '60', spellcheck: 'false',
    onclick: (e) => e.stopPropagation(), onpointerdown: (e) => e.stopPropagation() });
  let done = false;
  const finish = (commit) => {
    if (done) return;
    done = true;
    const v = input.value.trim();
    input.replaceWith(target);
    if (commit && v && v !== value) onCommit(v);
  };
  input.addEventListener('keydown', (e) => {
    e.stopPropagation();
    if (e.key === 'Enter') { e.preventDefault(); finish(true); }
    else if (e.key === 'Escape') { e.preventDefault(); finish(false); }
  });
  input.addEventListener('blur', () => finish(true));
  target.replaceWith(input);
  input.focus();
  input.select();
}

function dialogShell(children) {
  closeDialog();
  closeMenu();
  dialogEl = h('div', { class: 'side-dialog', role: 'dialog' }, children);
  document.getElementById('app').append(dialogEl);
  return dialogEl;
}

/** Petite boîte de saisie (nom d'espace, de favori…). */
function promptText(title, value, onCommit) {
  const input = h('input', { class: 'dialog-input', type: 'text', value: value || '', maxlength: '60', spellcheck: 'false' });
  const ok = () => { const v = input.value.trim(); closeDialog(); if (v && v !== value) onCommit(v); };
  input.addEventListener('keydown', (e) => {
    e.stopPropagation();
    if (e.key === 'Enter') { e.preventDefault(); ok(); }
    else if (e.key === 'Escape') { e.preventDefault(); closeDialog(); }
  });
  dialogShell([
    h('div', { class: 'dialog-title', text: title }),
    input,
    h('div', { class: 'dialog-actions' },
      h('button', { class: 'btn btn-outline', text: 'Annuler', onclick: closeDialog }),
      h('button', { class: 'btn btn-primary', text: 'Valider', onclick: ok })),
  ]);
  input.focus();
  input.select();
}

/** Confirmation avant une action destructrice. */
function confirmThen(message, run, label) {
  const yes = h('button', { class: 'btn btn-primary btn-danger-fill', text: label || 'Supprimer', onclick: () => { closeDialog(); run(); } });
  dialogShell([
    h('div', { class: 'dialog-title', text: 'Confirmer' }),
    h('p', { class: 'dialog-text', text: message }),
    h('div', { class: 'dialog-actions', onkeydown: (e) => { if (e.key === 'Escape') closeDialog(); } },
      h('button', { class: 'btn btn-outline', text: 'Annuler', onclick: closeDialog }),
      yes),
  ]);
  yes.focus();
}
