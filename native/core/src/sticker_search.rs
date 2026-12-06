//! Sticker search by emoji, English emoji name/shortcode, and pack name (crmne/zapfast src/sticker_search.rs).

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use unicode_segmentation::UnicodeSegmentation;

use crate::text_util;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StickerPack {
    pub name: String,
    pub dir: PathBuf,
    pub stickers: Vec<PathBuf>,
    pub local: bool,
}

fn plain(emoji: &str) -> String {
    emoji.chars().filter(|c| *c != '\u{fe0f}').collect()
}

fn named_emojis(word: &str) -> HashSet<String> {
    let mut found = HashSet::new();
    if let Some(emoji) = emojis::get(word) {
        found.insert(plain(emoji.as_str()));
        return found;
    }
    let word = word.to_lowercase();
    if word.chars().count() < 2 {
        return found;
    }
    for emoji in emojis::iter() {
        let named = emoji.name().to_lowercase().contains(&word)
            || emoji.shortcodes().any(|code| code.contains(&word));
        if named {
            found.insert(plain(emoji.as_str()));
        }
    }
    found
}

pub struct Library<'a> {
    pub recent: &'a [PathBuf],
    pub favorites: &'a [PathBuf],
    pub packs: &'a [StickerPack],
    pub received: &'a [PathBuf],
    pub emojis: &'a HashMap<PathBuf, Vec<String>>,
}

pub fn search(library: &Library<'_>, query: &str) -> Vec<PathBuf> {
    let query = query.trim();
    if query.is_empty() {
        return Vec::new();
    }
    let terms: Vec<HashSet<String>> = query
        .split_whitespace()
        .flat_map(|word| {
            if emojis::get(word).is_some() || word.chars().all(|c| !c.is_alphanumeric()) {
                word.graphemes(true).map(named_emojis).collect::<Vec<_>>()
            } else {
                vec![named_emojis(word)]
            }
        })
        .collect();
    let tagged = |path: &PathBuf| {
        let emojis: HashSet<String> = library
            .emojis
            .get(path)
            .into_iter()
            .flatten()
            .map(|emoji| plain(emoji))
            .collect();
        !emojis.is_empty()
            && !terms.is_empty()
            && terms
                .iter()
                .all(|term| term.iter().any(|emoji| emojis.contains(emoji)))
    };
    let needle = text_util::search_key(query);
    let mut seen = HashSet::new();
    let mut found = Vec::new();
    let everything = library
        .favorites
        .iter()
        .chain(library.recent)
        .chain(library.packs.iter().flat_map(|pack| &pack.stickers))
        .chain(library.received);
    for path in everything {
        if tagged(path) && seen.insert(path.clone()) {
            found.push(path.clone());
        }
    }
    for pack in library.packs {
        if text_util::search_key(&pack.name).contains(&needle) {
            for path in &pack.stickers {
                if seen.insert(path.clone()) {
                    found.push(path.clone());
                }
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn searches_by_emoji_word_and_accent_folded_pack_name() {
        let emojis: HashMap<PathBuf, Vec<String>> = [
            (PathBuf::from("/fav/laugh.webp"), vec!["😂".into()]),
            (PathBuf::from("/fav/love.webp"), vec!["❤️".into()]),
            (PathBuf::from("/recent/frog.webp"), vec!["🐸".into()]),
        ]
        .into_iter()
        .collect();
        let packs = [StickerPack {
            name: "Café".into(),
            dir: PathBuf::from("/packs/Cafe"),
            stickers: vec![PathBuf::from("/packs/Cafe/1.webp")],
            local: false,
        }];
        let lib = Library {
            recent: &[PathBuf::from("/recent/frog.webp")],
            favorites: &[PathBuf::from("/fav/laugh.webp"), PathBuf::from("/fav/love.webp")],
            packs: &packs,
            received: &[],
            emojis: &emojis,
        };
        assert_eq!(search(&lib, "❤"), vec![PathBuf::from("/fav/love.webp")]);
        assert_eq!(search(&lib, "frog"), vec![PathBuf::from("/recent/frog.webp")]);
        assert_eq!(search(&lib, "cafe"), vec![PathBuf::from("/packs/Cafe/1.webp")]);
    }
}
