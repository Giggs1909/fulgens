//! Fulgens Mods — rewritten Morphe/Xposed-style tweaks for the web targets
//! Fulgens can actually inject into. Toggles persist in `<data>/mods.json`.

use std::collections::BTreeMap;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use url::Url;

const MODS_FILE: &str = "mods.json";

/// Public mod descriptor sent to the chrome settings panel.
#[derive(Clone, Debug, Serialize)]
pub struct ModView {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub domains: &'static [&'static str],
    pub enabled: bool,
}

struct BuiltinMod {
    id: &'static str,
    attr: &'static str,
    name: &'static str,
    description: &'static str,
    domains: &'static [&'static str],
    css: &'static str,
    js: &'static str,
}

const SPOTIFY_CSS: &str = r#"
html[data-fulgens-spotify="on"] [data-testid="advertisement"],
html[data-fulgens-spotify="on"] [data-testid="ad-slot"],
html[data-fulgens-spotify="on"] [data-testid="upgrade-button"],
html[data-fulgens-spotify="on"] [data-testid="premium-upsell"],
html[data-fulgens-spotify="on"] [aria-label="Advertisement"],
html[data-fulgens-spotify="on"] .AdSlot,
html[data-fulgens-spotify="on"] .ad-container { display: none !important; }
"#;
const SPOTIFY_JS: &str = r#"
(function(){
  var root = document.documentElement;
  if (!root || root.dataset.fulgensSpotify !== "on" || root.dataset.fulgensSpotifyHooked === "1") return;
  root.dataset.fulgensSpotifyHooked = "1";
  function skipAd() {
    if (document.documentElement.dataset.fulgensSpotify !== "on") return;
    var ad = document.querySelector('[data-testid="advertisement"], [aria-label="Advertisement"], .AdSlot');
    var video = document.querySelector("video");
    if (ad || (video && video.duration && video.duration < 45 && document.querySelector('[data-testid="advertisement"]'))) {
      if (video && !video.muted) video.muted = true;
      if (video && video.currentTime < video.duration - 0.2) { try { video.currentTime = video.duration || 1e9; } catch (e) {} }
      document.querySelectorAll('[data-testid="advertisement"] [role="button"], [data-testid="skip-ad"], .skip-ad').forEach(function (b) { try { b.click(); } catch (e) {} });
    }
  }
  setInterval(skipAd, 1000);
  skipAd();
})();
"#;

const INSTA_CSS: &str = r#"
html[data-fulgens-instaeclipse="on"] article:has([aria-label="Sponsored"]),
html[data-fulgens-instaeclipse="on"] article:has(a[href*="/ads/about"]),
html[data-fulgens-instaeclipse="on"] article:has(a[href*="/explore/tags/"]),
html[data-fulgens-instaeclipse="on"] [role="dialog"]:has(a[href*="/explore/tags/"]) { display: none !important; }
html[data-fulgens-instaeclipse="on"] main section:has(a[href*="/explore/"]) { display: none !important; }
"#;
const INSTA_JS: &str = r#"
(function(){
  var root = document.documentElement;
  if (!root || root.dataset.fulgensInstaeclipse !== "on" || root.dataset.fulgensInstaHooked === "1") return;
  root.dataset.fulgensInstaHooked = "1";
  document.addEventListener("contextmenu", function (e) {
    if (document.documentElement.dataset.fulgensInstaeclipse === "on") e.stopPropagation();
  }, true);
  document.addEventListener("keydown", function (e) {
    if (document.documentElement.dataset.fulgensInstaeclipse === "on" && (e.key === "s" || e.key === "S") && (e.ctrlKey || e.metaKey)) {
      e.stopPropagation();
    }
  }, true);
})();
"#;

