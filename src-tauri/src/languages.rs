use std::{collections::BTreeMap, sync::OnceLock};

use serde::{Deserialize, Serialize};

#[derive(Deserialize, Serialize)]
pub struct Languages {
    speech_to_translation_source: BTreeMap<String, String>,
    subtitle_targets: Vec<String>,
}

fn supported() -> &'static Languages {
    static REGISTRY: OnceLock<Languages> = OnceLock::new();
    REGISTRY.get_or_init(|| {
        serde_json::from_str(include_str!("../../ui/languages.json"))
            .expect("the bundled language registry must be valid")
    })
}

pub fn supports_pair(pair: &str) -> bool {
    let Some((source, target)) = pair.split_once('-') else {
        return false;
    };
    let registry = supported();
    registry.speech_to_translation_source.contains_key(source)
        && registry.subtitle_targets.iter().any(|code| code == target)
}

#[tauri::command]
pub fn supported_languages() -> &'static Languages {
    supported()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_new_and_saved_pairs_against_the_models() {
        for pair in ["en-bn", "es-en", "en-ar", "hi-bn", "jw-jv", "en-en"] {
            assert!(supports_pair(pair), "{pair}");
        }
        for pair in ["jv-en", "haw-en", "en-haw", "en-../ar", "en_ar"] {
            assert!(!supports_pair(pair), "{pair}");
        }
    }
}
