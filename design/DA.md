# Direction artistique — Navigateur

Version 1.0 · 15 novembre 2026
Fichiers liés : `navigateur.css` (toutes les valeurs), `index.html` (page de référence fonctionnelle), `textures/grain.png`.

---

## 1. Intention

Un navigateur personnel pour macOS, construit sur Chromium, qui reprend la logique d'Arc (barre latérale, espaces, barre de commande, tableaux créatifs) et le côté sobre et compact de Zen.

Trois idées guident toute l'interface :

1. **Le web prend toute la place.** Pas de barre d'onglets horizontale ni de barre d'outils. Il ne reste qu'une barre latérale et un cadre fin autour du contenu.
2. **Une seule porte d'entrée.** La barre de commande (⌘ T, raccourci modifiable) ouvre tout : sites, onglets, réglages, téléchargements, tableaux, session privée, thème.
3. **La couleur sert à se repérer.** Chaque espace a sa couleur, chaque dossier a la sienne. On sait où on est sans lire.

---

## 2. Principes

- **Calme par défaut.** Fonds neutres, une couleur d'accent par espace, pas d'effets gratuits. La couleur et la texture vivent dans le cadre, jamais dans le contenu des pages.
- **Dossiers façon système d'exploitation.** Des dossiers bien surlignés, comme les étiquettes du Finder : couleur propre, compteur, trait de liaison avec leurs sites.
- **Tout est réglable, rien n'est obligatoire.** Roue chromatique, mode, style du cadre, densité, translucidité, arrondis : chaque réglage a une valeur par défaut propre.
- **Natif d'abord.** Les maquettes sont en HTML, mais tout doit se traduire en SwiftUI/AppKit sans bricolage (voir §14).
- **Lisible au clavier.** Chaque action passe par la barre de commande ou un raccourci, et chaque contrôle est atteignable avec Tab.

---

## 3. Structure de la fenêtre

```
┌──────────────────────────────────────────────────────────────────┐
│ CADRE (couleur de l'espace + texture), marge 8 px               │
│ ┌──────────────┐ ┌─────────────────────────────────────────────┐ │
│ │ BARRE        │ │ ZONE DE CONTENU (page web ou page vide)    │ │
│ │ LATÉRALE     │ │ rayon 14 px, fond neutre                   │ │
│ │ 300 px       │ │                                             │ │
│ │              │ │        ┌───────────────────────────┐       │ │
│ │ outils       │ │        │ BARRE DE COMMANDE ⌘ T     │       │ │
│ │ champ URL    │ │        │ 680 px max, à 120 px du   │       │ │
│ │ favoris 4×2  │ │        │ haut sur une page vide    │       │ │
│ │ dossiers     │ │        └───────────────────────────┘       │ │
│ │ aujourd'hui  │ │                                             │ │
│ │ espaces      │ │                                             │ │
│ └──────────────┘ └─────────────────────────────────────────────┘ │
└──────────────────────────────────────────────────────────────────┘
```

Ordre des couches du cadre, de l'arrière vers l'avant :

1. Fond d'écran du système (seulement si « Cadre translucide » est actif)
2. Couleur du cadre : unie, ou dégradé à 135° si l'espace a 2 ou 3 couleurs
3. Texture (granulé, papier, pointillé, quadrillage, hachures)
4. Barre latérale et zone de contenu

La barre latérale n'a pas de fond propre : elle est posée directement sur le cadre. La zone de contenu est opaque, donc la texture ne touche jamais les pages web.

---

## 4. Couleur

### 4.1 Le système d'accent (roue chromatique)

Chaque espace a 1 à 3 points sur la roue. Pour chaque point :

- **Teinte** = angle depuis le haut, dans le sens horaire (0 à 360°)
- **Saturation** = distance au centre (0 à 100). Au centre, la couleur est presque grise et le cadre devient neutre.

Conversion en couleur :

