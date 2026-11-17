//! Vie privée : interrupteurs Chromium, préférences par contexte, en-têtes, anti-empreinte.
//!
//! CEF n'embarque ni clés d'API Google, ni Sync, ni rapports de métriques (UMA).
//! On coupe en plus tout ce qui contacte un serveur sans action de l'utilisateur.

use cef::*;

/// Interrupteurs appliqués au processus principal (et hérités par les processus enfants).
pub fn apply_switches(command_line: &mut CommandLine) {
    const SWITCHES: &[&str] = &[
        // Requêtes réseau en tâche de fond (mises à jour de composants, variations…)
        "disable-background-networking",
        "disable-component-update",
        "disable-domain-reliability",
        "disable-client-side-phishing-detection",
        "disable-sync",
        "disable-breakpad",
        "disable-crash-reporter",
        "no-pings",
        "no-default-browser-check",
        "no-first-run",
        "dns-prefetch-disable",
        "disable-search-engine-choice-screen",
    ];
    for s in SWITCHES {
        command_line.append_switch(Some(&CefString::from(*s)));
    }
    let disabled_features = [
        // Privacy Sandbox : sujets publicitaires, enchères, mesure publicitaire
        "BrowsingTopics",
        "InterestGroupStorage",
        "Fledge",
        "AttributionReportingAPI",
        "PrivacySandboxSettings4",
        "PrivateStateTokens",
        "FirstPartySets",
        // Services Google
        "OptimizationHints",
        "OptimizationHintsFetching",
        "OptimizationGuideModelDownloading",
        "Translate",
        "MediaRouter",
        "DialMediaRouteProvider",
        "AutofillServerCommunication",
        "CertificateTransparencyComponentUpdater",
        // Mode IA de Google : vérifie l'éligibilité au démarrage (www.google.com/async/folae)
        "AiMode",
        "AIModeSettings",
        "AimEligibilityService",
        "AimEligibilityRefreshNavigationThrottle",
        "AimServerEligibilityIncludeClientLocale",
        "AimUrlNavigation",
        "Aim3pEntrypoint",
        "ContextualSearch",
        "ContextualSearchService",
        // Requête d'heure réseau vers clients2.google.com
        "NetworkTimeServiceQuerying",
        // Pré-chargements spéculatifs (requêtes vers des sites non visités)
        "NoStatePrefetch",
        "Prerender2",
        "SpeculationRulesPrefetchFuture",
    ]
    .join(",");
    command_line.append_switch_with_value(
        Some(&CefString::from("disable-features")),
        Some(&CefString::from(disabled_features.as_str())),
    );
    // Le service de mise à jour des composants contacte Google même avec
    // `disable-component-update` : on lui donne une adresse locale morte…
    command_line.append_switch_with_value(
        Some(&CefString::from("component-updater")),
        Some(&CefString::from("url-source=http://127.0.0.1:9/")),
    );
    // … et ses domaines ne sont plus résolus (aucun usage pour la navigation normale).
    command_line.append_switch_with_value(
        Some(&CefString::from("host-resolver-rules")),
        Some(&CefString::from(
            "MAP update.googleapis.com ~NOTFOUND, MAP *.gvt1.com ~NOTFOUND, MAP gvt1.com ~NOTFOUND, \
             MAP clients2.google.com ~NOTFOUND",
        )),
    );
    // WebRTC n'expose pas les adresses IP locales.
    command_line.append_switch_with_value(
        Some(&CefString::from("force-webrtc-ip-handling-policy")),
        Some(&CefString::from("default_public_interface_only")),
    );
}

/// Appelle `set_preference` avec un vrai tampon d'erreur.
///
/// `CefString::default()` est transmis à Chromium comme un pointeur nul, et Chromium refuse
/// alors tout appel qui attend une chaîne d'erreur en sortie (renvoie 0 sans message).
/// On passe donc une structure `cef_string_t` réelle, puis on libère ce que Chromium y a mis.
pub(crate) fn set_preference_checked(
    ctx: &RequestContext,
    name: &str,
    mut value: Value,
) -> Result<(), String> {
    let name = CefString::from(name);
    let mut raw: sys::cef_string_t = unsafe { std::mem::zeroed() };
    let ok = {
        let mut error = CefString::from(&mut raw as *mut sys::cef_string_t);
        ctx.set_preference(Some(&name), Some(&mut value), Some(&mut error))
    };
    let message = CefString::from(&raw as *const sys::cef_string_t).to_string();
    unsafe { sys::cef_string_utf16_clear(&mut raw) };
    if ok != 0 { Ok(()) } else { Err(message) }
}

