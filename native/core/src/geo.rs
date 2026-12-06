//! Offline coordinate & map link parser (derived from crmne/zapfast src/geo.rs).

/// A spot on earth, in degrees.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub latitude: f64,
    pub longitude: f64,
}

impl Spot {
    pub fn text(self) -> String {
        format!("{:.5}, {:.5}", self.latitude, self.longitude)
    }

    fn is_on_earth(self) -> bool {
        self.latitude.is_finite()
            && self.longitude.is_finite()
            && (-90.0..=90.0).contains(&self.latitude)
            && (-180.0..=180.0).contains(&self.longitude)
    }
}

/// Parses coordinates or Google/Apple/OSM/`geo:` map links without network calls.
pub fn spot(text: &str) -> Option<Spot> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    link(text)
        .or_else(|| pair(text))
        .filter(|spot| spot.is_on_earth())
}

pub fn map_url(spot: Spot) -> String {
    let (latitude, longitude) = (spot.latitude, spot.longitude);
    format!(
        "https://www.openstreetmap.org/?mlat={latitude}&mlon={longitude}#map=16/{latitude}/{longitude}"
    )
}

pub fn is_short_link(text: &str) -> bool {
    let Ok(url) = url::Url::parse(text.trim()) else {
        return false;
    };
    matches!(url.scheme(), "http" | "https")
        && url.host_str().is_some_and(|host| {
            let host = host.trim_end_matches('.').to_ascii_lowercase();
            matches!(
                host.as_str(),
                "goo.gl" | "maps.app.goo.gl" | "app.goo.gl" | "g.co" | "g.page"
            )
        })
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Service {
    Google,
    Apple,
    OpenStreetMap,
}

fn service(url: &url::Url) -> Option<Service> {
    let host = url.host_str()?.trim_end_matches('.').to_ascii_lowercase();
    if matches!(host.as_str(), "maps.apple.com" | "maps.apple") {
        return Some(Service::Apple);
    }
    if matches!(
        host.as_str(),
        "openstreetmap.org" | "www.openstreetmap.org" | "osm.org" | "www.osm.org"
    ) {
        return Some(Service::OpenStreetMap);
    }
    let (maps_host, rest) = match host.strip_prefix("maps.") {
        Some(rest) => (true, rest),
        None => (false, host.strip_prefix("www.").unwrap_or(&host)),
    };
    let tld = rest.strip_prefix("google.")?;
    let letters = |label: &str, lengths: std::ops::RangeInclusive<usize>| {
        lengths.contains(&label.len()) && label.chars().all(|c| c.is_ascii_alphabetic())
    };
    let tld_ok = match tld.split('.').collect::<Vec<_>>().as_slice() {
        [country] => letters(country, 2..=3),
        ["co" | "com", country] => letters(country, 2..=2),
        _ => false,
    };
    let path_ok = maps_host || url.path() == "/maps" || url.path().starts_with("/maps/");
    (tld_ok && path_ok).then_some(Service::Google)
}

fn link(text: &str) -> Option<Spot> {
    let url = url::Url::parse(text).ok()?;
    if url.scheme() == "geo" {
        return geo_uri(&url);
    }
    if !matches!(url.scheme(), "http" | "https") {
        return None;
    }
    match service(&url)? {
        Service::Google => marked_place(text)
            .or_else(|| url.path().split_once("/@").and_then(|(_, rest)| two(rest)))
            .or_else(|| {
                query_spot(
                    &url,
                    &["q", "ll", "query", "daddr", "destination", "center"],
                )
            }),
        Service::Apple => query_spot(&url, &["ll", "q", "daddr", "sll", "coordinate"]),
        Service::OpenStreetMap => {
            query_spot(&url, &[]).or_else(|| url.fragment().and_then(openstreetmap_position))
        }
    }
}

fn geo_uri(url: &url::Url) -> Option<Spot> {
    let coordinates = url.path().split(';').next().unwrap_or_default();
    let spot = two(coordinates)?;
    let asked = url
        .query_pairs()
        .find(|(key, _)| key == "q")
        .and_then(|(_, value)| pair(value.split('(').next().unwrap_or_default()));
    match asked {
        Some(asked) if spot.latitude == 0.0 && spot.longitude == 0.0 => Some(asked),
        _ => Some(spot),
    }
}

fn marked_place(text: &str) -> Option<Spot> {
    let latitude = number(between(text, "!3d", "!")?)?;
    let longitude = number(between(text, "!4d", "!")?)?;
    Some(Spot { latitude, longitude })
}

fn between<'a>(text: &'a str, start: &str, end: &str) -> Option<&'a str> {
    let (_, rest) = text.split_once(start)?;
    Some(rest.split_once(end).map_or(rest, |(head, _)| head))
}