- Saturation appliquée = `s × 0.9 + 4 %` (évite les couleurs criardes au bord de la roue)
- Luminosité = **54 %** en mode clair, **64 %** en mode sombre
- Le **premier point** est l'accent de l'espace. Les points 2 et 3 servent uniquement au dégradé du cadre.

Couleurs dérivées de l'accent :

| Jeton | Formule | Usage |
|---|---|---|
| `--accent` | `hsl(h, s×0.9+4 %, L)` | espace actif, interrupteurs, curseurs, poignée de la roue |
| `--accent-ink` | accent 80 % + noir (sombre : 75 % + blanc) | texte et pictos teintés, liens |
| `--accent-soft` | accent 14 % sur `--surface-panel` | ligne sélectionnée de la barre de commande, éléments actifs |
| `--frame` | accent 26 % sur `--surface-base` (sombre : 22 %) | couleur du cadre |
| `--on-accent` | `#FFFFFF`, ou `#111216` si la luminance relative de l'accent dépasse 0,32 | texte posé sur l'accent |

Couleurs prédéfinies (teinte / saturation) : Indigo 230/72 · Violet 265/70 · Magenta 315/68 · Corail 10/75 · Ambre 38/85 · Vert 145/60 · Sarcelle 180/70 · Ciel 205/78 · Graphite 220/6.

Thèmes de départ des espaces :

- **Perso** : Corail 22/78 · clair · papier
- **Études** : Indigo 230/72 + Violet 280/58 (dégradé) · clair · granulé
- **Dev** : Vert 150/55 · sombre · quadrillage

### 4.2 Neutres

| Jeton | Clair | Sombre | Rôle |
|---|---|---|---|
| `--surface-base` | `#ECEEF2` | `#0E0F14` | fond du cadre avant la teinte |
| `--surface-card` | `#FAFAFB` | `#13141B` | zone de contenu |
| `--surface-panel` | `#FFFFFF` | `#1A1C25` | barre de commande, popovers, cartes |
| `--surface-chip` | blanc 60 % | blanc 7 % | champ URL et favoris posés sur le cadre |
| `--surface-kbd` | `#F1F2F5` | `#262935` | touches, segments, fonds d'icône |
| `--line` | `#E6E8EE` | `#272A36` | bordures, séparateurs de panneaux |
| `--separator` | encre 12 % | blanc 10 % | filets dans la barre latérale |
| `--text` | `#15161A` | `#ECEDF3` | texte principal |
| `--text-muted` | `#545966` | `#A3A7B7` | texte secondaire, étiquettes |
| `--icon` | `#3A3E49` | `#C9CBD6` | pictos |
| `--icon-dim` | `#8C909B` | `#6E7284` | actions désactivées |

### 4.3 Session privée

- Toujours sombre, quel que soit le réglage du mode
- Une seule couleur : **Lavande `#9A8CFF`** par défaut. Autres choix : Menthe `#3FC2B2`, Ambre `#E8A93C`, Rose `#F06A8A`, Ciel `#6FA8FF`, Acier `#A3A7B7`
- Cadre : accent 14 % sur `#0B0C11`, donc plus sombre et moins teinté qu'un espace normal
- Texte sur l'accent : `#0E0F14`
- Badge « Privé » à côté des feux de la fenêtre ; bouton « Quitter la session privée » en rouge clair `#FF9B9B`

### 4.4 Dossiers

Chaque dossier a sa couleur, choisie dans cette palette : Bleu `#3A6FF0` · Ambre `#D97A0B` · Vert `#2E9E62` · Rose framboise `#D9467A` · Sarcelle `#2BB3A3` · Or `#E3A23B` · Rose `#E26D8C` · Violet `#7C5CF0`.