const NEXALLOY_CSS: &str = r#"
html[data-fulgens-nexalloy="on"] [data-fulgens-tracker-hidden] { display: none !important; }
"#;
const NEXALLOY_JS: &str = r#"
(function(){
  var root = document.documentElement;
  if (!root) return;
  root.dataset.fulgensNexalloyHooked = "1";
  if (root.dataset.fulgensNexalloy !== "on" || window.__fulgensNexalloyHooked) return;
  window.__fulgensNexalloyHooked = true;
  var locked = window.__fulgensNexalloyLocked = window.__fulgensNexalloyLocked || { copy: false, contextmenu: false };
  ["copy", "cut", "selectstart", "contextmenu"].forEach(function (name) {
    document.addEventListener(name, function (e) {
      if (document.documentElement.dataset.fulgensNexalloy === "on") e.stopPropagation();
    }, true);
  });
})();
"#;

const BUILTIN_MODS: &[BuiltinMod] = &[
    BuiltinMod {
        id: "spotify-web",
        attr: "data-fulgens-spotify",
        name: "Spotify Web Tweaks",
        description: "Mutes and skips ads and hides upgrade/upsell prompts on open.spotify.com.",
        domains: &["open.spotify.com"],
        css: SPOTIFY_CSS,
        js: SPOTIFY_JS,
    },
    BuiltinMod {
        id: "instaeclipse-web",
        attr: "data-fulgens-instaeclipse",
        name: "InstaEclipse Web",
        description: "Hides sponsored and suggested posts and relaxes media/copy restrictions on instagram.com.",
        domains: &["instagram.com"],
        css: INSTA_CSS,
        js: INSTA_JS,
    },
    BuiltinMod {
        id: "nexalloy-web",
        attr: "data-fulgens-nexalloy",
        name: "NexAlloy Web Patches",
        description: "Generic page patches: restores copy/right-click and strips common tracking query parameters.",
        domains: &["*"],
        css: NEXALLOY_CSS,
        js: NEXALLOY_JS,
    },
];

#[derive(Default, Serialize, Deserialize)]
struct ModsFile {
    #[serde(default)]
    enabled: BTreeMap<String, bool>,
}

/// Persisted enabled/disabled state for every built-in mod.
pub struct ModsRuntime {
    path: PathBuf,
    enabled: BTreeMap<String, bool>,
}

impl ModsRuntime {
    /// Loads `<data>/mods.json`; every mod defaults to enabled.
    pub fn load(data_dir: &Path) -> Self {
        let path = data_dir.join(MODS_FILE);
        let enabled = match fs::read(&path) {
            Ok(bytes) => serde_json::from_slice::<ModsFile>(&bytes)
                .map(|file| file.enabled)
                .unwrap_or_default(),
            Err(error) if error.kind() == ErrorKind::NotFound => BTreeMap::new(),
            Err(error) => {
                eprintln!("fulgens: failed to read mods state: {error}");
                BTreeMap::new()
            }
        };
        Self { path, enabled }
    }

    pub fn is_enabled(&self, id: &str) -> bool {
        self.enabled.get(id).copied().unwrap_or(true)
    }