fn openstreetmap_position(fragment: &str) -> Option<Spot> {
    let (_, rest) = fragment.strip_prefix("map=")?.split_once('/')?;
    let rest = rest.split('&').next().unwrap_or(rest);
    let mut parts = rest.split('/');
    joined(parts.next()?, parts.next()?)
}

fn query_spot(url: &url::Url, keys: &[&str]) -> Option<Spot> {
    let mut latitude = None;
    let mut longitude = None;
    for (key, value) in url.query_pairs() {
        match key.as_ref() {
            "mlat" => latitude = number(&value),
            "mlon" => longitude = number(&value),
            key if keys.contains(&key) => {
                if let Some(spot) = pair(&value) {
                    return Some(spot);
                }
            }
            _ => {}
        }
    }
    Some(Spot {
        latitude: latitude?,
        longitude: longitude?,
    })
}

fn two(chunk: &str) -> Option<Spot> {
    let mut parts = chunk.split(',');
    let latitude = number(parts.next()?)?;
    let longitude = number(parts.next()?)?;
    Some(Spot { latitude, longitude })
}

fn pair(text: &str) -> Option<Spot> {
    let tokens: Vec<&str> = text.split_whitespace().collect();
    match tokens.as_slice() {
        [latitude, longitude] => joined(latitude.strip_suffix(',').unwrap_or(latitude), longitude),
        [single] => {
            let mut readings = single
                .char_indices()
                .filter(|(_, c)| *c == ',')
                .filter_map(|(idx, _)| joined(&single[..idx], &single[idx + 1..]));
            let first = readings.next()?;
            readings.all(|other| other == first).then_some(first)
        }
        _ => None,
    }
}

fn joined(latitude: &str, longitude: &str) -> Option<Spot> {
    Some(Spot {
        latitude: number(latitude)?,
        longitude: number(longitude)?,
    })
}

fn number(token: &str) -> Option<f64> {
    let token = token.trim();
    match token.strip_suffix(',') {
        Some(bare) => parse(bare).or_else(|| parse(token)),
        None => parse(token),
    }
}

fn parse(token: &str) -> Option<f64> {
    if token.is_empty() {
        return None;
    }
    let negative = token.starts_with('-');
    let digits = token.strip_prefix(['-', '+']).unwrap_or(token);
    let normalized = match (digits.contains('.'), digits.contains(',')) {
        (true, true) => digits.replace('.', "").replace(',', "."),
        (false, true) => digits.replace(',', "."),
        _ => digits.to_owned(),
    };
    if normalized.is_empty()
        || normalized.matches('.').count() > 1
        || !normalized.chars().all(|c| c.is_ascii_digit() || c == '.')
    {
        return None;
    }
    let value: f64 = normalized.parse().ok()?;
    value
        .is_finite()
        .then_some(if negative { -value } else { value })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coordinates_and_links_parse_accurately() {
        assert_eq!(spot("-23.5505, -46.6333"), Some(Spot { latitude: -23.5505, longitude: -46.6333 }));
        assert_eq!(spot("-23,5505,-46,6333"), Some(Spot { latitude: -23.5505, longitude: -46.6333 }));
        assert_eq!(spot("12,5,7"), None);
        assert_eq!(spot("91.0, 0.0"), None);
        assert_eq!(
            spot("https://www.google.com/maps/@37.7749,-122.4194,15z"),
            Some(Spot { latitude: 37.7749, longitude: -122.4194 })
        );
        assert_eq!(
            spot("https://maps.apple.com/?ll=51.5074,-0.1278"),
            Some(Spot { latitude: 51.5074, longitude: -0.1278 })
        );
        assert_eq!(
            spot("geo:0,0?q=35.6762,139.6503(Tokyo)"),
            Some(Spot { latitude: 35.6762, longitude: 139.6503 })
        );
        assert!(is_short_link("https://maps.app.goo.gl/xyz"));
        assert!(!is_short_link("https://example.org/xyz"));
    }
}