| Élément | Formule |
|---|---|
| fond de la ligne fermée | couleur 13 % sur transparent |
| fond de la ligne ouverte | couleur 24 % sur transparent |
| icône, partie arrière | couleur pure |
| icône, face avant | couleur 70 % + blanc |
| pastille compteur (clair) | couleur 30 % + blanc, texte `#1D1F26` |
| pastille compteur (sombre) | couleur 40 % + `--surface-panel`, texte `--text` |
| trait de liaison des sites | 2 px, couleur 55 % |

### 4.5 Sémantique

- Succès / connecté : `#3DD68C`, halo 16 %
- Danger : `#B42318` sur fond clair, `#FF9B9B` sur fond sombre
- Feux de fenêtre : `#FF5F57` `#FEBC2E` `#28C840`
- Notes du tableau créatif : jaune `#FFE38A`, rose `#FFC9D8`

### 4.6 Couleur automatique

Option dans Paramètres › Apparence, activée par défaut et désactivable : quand un favori ou un site épinglé est ouvert, le cadre prend la couleur dominante de son icône (mélangée à 30 % dans `--surface-base`). Sans site épinglé ouvert, c'est le thème de l'espace qui s'applique.

---

## 5. Cadre : textures et translucidité

Six styles, réglables par espace, avec un curseur « Intensité du motif » de 0 à 100 % (45 % par défaut).

| Style | Rendu | Opacité = intensité × |
|---|---|---|
| Lisse | aucun motif | 0 |
| Granulé | bruit fin, `grain.png` en tuiles de 180 px | 0,9 |
| Papier | le même bruit en double couche, 420 px + 150 px décalés : grain irrégulier | 0,8 |
| Pointillé | points de 1 px, pas de 14 px | 0,22 |
| Quadrillage | lignes de 1 px, pas de 24 px | 0,12 |
| Hachures | lignes de 1 px à 135°, pas de 9 px | 0,14 |

La couleur du motif suit le mode : `#1A1C2A` en clair, `#FFFFFF` en sombre.

**Cadre translucide** (désactivé par défaut) : la couleur du cadre passe à 74 % d'opacité avec un flou d'arrière-plan de 40 px et une saturation × 1,4. Le fond d'écran du Mac transparaît, flouté.

---

## 6. Typographie