fn set_pref(ctx: &RequestContext, name: &str, value: Value) -> bool {
    if ctx.has_preference(Some(&CefString::from(name))) == 0 {
        // Préférence absente de cette version de Chromium : rien à couper.
        return false;
    }
    match set_preference_checked(ctx, name, value) {
        Ok(()) => true,
        Err(error) => {
            eprintln!("[nimaigai] préférence {name} refusée : {error}");
            false
        }
    }
}

fn bool_value(v: bool) -> Value {
    let value = value_create().expect("value_create");
    value.set_bool(v as _);
    value
}

fn int_value(v: i32) -> Value {
    let value = value_create().expect("value_create");
    value.set_int(v);
    value
}

fn str_value(v: &str) -> Value {
    let value = value_create().expect("value_create");
    value.set_string(Some(&CefString::from(v)));
    value
}

/// Préférences de confidentialité d'un contexte de requêtes (à appeler sur le thread UI).
pub fn apply_preferences(ctx: &RequestContext, tor: bool) {
    // Pas de prédiction réseau (pré-connexions, pré-résolutions DNS)
    set_pref(ctx, "net.network_prediction_options", int_value(2));
    // Cookies tiers bloqués
    set_pref(ctx, "profile.cookie_controls_mode", int_value(1));
    set_pref(ctx, "profile.block_third_party_cookies", bool_value(true));
    set_pref(ctx, "alternate_error_pages.enabled", bool_value(false));
    set_pref(ctx, "search.suggest_enabled", bool_value(false));
    set_pref(ctx, "translate.enabled", bool_value(false));
    set_pref(ctx, "privacy_sandbox.m1.topics_enabled", bool_value(false));
    set_pref(ctx, "privacy_sandbox.m1.fledge_enabled", bool_value(false));
    set_pref(
        ctx,
        "privacy_sandbox.m1.ad_measurement_enabled",
        bool_value(false),
    );
    // Moteur de recherche interne de Chromium : DuckDuckGo. Avec Google par défaut, Chromium
    // contacte www.google.com au démarrage (éligibilité au « Mode IA »).
    set_default_search(ctx);
    set_pref(
        ctx,
        "webrtc.ip_handling_policy",
        str_value(if tor {
            // Aucun trafic UDP hors du proxy : WebRTC ne peut pas contourner Tor.
            "disable_non_proxied_udp"
        } else {
            "default_public_interface_only"
        }),
    );
}

fn set_default_search(ctx: &RequestContext) {
    const PREF: &str = "default_search_provider_data.template_url_data";
    if ctx.has_preference(Some(&CefString::from(PREF))) == 0 {
        return;
    }
    let dict = dictionary_value_create().expect("dictionary_value_create");
    let put = |k: &str, v: &str| {
        dict.set_string(Some(&CefString::from(k)), Some(&CefString::from(v)));
    };
    put("short_name", "DuckDuckGo");
    put("keyword", "duckduckgo.com");
    put("url", "https://duckduckgo.com/?q={searchTerms}");
    put("favicon_url", "https://duckduckgo.com/favicon.ico");
    put("synced_guid", "485bf7d3-0215-45af-87dc-538868000501");
    dict.set_int(Some(&CefString::from("prepopulate_id")), 92);
    let value = value_create().expect("value_create");
    value.set_dictionary(Some(&mut dict.clone()));
    if let Err(error) = set_preference_checked(ctx, PREF, value) {
        eprintln!("[nimaigai] moteur de recherche interne non modifié : {error}");
    }
}