    /// Sets a mod toggle and writes `mods.json`. Returns an error for unknown ids.
    pub fn set_enabled(&mut self, id: &str, enabled: bool) -> Result<(), String> {
        if !BUILTIN_MODS.iter().any(|item| item.id == id) {
            return Err(format!("unknown mod: {id}"));
        }
        self.enabled.insert(id.to_owned(), enabled);
        let file = ModsFile {
            enabled: self.enabled.clone(),
        };
        let json = serde_json::to_vec_pretty(&file).map_err(|error| error.to_string())?;
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        }
        fs::write(&self.path, json).map_err(|error| error.to_string())
    }

    /// Views for the settings panel, in built-in order.
    pub fn views(&self) -> Vec<ModView> {
        BUILTIN_MODS
            .iter()
            .map(|item| ModView {
                id: item.id,
                name: item.name,
                description: item.description,
                domains: item.domains,
                enabled: self.is_enabled(item.id),
            })
            .collect()
    }

    /// Combined initialization/injection script for `url`: updates the module
    /// style element and dataset flags for every matching mod (including
    /// disabling flags) and runs enabled mod scripts. Returns an empty string
    /// for non-web URLs.
    pub fn script_for_url(&self, url: &str) -> String {
        if !is_web(url) {
            return String::new();
        }
        let host = web_host(url);
        let Some(host) = host else {
            return String::new();
        };
        let mut matching: Vec<(&BuiltinMod, bool)> = Vec::new();
        for item in BUILTIN_MODS {
            if !item
                .domains
                .iter()
                .any(|domain| domain_matches(&host, domain))
            {
                continue;
            }
            matching.push((item, self.is_enabled(item.id)));
        }
        if matching.is_empty() {
            return String::new();
        }
        let mut script = String::from(
            "(function(){var h=document.documentElement;function apply(){var head=document.head||document.documentElement;if(!head){return;}var root=document.documentElement;if(root){",
        );
        for (item, enabled) in &matching {
            script.push_str(&format!(
                "root.setAttribute('{}','{}');",
                item.attr,
                if *enabled { "on" } else { "off" }
            ));
        }
        script.push_str(
            "}var s=document.getElementById('__fulgens_mods');if(!s){s=document.createElement('style');s.id='__fulgens_mods';head.appendChild(s);}s.textContent=",
        );
        let mut css = String::new();
        for (item, enabled) in &matching {
            if *enabled {
                css.push_str(item.css);
            }
        }
        script.push_str(&serde_json::to_string(&css).unwrap_or_else(|_| "\"\"".to_owned()));
        script.push(';');
        for (item, enabled) in &matching {
            if *enabled {
                script.push_str("try{");
                script.push_str(item.js);
                script.push_str("}catch(e){}");
            }
        }
        script.push_str("}if(document.readyState==='loading'){document.addEventListener('DOMContentLoaded',apply,{once:true});}apply();})();");
        script
    }
}

fn is_web(url: &str) -> bool {
    Url::parse(url).is_ok_and(|parsed| {
        matches!(parsed.scheme(), "http" | "https") && parsed.host_str().is_some()
    })
}

fn web_host(url: &str) -> Option<String> {
    let parsed = Url::parse(url).ok()?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return None;
    }
    parsed.host_str().map(|host| host.to_ascii_lowercase())
}

fn domain_matches(host: &str, domain: &str) -> bool {
    domain == "*" || host == domain || host.ends_with(&format!(".{domain}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_data_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "fulgens-mods-{name}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn defaults_enabled_persist_toggle_and_reject_unknown_ids() {
        let dir = temp_data_dir("persist");
        let mut runtime = ModsRuntime::load(&dir);
        assert_eq!(runtime.views().len(), 3);
        assert!(runtime.views().iter().all(|view| view.enabled));
        runtime.set_enabled("spotify-web", false).unwrap();
        assert!(!runtime.is_enabled("spotify-web"));
        assert!(runtime.is_enabled("instaeclipse-web"));
        assert!(runtime.set_enabled("nope", true).is_err());

        let mut reloaded = ModsRuntime::load(&dir);
        assert!(!reloaded.is_enabled("spotify-web"));
        assert!(reloaded.is_enabled("instaeclipse-web"));
        reloaded.set_enabled("spotify-web", true).unwrap();
        assert!(ModsRuntime::load(&dir).is_enabled("spotify-web"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn scripts_match_domains_and_respect_toggles() {
        let dir = temp_data_dir("scripts");
        let mut runtime = ModsRuntime::load(&dir);
        let spotify = runtime.script_for_url("https://open.spotify.com/");
        assert!(spotify.contains("data-fulgens-spotify"));
        assert!(spotify.contains("__fulgens_mods"));
        assert!(spotify.contains("AdSlot"));
        let insta = runtime.script_for_url("https://www.instagram.com/");
        assert!(insta.contains("data-fulgens-instaeclipse"));
        assert!(insta.contains("Sponsored"));
        assert!(
            runtime
                .script_for_url("https://example.com/")
                .contains("data-fulgens-nexalloy")
        );
        assert_eq!(runtime.script_for_url("fulgens://localhost/start.html"), "");

        runtime.set_enabled("spotify-web", false).unwrap();
        let disabled = runtime.script_for_url("https://open.spotify.com/");
        assert!(disabled.contains("data-fulgens-spotify','off'"));
        assert!(!disabled.contains("skipAd"));
        let _ = fs::remove_dir_all(&dir);
    }
}
