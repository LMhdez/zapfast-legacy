//! Bounded GIPHY catalog decoding for the native GIF media picker.
use serde_json::{Value, json};

pub const PAGE_LIMIT: usize = 24;
pub const MAX_RENDITION_BYTES: u64 = 8 * 1024 * 1024;

pub fn media_url(raw: &str) -> Option<url::Url> {
    if raw.len() > 2048 { return None; }
    let url = url::Url::parse(raw).ok()?;
    if url.scheme() != "https" || !url.username().is_empty() || url.password().is_some()
        || url.port().is_some() || url.fragment().is_some()
        || !matches!(url.host_str()?, "media.giphy.com" | "media0.giphy.com" | "media1.giphy.com"
            | "media2.giphy.com" | "media3.giphy.com" | "media4.giphy.com" | "i.giphy.com")
        || !url.path().ends_with(".mp4") {
        return None;
    }
    Some(url)
}

pub fn page(raw: &[u8], offset: usize) -> Option<Value> {
    if raw.len() > 262_144 || offset > 4_999 { return None; }
    let root: Value = serde_json::from_slice(raw).ok()?;
    let data = root.get("data")?.as_array()?;
    if data.len() > PAGE_LIMIT || root.pointer("/pagination/offset")?.as_u64()? != offset as u64 {
        return None;
    }
    let total = root.pointer("/pagination/total_count")?.as_u64()?;
    let next = offset + data.len();
    let mut ids = std::collections::BTreeSet::new();
    let mut rows = Vec::new();
    for row in data {
        let Some(id) = row.get("id").and_then(Value::as_str)
            .filter(|id| !id.is_empty() && id.len() <= 80 && id.bytes().all(|n| n.is_ascii_alphanumeric())) else { continue; };
        let candidates = ["/images/fixed_width_small", "/images/fixed_width"];
        let rendition = candidates.iter().filter_map(|path| row.pointer(path)).find_map(|data| {
            let url = media_url(data.get("mp4")?.as_str()?)?;
            let number = |key| data.get(key)?.as_str()?.parse::<u64>().ok();
            let size = number("mp4_size")?;
            let (width, height) = (number("width")?, number("height")?);
            (size > 0 && size <= MAX_RENDITION_BYTES && (1..=480).contains(&width) && (1..=480).contains(&height))
                .then_some((url, size))
        });
        let Some((url, size)) = rendition else { continue; };
        if !ids.insert(id) { continue; }
        let title: String = row.get("title").and_then(Value::as_str).unwrap_or("GIF")
            .chars().filter(|ch| !ch.is_control()).take(100).collect();
        rows.push(json!({"id":id,"title":title,"url":url.as_str(),"bytes":size}));
    }
    Some(json!({"rows":rows,"next":(!data.is_empty() && next <= 4_999 && (next as u64) < total).then_some(next)}))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn catalog_rows_preserve_only_pinned_https_video_and_pagination() {
        let fixture = json!({"pagination":{"offset":24,"total_count":29},"data":[
            {"id":"Good","title":"A cat","images":{"fixed_width_small":{
                "mp4":"https://media3.giphy.com/media/Good/100w.mp4","mp4_size":"1024","width":"100","height":"90"
            }}},
            {"id":"Outside","images":{"fixed_width_small":{
                "mp4":"https://media.giphy.com.example.test/no.mp4","mp4_size":"1024","width":"100","height":"90"
            }}},
            {"id":"Oversize","images":{"fixed_width_small":{
                "mp4":"https://media.giphy.com/media/x/100w.mp4","mp4_size":"9000000","width":"100","height":"90"
            }}}
        ]});
        let bytes = fixture.to_string();
        let result = page(bytes.as_bytes(),24).unwrap();
        assert_eq!(result["next"],27);
        assert_eq!(result["rows"].as_array().unwrap().len(),1);
        assert_eq!(result["rows"][0]["id"],"Good");
        assert!(page(bytes.as_bytes(),0).is_none());
        assert!(media_url("http://media.giphy.com/1.mp4").is_none());
        assert!(media_url("https://media.giphy.com/1.gif").is_none());
    }
}
