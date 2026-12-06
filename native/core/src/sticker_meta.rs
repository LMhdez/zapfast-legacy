//! WhatsApp RIFF/WebP EXIF sticker metadata (tag 0x5741) reader & writer (crmne/zapfast src/sticker_meta.rs).

use serde::{Deserialize, Serialize};
use unicode_segmentation::UnicodeSegmentation;

const STICKER_TAG: u16 = 0x5741;

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
pub struct StickerInfo {
    #[serde(rename = "sticker-pack-id", default, skip_serializing_if = "String::is_empty")]
    pub pack_id: String,
    #[serde(rename = "sticker-pack-name", default, skip_serializing_if = "String::is_empty")]
    pub pack_name: String,
    #[serde(rename = "sticker-pack-publisher", default, skip_serializing_if = "String::is_empty")]
    pub publisher: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub emojis: Vec<String>,
}

struct Chunk<'a> {
    id: [u8; 4],
    data: &'a [u8],
}

fn chunks(bytes: &[u8]) -> Option<Vec<Chunk<'_>>> {
    if bytes.len() < 12 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WEBP" {
        return None;
    }
    let mut chunks = Vec::new();
    let mut pos = 12;
    while pos + 8 <= bytes.len() {
        let id: [u8; 4] = bytes[pos..pos + 4].try_into().ok()?;
        let size = u32::from_le_bytes(bytes[pos + 4..pos + 8].try_into().ok()?) as usize;
        let start = pos + 8;
        let end = start.checked_add(size)?;
        if end > bytes.len() {
            return None;
        }
        chunks.push(Chunk {
            id,
            data: &bytes[start..end],
        });
        pos = end + (size & 1);
    }
    Some(chunks)
}

pub fn read(bytes: &[u8]) -> Option<StickerInfo> {
    let exif = chunks(bytes)?
        .into_iter()
        .find(|chunk| &chunk.id == b"EXIF")?
        .data;
    tiff_entry(exif, STICKER_TAG)
        .and_then(json_object)
        .or_else(|| json_object(exif))
}

fn json_object(bytes: &[u8]) -> Option<StickerInfo> {
    let start = bytes.iter().position(|byte| *byte == b'{')?;
    let end = bytes.iter().rposition(|byte| *byte == b'}')?;
    serde_json::from_slice(bytes.get(start..=end)?).ok()
}

pub fn emojis(bytes: &[u8]) -> Vec<String> {
    read(bytes)
        .map(|info| info.emojis)
        .unwrap_or_default()
        .into_iter()
        .map(|emoji| emoji.trim().to_owned())
        .filter(|emoji| !emoji.is_empty())
        .collect()
}

fn tiff_entry(tiff: &[u8], tag: u16) -> Option<&[u8]> {
    let little = match tiff.get(0..2)? {
        b"II" => true,
        b"MM" => false,
        _ => return None,
    };
    let u16_at = |at: usize| -> Option<u16> {
        let bytes: [u8; 2] = tiff.get(at..at + 2)?.try_into().ok()?;
        Some(if little { u16::from_le_bytes(bytes) } else { u16::from_be_bytes(bytes) })
    };
    let u32_at = |at: usize| -> Option<u32> {
        let bytes: [u8; 4] = tiff.get(at..at + 4)?.try_into().ok()?;
        Some(if little { u32::from_le_bytes(bytes) } else { u32::from_be_bytes(bytes) })
    };
    let ifd = u32_at(4)? as usize;
    let count = u16_at(ifd)? as usize;
    for index in 0..count {
        let entry = ifd + 2 + index * 12;
        if u16_at(entry)? == tag {
            let length = u32_at(entry + 4)? as usize;
            if length <= 4 {
                return tiff.get(entry + 8..entry + 8 + length);
            }
            let offset = u32_at(entry + 8)? as usize;
            return tiff.get(offset..offset.checked_add(length)?);
        }
    }
    None
}

pub fn tiff_block(json: &[u8]) -> Vec<u8> {
    let mut tiff = Vec::with_capacity(22 + json.len());
    tiff.extend_from_slice(b"II*\0");
    tiff.extend_from_slice(&8u32.to_le_bytes());
    tiff.extend_from_slice(&1u16.to_le_bytes());
    tiff.extend_from_slice(&STICKER_TAG.to_le_bytes());
    tiff.extend_from_slice(&7u16.to_le_bytes());
    tiff.extend_from_slice(&(json.len() as u32).to_le_bytes());
    tiff.extend_from_slice(&22u32.to_le_bytes());
    tiff.extend_from_slice(json);
    tiff
}

fn simple_canvas(chunk: &Chunk<'_>) -> Option<(u32, u32, bool)> {
    let data = chunk.data;
    match &chunk.id {
        b"VP8 " => {
            if data.get(3..6)? != [0x9d, 0x01, 0x2a] {
                return None;
            }
            let width = u16::from_le_bytes(data.get(6..8)?.try_into().ok()?) & 0x3fff;
            let height = u16::from_le_bytes(data.get(8..10)?.try_into().ok()?) & 0x3fff;
            Some((u32::from(width), u32::from(height), false))
        }
        b"VP8L" => {
            if *data.first()? != 0x2f {
                return None;
            }
            let bits = u32::from_le_bytes(data.get(1..5)?.try_into().ok()?);
            let width = (bits & 0x3fff) + 1;
            let height = ((bits >> 14) & 0x3fff) + 1;
            let alpha = (bits >> 28) & 1 == 1;
            Some((width, height, alpha))
        }
        _ => None,
    }
}