- **Interface** : Inter (dans l'app native : SF Pro, très proche ; garder Inter si on veut un rendu identique aux maquettes)
- **Titres de pages** : Space Grotesk 600, interlettrage −0,02 em
- **Valeurs techniques** (hexadécimal, chemins) : police à chasse fixe du système (SF Mono)
- **Notes manuscrites** (tableau créatif uniquement) : Caveat

| Jeton | Taille | Usage |
|---|---|---|
| `--text-2xs` | 11 px | étiquettes de section, en capitales, interlettrage 0,06 em, 600 ; pastilles |
| `--text-xs` | 12 px | métadonnées, raccourcis, légendes |
| `--text-sm` | 12,5 px | descriptions de réglages |
| `--text-base` | 13,5 px | texte d'interface par défaut |
| `--text-md` | 14,5 px | titres de cartes |
| `--text-lg` | 15 px | titres de sections |
| `--text-xl` | 17 px | champ de la barre de commande |
| `--text-3xl` | 28 px | titre de la page Paramètres |
| `--text-4xl` | 34 px | titre de la page Bibliothèque |

Graisses : 400 texte courant · 500 lignes de liste · 600 titres, boutons, éléments actifs · 700 pastilles et monogrammes.

---

## 7. Espacements et dimensions

Rythme de base de **4 px**, avec des demi-pas de 2 px pour les réglages fins : 2 · 4 · 6 · 8 · 10 · 12 · 14 · 16 · 18 · 20 · 22 · 24 · 28 · 32 · 40 · 48.

| Élément | Valeur |
|---|---|
| marge de fenêtre / écart barre-contenu | 8 px / 8 px |
| largeur de la barre latérale | 300 px |
| boutons de barre d'outils | 32 × 32 px, picto 17 px |
| boutons d'espace (bas de barre) | 34 × 34 px |
| monogramme (favoris, commande) | 24 px, rayon 7 px |
| monogramme (listes) | 18 px, rayon 5 px |
| barre de commande | 680 px max, champ de 62 px de haut, à 120 px du haut |
| popover du thème | 640 px, roue de 236 px |
| poignée de la roue | 30 px sélectionnée, 22 px pour les autres |
| interrupteur | 36 × 20 px |
| largeur max du contenu (Bibliothèque) | 1080 px |

### Densité

| Jeton | Confortable | Compacte |
|---|---|---|
| écart entre blocs de la barre | 14 px | 9 px |
| écart entre lignes | 4 px | 2 px |
| ligne de dossier | 36 px | 30 px |
| ligne de site dans un dossier | 32 px | 27 px |
| ligne d'onglet | 34 px | 29 px |
| favori | 50 px | 40 px |
| champ URL | 40 px | 34 px |
| ligne de la barre de commande | 44 px | 36 px |

---

## 8. Arrondis

Trois préréglages (Paramètres › Formes et densité). « Doux » par défaut.

| Jeton | Droits | Doux | Ronds | Usage |
|---|---|---|---|---|
| `--radius-2xs` | 2 | 5 | 7 | monogramme 18 px |
| `--radius-xs` | 3 | 7 | 9 | monogramme 24 px, touches |
| `--radius-sm` | 3 | 8 | 11 | boutons icône, lignes de site |
| `--radius-md` | 4 | 10 | 14 | lignes de dossier, onglets, segments |
| `--radius-lg` | 4 | 12 | 16 | champ URL, favoris |
| `--radius-xl` | 4 | 14 | 22 | zone de contenu |
| `--radius-2xl` | 6 | 18 | 26 | barre de commande |
| `--radius-3xl` | 8 | 22 | 30 | popover du thème |

---

## 9. Élévation

Pas de bordures épaisses : les surfaces se détachent par un filet de 1 px plus une ombre douce.

| Niveau | Ombre | Usage |
|---|---|---|
| 0 | aucune | barre latérale (posée sur le cadre) |
| 1 | filet `--line` | cartes, listes, tuiles |
| 2 | filet + `0 8px 24px` à 8 % | tuiles du tableau créatif |
| 3 | filet + `0 10px 30px` à 10 % | zone de contenu |
| 4 | filet + `0 24px 60px` à 14 % | barre de commande |
| 5 | filet + `0 28px 70px` à 30 % | popover du thème |

---

## 10. Iconographie

- Pictos au trait, grille de 24 px, épaisseur **1,8** (2 à 2,4 pour les très petits pictos), extrémités et angles arrondis
- Couleur = `currentColor`, jamais de picto en couleur sauf l'icône de dossier
- Icône de dossier à deux tons : partie arrière en couleur pure, face avant éclaircie (70 % + blanc)
- **Favicons** : dans les maquettes, des monogrammes de 2 lettres sur la couleur du site. Dans l'app, les vrais favicons, avec le monogramme en repli si le favicon manque ou est illisible
- Jamais d'emoji dans l'interface

---

## 11. Composants

### Barre latérale

De haut en bas : feux + boutons (masquer la barre, précédent, suivant, actualiser) → champ URL avec les extensions épinglées et le bouton « toutes les extensions » → favoris en grille de 4 colonnes → « Espace · Épinglés » et dossiers → « Aujourd'hui » (onglets du jour, bouton Effacer) → Nouvel onglet ⌘ T → en bas : espaces, nouvel espace, thème, bibliothèque, session privée, paramètres.

Les widgets ont été retirés volontairement : la barre ne contient que de la navigation.

### Dossier

- Ligne : chevron (tourne de 90° à l'ouverture, 150 ms), icône à deux tons, nom en 600, pastille compteur à droite
- Ouvert : fond plus soutenu (24 %), sites indentés de 22 px, reliés par le trait coloré
- Mode « Surligner les dossiers » désactivé : fond neutre, seule l'icône garde la couleur

### Barre de commande (⌘ T)

- Champ de 17 px, placeholder « Rechercher, ouvrir ou lancer une commande… », touche ⌘ T à droite
- Groupes : Onglets ouverts · Actions · Sites. Session privée : Onglets privés · Réseau · Actions
- Le premier résultat est toujours sélectionné : fond `--accent-soft`, icône sur l'accent, « ↵ » ajouté au raccourci
- Aucun résultat : « Rechercher « … » sur le web »
- Pied : rappel ↑ ↓ / ↵ / ⇥ et lien « Changer le raccourci » (en privé : état de la connexion Tor ou VPN)

Actions de référence et raccourcis :

| Action | Raccourci |
|---|---|
| Barre de commande / nouvel onglet | ⌘ T (modifiable) |
| Ouvrir les paramètres | ⌘ , |
| Téléchargements | ⌘ ⇧ J |
| Nouveau tableau créatif | ⌘ ⇧ E |
| Changer le thème de l'espace | ⌘ ⇧ K |
| Diviser l'écran | ⌃ ⇧ = |
| Nouvelle session privée | ⌘ ⇧ N |
| Nouveau dossier | ⌘ ⇧ D |
| Copier l'URL | ⌘ ⇧ C |
| Nouveau circuit Tor / changer de serveur VPN | ⌘ ⇧ L |
| Tout effacer et quitter la session privée | ⌘ ⇧ W |

### Sélecteur de thème (roue)

- S'ouvre depuis le bouton palette en bas de la barre, au-dessus des espaces
- Colonne gauche : roue, pastilles des 1 à 3 points avec + / −, 9 couleurs prédéfinies, valeur hexadécimale et teinte/saturation
- Colonne droite : mode Clair / Auto / Sombre, 6 styles de cadre avec aperçu, intensité du motif, cadre translucide, densité
- Pied : « Réinitialiser cet espace » et « Plus de réglages »
- Roue : glisser pour déplacer le point sélectionné. Un clic près d'un autre point le sélectionne. Au clavier : ← → teinte ±5°, ↑ ↓ saturation ±5, Tab passe au point suivant.

### Contrôles

- **Interrupteur** : piste 36 × 20, gris quand il est éteint, accent quand il est allumé ; bouton blanc de 16 px, translation de 16 px en 150 ms
- **Segments** : fond `--surface-kbd`, segment actif sur `--surface-panel` avec une ombre légère
- **Pastilles de couleur** : 26 px, anneau de 2 px de la couleur du fond, puis anneau de 2 px de la couleur quand sélectionnée
- **Boutons** : 32 px de haut, texte 13 px en 600. Principal = accent assombri de 12 % (88 % + noir), texte blanc. Contour = filet `--line`. Danger = texte rouge.

---

## 12. Écrans

1. **Accueil (page vide)** : barre latérale + barre de commande seule au centre. Rien d'autre : pas de raccourcis, pas de récents, pas de widgets.
2. **Session privée** : même structure, toujours sombre, accent Lavande. Dossiers de session (effacés à la fermeture), accès rapides privés. Le choix Tor ou VPN (l'un ou l'autre, jamais les deux) se fait dans la barre de commande.
3. **Paramètres › Apparence** : mode par défaut, thèmes des espaces, couleur de la session privée, couleur automatique, cadre (style, intensité, teinte, translucidité), barre latérale (position, masquage automatique, dossiers surlignés, compteurs), formes et densité. Aperçu en direct de l'espace et de la session privée.
4. **Tableau créatif** : barre latérale masquée, canevas pointillé infini. Captures de pages qui se mettent à jour, notes, palette, liens, images, flèches. Outils en bas au centre, zoom en bas à gauche, mini barre d'actions au-dessus de l'objet sélectionné.
5. **Bibliothèque** : barre latérale masquée. Onglets Téléchargements / Archive / Tableaux / Notes / Médias. Téléchargement en cours en tête, fichiers groupés par date, archive automatique des onglets après 12 h avec bouton « Restaurer ».

---

## 13. Mouvement

- Courbe standard `cubic-bezier(0.2, 0.8, 0.2, 1)`
- 120 ms pour les survols, 150 ms pour les interrupteurs et chevrons, 240 ms pour l'ouverture des popovers et le changement d'espace
- Changement d'espace : fondu de la couleur du cadre, sans déplacement
- Tuiles : soulèvement de 2 px au survol
- Respecter « Réduire les animations » du système : plus aucune transition

---

## 14. Accessibilité

- Contraste du texte : au moins 4,5:1 (`--text-muted` fait 6,6:1 en clair et 7:1 en sombre)
- Texte sur l'accent : bascule automatique blanc / quasi-noir selon la luminance de l'accent
- Anneau de focus de 2 px aux couleurs de l'accent, décalé de 2 px, sur tous les contrôles
- Boutons icône toujours avec un libellé (`aria-label` dans les maquettes, `accessibilityLabel` en SwiftUI)
- Les couleurs des dossiers ne portent jamais seules l'information : le nom est toujours affiché

---

## 15. Passage en natif (SwiftUI / AppKit)

| Web (maquettes) | macOS natif |
|---|---|
| `--accent` = `hsl(h, s, l)` | `Color(hue: h/360, saturation:, brightness:)`, ou mieux : conversion HSL → RGB comme dans `index.html` |
| `color-mix(in oklab, …)` | fonction de mélange en espace OKLab (une vingtaine de lignes) ou interpolation dans `NSColor` |
| cadre translucide | `NSVisualEffectView` (matériau `.sidebar` ou `.underWindowBackground`) sous un calque de couleur à 74 % |
| textures | `grain.png` en motif (`Image(...).resizable(resizingMode: .tile)`) ou `CIRandomGenerator` ; motifs géométriques dessinés avec `Canvas` |
| barre latérale | `NavigationSplitView` déconseillé (trop rigide) : `HStack` personnalisé avec une largeur fixe de 300 px |
| barre de commande | `NSPanel` flottant ou overlay SwiftUI avec `.focused()` sur le champ |
| roue chromatique | `Canvas` avec `AngularGradient` + `RadialGradient`, `DragGesture` pour les poignées |
| préférences | `@AppStorage` pour les réglages globaux, un modèle `SpaceTheme` (points, mode, style, intensité) par espace |

Contrat de thème à reproduire (le même que `index.html`) :

```swift
struct SpaceTheme: Codable {
    var points: [HueSat]          // 1 à 3 points ; le premier est l'accent
    var mode: Mode                // .clair, .auto, .sombre
    var style: FrameStyle         // .lisse, .grain, .papier, .pointille, .quadrillage, .hachures
    var textureAmount: Double     // 0...1, 0.45 par défaut
}
struct HueSat: Codable { var hue: Double; var saturation: Double }  // 0–360, 0–100

// Réglages globaux
// translucent: Bool · density: .confort | .compact · radius: .droit | .doux | .rond
// sidebarPosition: .gauche | .droite · autoHide: Bool · highlightFolders: Bool
// showFolderCounts: Bool · siteColor: Bool · frameTint: 0...40 (26 par défaut)
```

---

## 16. Contenu des fichiers

- `navigateur.css` : toutes les valeurs (typo, espacements, dimensions, couleurs claires et sombres, système d'accent, session privée, dossiers, ombres, densité, arrondis, textures) et les styles des composants
- `index.html` : l'accueil complet et fonctionnel (roue à plusieurs points, thème par espace, styles, translucidité, densité, bascule vers la session privée, filtrage de la barre de commande). À ouvrir dans un navigateur, à côté de `navigateur.css` et du dossier `textures/`.
- `textures/grain.png` : tuile de bruit de 180 × 180 px, utilisée par les styles Granulé et Papier