/// Fait passer tout le trafic d'un contexte par un proxy SOCKS5 (Tor). Le DNS est résolu par le proxy.
/// Renvoie vrai seulement si la préférence relue correspond bien au proxy demandé.
pub fn set_socks_proxy(ctx: &RequestContext, port: u16) -> bool {
    let dict = dictionary_value_create().expect("dictionary_value_create");
    dict.set_string(
        Some(&CefString::from("mode")),
        Some(&CefString::from("fixed_servers")),
    );
    let server = format!("socks5://127.0.0.1:{port}");
    dict.set_string(
        Some(&CefString::from("server")),
        Some(&CefString::from(server.as_str())),
    );
    // Rien ne contourne le proxy, pas même localhost.
    dict.set_string(
        Some(&CefString::from("bypass_list")),
        Some(&CefString::from("<-loopback>")),
    );
    let value = value_create().expect("value_create");
    value.set_dictionary(Some(&mut dict.clone()));
    let name = CefString::from("proxy");
    if let Err(error) = set_preference_checked(ctx, "proxy", value) {
        eprintln!("[nimaigai] proxy refusé : {error}");
        return false;
    }
    // Vérification : on relit la préférence effective.
    let applied = ctx
        .preference(Some(&name))
        .and_then(|v| v.dictionary())
        .map(|d| {
            let get = |k: &str| CefString::from(&d.string(Some(&CefString::from(k)))).to_string();
            get("mode") == "fixed_servers" && get("server") == server
        })
        .unwrap_or(false);
    if !applied {
        eprintln!("[nimaigai] proxy Tor non confirmé après application");
    }
    applied
}

/// Graine aléatoire de la session, transmise aux processus de rendu pour le bruit anti-empreinte.
pub fn session_seed() -> u64 {
    use std::sync::OnceLock;
    static SEED: OnceLock<u64> = OnceLock::new();
    *SEED.get_or_init(|| {
        let mut buf = [0u8; 8];
        if getrandom(&mut buf) {
            u64::from_le_bytes(buf)
        } else {
            // Repli : horloge + pid (moins bon, mais jamais constant)
            let t = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos() as u64)
                .unwrap_or(0);
            t ^ (u64::from(std::process::id()) << 32)
        }
    })
}

fn getrandom(buf: &mut [u8]) -> bool {
    use std::io::Read;
    std::fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(buf))
        .is_ok()
}

pub const SEED_SWITCH: &str = "nimaigai-fp-seed";

/// Script injecté au tout début de chaque contexte JavaScript des pages web (pas dans l'interface).
///
/// Principe : bruit déterministe par site et par session (comme Brave), donc une empreinte
/// différente sur chaque site et à chaque lancement, sans casser les pages.
pub fn fingerprint_script(seed: u64) -> String {
    FINGERPRINT_JS.replace("__SEED__", &format!("{}", seed & 0x1F_FFFF_FFFF_FFFF))
}

