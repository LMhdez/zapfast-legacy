//! Bounded read-only adapter for the pinned MIT ZapFast sticker_meta module.
//! The qualification workflow supplies that exact source and its license.
//! No image decoding, network access, EXIF rewriting or account data.
mod sticker_meta;
pub use sticker_meta::StickerInfo;

const MAX_FILE: usize = 1024 * 1024;
const MAX_EXIF: usize = 64 * 1024;
const MAX_CHUNKS: usize = 512;
const MAX_STRING: usize = 1024;
const MAX_EMOJIS: usize = 64;

fn admissible(bytes: &[u8]) -> bool {
    if !(12..=MAX_FILE).contains(&bytes.len())
        || &bytes[..4] != b"RIFF" || &bytes[8..12] != b"WEBP"
    { return false; }
    let declared = u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as u64;
    if declared + 8 != bytes.len() as u64 { return false; }
    let (mut pos,mut count,mut exif)=(12usize,0usize,0usize);
    while pos < bytes.len() {
        let Some(start)=pos.checked_add(8) else {return false;};
        let Some(header)=bytes.get(pos..start) else {return false;};
        count+=1;
        if count>MAX_CHUNKS {return false;}
        let size=u32::from_le_bytes(header[4..8].try_into().unwrap()) as usize;
        let Some(end)=start.checked_add(size) else {return false;};
        let Some(next)=end.checked_add(size & 1) else {return false;};
        if next>bytes.len() {return false;}
        if &header[..4]==b"EXIF" {
            exif+=1;
            if exif>1 || size==0 || size>MAX_EXIF {return false;}
        }
        pos=next;
    }
    pos==bytes.len() && exif==1
}

pub fn read_bounded(bytes: &[u8]) -> Option<StickerInfo> {
    if !admissible(bytes) {return None;}
    let info=sticker_meta::read(bytes)?;
    if [&info.pack_id,&info.pack_name,&info.publisher].iter().any(|s|s.len()>MAX_STRING)
        || info.emojis.len()>MAX_EMOJIS || info.emojis.iter().any(|s|s.len()>64)
    {return None;}
    Some(info)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn chunk(body:&mut Vec<u8>,name:&[u8;4],data:&[u8]) {
        body.extend_from_slice(name);
        body.extend_from_slice(&(data.len() as u32).to_le_bytes());
        body.extend_from_slice(data);
        if data.len()&1==1 {body.push(0);}
    }
    fn riff(body:&[u8])->Vec<u8> {
        let mut b=b"RIFF".to_vec();
        b.extend_from_slice(&((body.len()+4) as u32).to_le_bytes());
        b.extend_from_slice(b"WEBP");b.extend_from_slice(body);b
    }
    fn exif(json:&[u8])->Vec<u8> {
        let mut b=Vec::new();chunk(&mut b,b"EXIF",json);riff(&b)
    }
    #[test] fn actual_metadata_only() {
        let b=exif(br#"{"sticker-pack-id":"fixture","emojis":["a"]}"#);
        let i=read_bounded(&b).unwrap();
        assert_eq!(i.pack_id,"fixture");assert_eq!(i.emojis,vec!["a"]);
        assert!(read_bounded(&riff(&[])).is_none());
    }
    #[test] fn length_padding_and_size() {
        let mut b=exif(b"{}");b[4]=0;assert!(read_bounded(&b).is_none());
        let mut b=exif(b"{} ");b.pop();assert!(read_bounded(&b).is_none());
        let mut b=exif(b"{}");b[16..20].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(read_bounded(&b).is_none());
        assert!(read_bounded(&vec![0;MAX_FILE+1]).is_none());
        assert!(read_bounded(&exif(&vec![0;MAX_EXIF+1])).is_none());
    }
    #[test] fn duplicates_chunk_limit_and_metadata_limits() {
        let mut b=Vec::new();chunk(&mut b,b"EXIF",b"{}");chunk(&mut b,b"EXIF",b"{}");
        assert!(read_bounded(&riff(&b)).is_none());
        let mut b=Vec::new();for _ in 0..MAX_CHUNKS {chunk(&mut b,b"JUNK",b"");}
        chunk(&mut b,b"EXIF",b"{}");assert!(read_bounded(&riff(&b)).is_none());
        let json=serde_json::json!({"sticker-pack-name":"x".repeat(MAX_STRING+1)});
        assert!(read_bounded(&exif(&serde_json::to_vec(&json).unwrap())).is_none());
        let json=serde_json::json!({"emojis":vec!["a";MAX_EMOJIS+1]});
        assert!(read_bounded(&exif(&serde_json::to_vec(&json).unwrap())).is_none());
    }
    #[test] fn tiff_untrusted_offset() {
        let mut tiff=b"II*\0".to_vec();tiff.extend_from_slice(&u32::MAX.to_le_bytes());
        assert!(read_bounded(&exif(&tiff)).is_none());
    }
}