pub fn push_chunk(out: &mut Vec<u8>, id: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(id);
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out.extend_from_slice(data);
    if data.len() & 1 == 1 {
        out.push(0);
    }
}

pub fn write(bytes: &[u8], info: &StickerInfo) -> Option<Vec<u8>> {
    let chunks = chunks(bytes)?;
    let json = serde_json::to_vec(info).ok()?;
    let exif = tiff_block(&json);
    let mut body = Vec::with_capacity(bytes.len() + exif.len() + 32);
    if let Some(header) = chunks.iter().find(|chunk| &chunk.id == b"VP8X") {
        let mut header = header.data.to_vec();
        *header.first_mut()? |= 0x08;
        push_chunk(&mut body, b"VP8X", &header);
        for chunk in chunks
            .iter()
            .filter(|chunk| !matches!(&chunk.id, b"VP8X" | b"EXIF"))
        {
            push_chunk(&mut body, &chunk.id, chunk.data);
        }
    } else {
        let image = chunks.first()?;
        let (width, height, alpha) = simple_canvas(image)?;
        let mut header = [0u8; 10];
        header[0] = 0x08 | if alpha { 0x10 } else { 0 };
        header[4..7].copy_from_slice(&(width - 1).to_le_bytes()[..3]);
        header[7..10].copy_from_slice(&(height - 1).to_le_bytes()[..3]);
        push_chunk(&mut body, b"VP8X", &header);
        push_chunk(&mut body, &image.id, image.data);
    }
    push_chunk(&mut body, b"EXIF", &exif);
    let mut out = Vec::with_capacity(body.len() + 12);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&((body.len() + 4) as u32).to_le_bytes());
    out.extend_from_slice(b"WEBP");
    out.extend_from_slice(&body);
    Some(out)
}

pub fn is_emoji_grapheme(grapheme: &str) -> bool {
    if grapheme.is_empty() || grapheme.chars().all(|c| c.is_ascii() && !matches!(c, '#' | '*' | '0'..='9')) {
        return false;
    }
    let has_vs16 = grapheme.contains('\u{FE0F}');
    let has_keycap = grapheme.contains('\u{20E3}');
    if has_keycap && grapheme.chars().next().is_some_and(|c| matches!(c, '#' | '*' | '0'..='9')) {
        return true;
    }
    grapheme.chars().any(|c| {
        let u = c as u32;
        matches!(
            u,
            0x1F1E6..=0x1F1FF
                | 0x1F300..=0x1FAFF
                | 0x2600..=0x27BF
                | 0x2B50
                | 0x2B55
                | 0x231A..=0x231B
                | 0x23E9..=0x23FA
                | 0x25AA..=0x25FE
                | 0x2934..=0x2935
                | 0x3030
                | 0x303D
                | 0x3297
                | 0x3299
        ) || (has_vs16 && matches!(u, 0x203C | 0x2049 | 0x2122 | 0x2139 | 0x2194..=0x21AA | 0x24C2))
    })
}

pub fn clean_emojis(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    for grapheme in text.graphemes(true) {
        if is_emoji_grapheme(grapheme) && !found.iter().any(|seen| seen == grapheme) {
            found.push(grapheme.to_owned());
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn minimal_vp8l_webp() -> Vec<u8> {
        let mut body = Vec::new();
        // Minimal synthetic VP8L header (width=4, height=4, alpha=1)
        let bits: u32 = 3u32 | (3u32 << 14) | (1u32 << 28);
        let mut vp8l = vec![0x2fu8];
        vp8l.extend_from_slice(&bits.to_le_bytes());
        vp8l.extend_from_slice(&[0u8; 4]);
        push_chunk(&mut body, b"VP8L", &vp8l);
        let mut out = Vec::new();
        out.extend_from_slice(b"RIFF");
        out.extend_from_slice(&((body.len() + 4) as u32).to_le_bytes());
        out.extend_from_slice(b"WEBP");
        out.extend_from_slice(&body);
        out
    }

    #[test]
    fn roundtrips_webp_sticker_metadata_and_cleans_emojis() {
        let info = StickerInfo {
            pack_id: "zapfast.test".into(),
            pack_name: "Ducks".into(),
            publisher: "ZFL".into(),
            emojis: vec!["🦆".into(), "😂".into()],
        };
        let webp = minimal_vp8l_webp();
        let tagged = write(&webp, &info).unwrap();
        assert_eq!(read(&tagged), Some(info));
        assert_eq!(clean_emojis("😂 lol 😂🐸 ❤️"), vec!["😂", "🐸", "❤️"]);
        assert!(read(b"not webp").is_none());
    }
}