const FINGERPRINT_JS: &str = r#"(() => {
  'use strict';
  if (window.__nmgFarbled) return;
  Object.defineProperty(window, '__nmgFarbled', { value: true });
  const SEED = __SEED__;
  // Domaine enregistrable approximatif : deux derniers libellés de l'hôte.
  const host = (location.hostname || 'local').split('.').slice(-2).join('.');
  let h = 2166136261 ^ (SEED % 4294967296);
  for (let i = 0; i < host.length; i++) { h ^= host.charCodeAt(i); h = Math.imul(h, 16777619); }
  h ^= Math.floor(SEED / 4294967296);
  const rand = (() => { let s = h >>> 0; return () => { s = (s + 0x6D2B79F5) >>> 0; let t = s; t = Math.imul(t ^ (t >>> 15), t | 1); t ^= t + Math.imul(t ^ (t >>> 7), t | 61); return ((t ^ (t >>> 14)) >>> 0) / 4294967296; }; });

  // Les fonctions remplacées se présentent comme natives.
  const natives = new WeakMap();
  const fnToString = Function.prototype.toString;
  const toStringProxy = new Proxy(fnToString, { apply(target, self, args) {
    if (natives.has(self)) return 'function ' + natives.get(self) + '() { [native code] }';
    return Reflect.apply(target, self, args);
  }});
  natives.set(toStringProxy, 'toString');
  Function.prototype.toString = toStringProxy;
  const wrap = (obj, name, make) => {
    if (!obj || typeof obj[name] !== 'function') return;
    const original = obj[name];
    const replaced = make(original);
    natives.set(replaced, name);
    Object.defineProperty(obj, name, { value: replaced, writable: true, configurable: true });
  };

  // Canvas : on modifie le bit de poids faible de quelques pixels.
  const farbleImageData = (data) => {
    const r = rand();
    const step = Math.max(4, Math.floor(data.length / 64));
    for (let i = Math.floor(r() * step) & ~3; i < data.length; i += step) {
      data[i + (Math.floor(r() * 3))] ^= 1;
    }
  };
  const C2D = window.CanvasRenderingContext2D && CanvasRenderingContext2D.prototype;
  const origGetImageData = C2D ? C2D.getImageData : null;
  wrap(C2D, 'getImageData', (orig) => function getImageData(...args) {
    const img = Reflect.apply(orig, this, args);
    farbleImageData(img.data);
    return img;
  });
  const farbledCopy = (canvas) => {
    try {
      const copy = document.createElement('canvas');
      copy.width = canvas.width; copy.height = canvas.height;
      const ctx = copy.getContext('2d');
      ctx.drawImage(canvas, 0, 0);
      if (copy.width && copy.height && origGetImageData) {
        const img = Reflect.apply(origGetImageData, ctx, [0, 0, copy.width, copy.height]);
        farbleImageData(img.data);
        ctx.putImageData(img, 0, 0);
      }
      return copy;
    } catch (_) { return canvas; }
  };
  const HC = window.HTMLCanvasElement && HTMLCanvasElement.prototype;
  wrap(HC, 'toDataURL', (orig) => function toDataURL(...args) {
    return Reflect.apply(orig, farbledCopy(this), args);
  });
  wrap(HC, 'toBlob', (orig) => function toBlob(...args) {
    return Reflect.apply(orig, farbledCopy(this), args);
  });

  // WebGL : carte graphique générique, lecture de pixels bruitée.
  const glVendor = 'Google Inc.';
  const glRenderer = 'ANGLE (Apple, ANGLE Metal Renderer: Apple GPU, Unspecified Version)';
  for (const proto of [window.WebGLRenderingContext, window.WebGL2RenderingContext].filter(Boolean).map(c => c.prototype)) {
    wrap(proto, 'getParameter', (orig) => function getParameter(p) {
      if (p === 37445) return glVendor;   // UNMASKED_VENDOR_WEBGL
      if (p === 37446) return glRenderer; // UNMASKED_RENDERER_WEBGL
      return Reflect.apply(orig, this, [p]);
    });
    wrap(proto, 'readPixels', (orig) => function readPixels(...args) {
      const res = Reflect.apply(orig, this, args);
      const buf = args[6];
      if (buf && buf.length) farbleImageData(buf);
      return res;
    });
  }

  // Audio : bruit infime sur les échantillons lus.
  const farbleFloats = (arr) => { const r = rand(); for (let i = 0; i < arr.length; i += 97) arr[i] += (r() - 0.5) * 1e-7; };
  if (window.AudioBuffer) wrap(AudioBuffer.prototype, 'getChannelData', (orig) => function getChannelData(...args) {
    const data = Reflect.apply(orig, this, args);
    if (!data.__nmg) { farbleFloats(data); try { Object.defineProperty(data, '__nmg', { value: true }); } catch (_) {} }
    return data;
  });
  if (window.AnalyserNode) wrap(AnalyserNode.prototype, 'getFloatFrequencyData', (orig) => function getFloatFrequencyData(arr) {
    Reflect.apply(orig, this, [arr]); farbleFloats(arr);
  });

  // Matériel : valeurs les plus courantes.
  const define = (obj, prop, value) => { try { Object.defineProperty(obj, prop, { get: () => value, configurable: true }); } catch (_) {} };
  define(Navigator.prototype, 'hardwareConcurrency', 8);
  define(Navigator.prototype, 'deviceMemory', 8);
  // Signal « ne pas vendre / partager » (Global Privacy Control).
  define(Navigator.prototype, 'globalPrivacyControl', true);
  // API sans usage légitime courant, très utilisées pour le pistage.
  try { delete Navigator.prototype.getBattery; } catch (_) {}
  if (window.queryLocalFonts) window.queryLocalFonts = () => Promise.reject(new DOMException('Not allowed', 'NotAllowedError'));
})();"#;

#[cfg(test)]
mod tests {
    #[test]
    fn graine_stable_dans_la_session() {
        assert_eq!(super::session_seed(), super::session_seed());
    }

    #[test]
    fn script_sans_marqueur() {
        let js = super::fingerprint_script(42);
        assert!(!js.contains("__SEED__"));
        assert!(js.contains("const SEED = 42;"));
    }
}
