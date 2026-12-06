//! Real proxy routing (HTTP CONNECT, SOCKS5, SOCKS5H), NO_PROXY matching, and RFC 8305
//! Happy Eyeballs family interleaving (TASK-0006 / DEF-0061, crmne/zapfast proxy.rs + transport.rs).

use std::collections::VecDeque;
use std::io::{Read, Write};
use std::net::{IpAddr, SocketAddr, TcpStream};
use std::time::Duration;

pub const HEAD_START: Duration = Duration::from_millis(250);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(20);
const MAX_REPLY: usize = 8 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProxyScheme {
    Http,
    Socks5,
    Socks5h,
}

#[derive(Clone, PartialEq, Eq)]
pub struct ProxyConfig {
    pub scheme: ProxyScheme,
    pub host: String,
    pub port: u16,
    pub auth: Option<(String, String)>,
    url: String,
}

impl std::fmt::Debug for ProxyConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.redacted())
    }
}

impl ProxyConfig {
    pub fn parse(value: &str) -> Result<Self, String> {
        let value = value.trim();
        if value.is_empty() {
            return Err("Proxy address is empty".to_owned());
        }
        let with_scheme = if value.contains("://") {
            value.to_owned()
        } else {
            format!("http://{value}")
        };
        let url = url::Url::parse(&with_scheme)
            .map_err(|_| "Enter a proxy address like socks5://127.0.0.1:1080".to_owned())?;
        let scheme = match url.scheme() {
            "http" => ProxyScheme::Http,
            "socks5" | "socks" => ProxyScheme::Socks5,
            "socks5h" => ProxyScheme::Socks5h,
            _ => return Err("Use an http://, socks5://, or socks5h:// proxy".to_owned()),
        };
        let host = url
            .host_str()
            .filter(|h| !h.is_empty())
            .ok_or_else(|| "The proxy address needs a host".to_owned())?
            .trim_start_matches('[')
            .trim_end_matches(']')
            .to_owned();
        if !matches!(url.path(), "" | "/") || url.query().is_some() {
            return Err("A proxy address has no path".to_owned());
        }
        let port = match scheme {
            ProxyScheme::Http => url.port_or_known_default().unwrap_or(80),
            ProxyScheme::Socks5 | ProxyScheme::Socks5h => url.port().unwrap_or(1080),
        };
        let auth = (!url.username().is_empty()).then(|| {
            (
                percent_decode(url.username()),
                percent_decode(url.password().unwrap_or("")),
            )
        });
        let scheme_name = match scheme {
            ProxyScheme::Http => "http",
            ProxyScheme::Socks5 => "socks5",
            ProxyScheme::Socks5h => "socks5h",
        };
        let credentials = match url.password() {
            Some(password) if !url.username().is_empty() => {
                format!("{}:{password}@", url.username())
            }
            _ if !url.username().is_empty() => format!("{}@", url.username()),
            _ => String::new(),
        };
        let host_part = if host.contains(':') {
            format!("[{host}]")
        } else {
            host.clone()
        };
        Ok(Self {
            scheme,
            url: format!("{scheme_name}://{credentials}{host_part}:{port}"),
            host,
            port,
            auth,
        })
    }

    pub fn url(&self) -> &str {
        &self.url
    }

    /// Password-redacted representation safe for UI display and diagnostic logs.
    pub fn redacted(&self) -> String {
        match (&self.auth, self.url.split_once('@')) {
            (Some((user, _)), Some((_, rest))) => {
                let scheme = self.url.split("://").next().unwrap_or("http");
                format!("{scheme}://{user}:***@{rest}")
            }
            _ => self.url.clone(),
        }
    }

    /// Builds HTTP CONNECT request bytes (including Proxy-Authorization Basic header if auth present).
    pub fn build_http_connect_request(&self, target_host: &str, target_port: u16) -> Vec<u8> {
        let target = if target_host.contains(':') {
            format!("[{target_host}]:{target_port}")
        } else {
            format!("{target_host}:{target_port}")
        };
        let mut req = format!("CONNECT {target} HTTP/1.1\r\nHost: {target}\r\n");
        if let Some((user, password)) = &self.auth {
            let token = base64_encode(format!("{user}:{password}").as_bytes());
            req.push_str(&format!("Proxy-Authorization: Basic {token}\r\n"));
        }
        req.push_str("\r\n");
        req.into_bytes()
    }

    /// Synchronous proxy TCP tunnel establishment (used by ureq CDN / link-preview & C sockets).
    pub fn connect_tunnel_blocking(&self, target_host: &str, target_port: u16) -> std::io::Result<TcpStream> {
        let addr: SocketAddr = format!("{}:{}", self.host, self.port)
            .parse()
            .or_else(|_| {
                std::net::ToSocketAddrs::to_socket_addrs(&(self.host.as_str(), self.port))?
                    .next()
                    .ok_or_else(|| std::io::Error::other("could not resolve proxy host"))
            })?;
        let mut stream = TcpStream::connect_timeout(&addr, CONNECT_TIMEOUT)?;
        let _ = stream.set_nodelay(true);
        let _ = stream.set_read_timeout(Some(CONNECT_TIMEOUT));
        let _ = stream.set_write_timeout(Some(CONNECT_TIMEOUT));
        match self.scheme {
            ProxyScheme::Http => self.http_handshake_blocking(&mut stream, target_host, target_port)?,
            ProxyScheme::Socks5 | ProxyScheme::Socks5h => {
                self.socks5_handshake_blocking(&mut stream, target_host, target_port)?
            }
        }
        Ok(stream)
    }

    fn http_handshake_blocking(&self, stream: &mut TcpStream, host: &str, port: u16) -> std::io::Result<()> {
        let req = self.build_http_connect_request(host, port);
        stream.write_all(&req)?;
        stream.flush()?;
        let mut reply = Vec::with_capacity(256);
        let mut byte = [0u8; 1];
        while !reply.ends_with(b"\r\n\r\n") {
            if reply.len() >= MAX_REPLY {
                return Err(std::io::Error::other("The proxy sent an oversized reply"));
            }
            stream.read_exact(&mut byte)?;
            reply.push(byte[0]);
        }
        let status_line = String::from_utf8_lossy(&reply);
        let status = status_line
            .lines()
            .next()
            .and_then(|line| line.split_whitespace().nth(1))
            .and_then(|code| code.parse::<u16>().ok());
        match status {
            Some(200..=299) => Ok(()),
            Some(407) => Err(std::io::Error::other("Proxy rejected credentials (407)")),
            Some(code) => Err(std::io::Error::other(format!("Proxy refused tunnel ({code})"))),
            None => Err(std::io::Error::other("Proxy did not speak HTTP")),
        }
    }

    fn socks5_handshake_blocking(&self, stream: &mut TcpStream, host: &str, port: u16) -> std::io::Result<()> {
        let greeting: &[u8] = if self.auth.is_some() { &[5, 2, 0, 2] } else { &[5, 1, 0] };
        stream.write_all(greeting)?;
        let mut choice = [0u8; 2];
        stream.read_exact(&mut choice)?;
        if choice[0] != 5 {
            return Err(std::io::Error::other("Proxy did not speak SOCKS5"));
        }
        match (choice[1], &self.auth) {
            (0, _) => {}
            (2, Some((user, pass))) => {
                let (u, p) = (user.as_bytes(), pass.as_bytes());
                if u.len() > 255 || p.len() > 255 {
                    return Err(std::io::Error::other("SOCKS5 credentials too long"));
                }
                let mut login = vec![1, u.len() as u8];
                login.extend_from_slice(u);
                login.push(p.len() as u8);
                login.extend_from_slice(p);
                stream.write_all(&login)?;
                let mut status = [0u8; 2];
                stream.read_exact(&mut status)?;
                if status[1] != 0 {
                    return Err(std::io::Error::other("SOCKS5 authentication failed"));
                }
            }
            (2, None) => return Err(std::io::Error::other("SOCKS5 proxy requires credentials")),
            _ => return Err(std::io::Error::other("No usable SOCKS5 auth method")),
        }
        let mut req = vec![5, 1, 0];
        if self.scheme == ProxyScheme::Socks5 && let Ok(ip) = host.parse::<IpAddr>() {
            match ip {
                IpAddr::V4(v4) => {
                    req.push(1);
                    req.extend_from_slice(&v4.octets());
                }
                IpAddr::V6(v6) => {
                    req.push(4);
                    req.extend_from_slice(&v6.octets());
                }
            }
        } else {
            let name = host.as_bytes();
            if name.len() > 255 {
                return Err(std::io::Error::other("Host name too long for SOCKS5"));
            }
            req.push(3);
            req.push(name.len() as u8);
            req.extend_from_slice(name);
        }
        req.extend_from_slice(&port.to_be_bytes());
        stream.write_all(&req)?;
        let mut head = [0u8; 4];
        stream.read_exact(&mut head)?;
        if head[0] != 5 || head[1] != 0 {
            return Err(std::io::Error::other(format!("SOCKS5 connect error {}", head[1])));
        }
        let skip = match head[3] {
            1 => 6,
            4 => 18,
            3 => {
                let mut len = [0u8; 1];
                stream.read_exact(&mut len)?;
                len[0] as usize + 2
            }
            _ => return Err(std::io::Error::other("Unknown SOCKS5 address type")),
        };
        let mut rest = vec![0u8; skip];
        stream.read_exact(&mut rest)?;
        Ok(())
    }
}

pub fn bypassed(host: &str, no_proxy: &str) -> bool {
    no_proxy.split(',').map(str::trim).any(|entry| {
        let entry = entry.trim_start_matches("*.").trim_start_matches('.');
        entry == "*"
            || (!entry.is_empty() && (host == entry || host.ends_with(&format!(".{entry}"))))
    })
}

/// RFC 8305 Happy Eyeballs interleaving: alternates IPv6 and IPv4 while keeping resolver preference first.
pub fn happy_eyeballs_interleave(addrs: Vec<SocketAddr>) -> Vec<SocketAddr> {
    let mut prefer_v6 = addrs.first().is_some_and(SocketAddr::is_ipv6);
    let mut v6 = VecDeque::new();
    let mut v4 = VecDeque::new();
    for addr in addrs {
        if addr.is_ipv6() {
            v6.push_back(addr);
        } else {
            v4.push_back(addr);
        }
    }
    let mut ordered = Vec::with_capacity(v6.len() + v4.len());
    loop {
        let next = if prefer_v6 {
            v6.pop_front().or_else(|| v4.pop_front())
        } else {
            v4.pop_front().or_else(|| v6.pop_front())
        };
        let Some(addr) = next else {
            return ordered;
        };
        ordered.push(addr);
        prefer_v6 = !prefer_v6;
    }
}

fn percent_decode(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && let Some(b) = value.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok())
        {
            out.push(b);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn base64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity((input.len() + 2) / 3 * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = chunk.get(1).copied().unwrap_or(0) as u32;
        let b2 = chunk.get(2).copied().unwrap_or(0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 0x3f) as usize] as char);
        out.push(TABLE[((n >> 12) & 0x3f) as usize] as char);
        out.push(if chunk.len() > 1 { TABLE[((n >> 6) & 0x3f) as usize] as char } else { '=' });
        out.push(if chunk.len() > 2 { TABLE[(n & 0x3f) as usize] as char } else { '=' });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    #[test]
    fn proxy_parses_redacts_password_and_bypasses_no_proxy() {
        let p = ProxyConfig::parse("socks5h://alice:s3cret@127.0.0.1:1080").unwrap();
        assert_eq!(p.redacted(), "socks5h://alice:***@127.0.0.1:1080");
        assert!(!p.redacted().contains("s3cret"));
        assert!(ProxyConfig::parse("ftp://127.0.0.1:21").is_err());
        assert!(ProxyConfig::parse("http://127.0.0.1:8080/badpath").is_err());
        assert!(bypassed("web.whatsapp.com", "*.whatsapp.com"));
        assert!(!bypassed("example.org", "*.whatsapp.com"));
    }

    #[test]
    fn happy_eyeballs_alternates_families_preserving_first_preference() {
        let addrs: Vec<SocketAddr> = vec![
            "[2001:db8::1]:443".parse().unwrap(),
            "[2001:db8::2]:443".parse().unwrap(),
            "1.1.1.1:443".parse().unwrap(),
            "2.2.2.2:443".parse().unwrap(),
        ];
        let mixed = happy_eyeballs_interleave(addrs);
        assert!(mixed[0].is_ipv6());
        assert!(mixed[1].is_ipv4());
        assert!(mixed[2].is_ipv6());
        assert!(mixed[3].is_ipv4());
    }

    #[test]
    fn real_loopback_http_and_socks5_tunnels_verify_wire_protocol() {
        // 1. Live loopback HTTP CONNECT proxy with Basic auth verification
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let srv = std::thread::spawn(move || {
            let (mut sock, _) = listener.accept().unwrap();
            let mut buf = [0u8; 512];
            let n = sock.read(&mut buf).unwrap();
            let req = String::from_utf8_lossy(&buf[..n]);
            assert!(req.contains("CONNECT web.whatsapp.com:443 HTTP/1.1"));
            assert!(req.contains("Proxy-Authorization: Basic "));
            sock.write_all(b"HTTP/1.1 200 Connection Established\r\n\r\n").unwrap();
        });
        let p = ProxyConfig::parse(&format!("http://user:pw@127.0.0.1:{port}")).unwrap();
        assert!(p.connect_tunnel_blocking("web.whatsapp.com", 443).is_ok());
        srv.join().unwrap();

        // 2. Live loopback SOCKS5h proxy handshake verification
        let s_listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let s_port = s_listener.local_addr().unwrap().port();
        let s_srv = std::thread::spawn(move || {
            let (mut sock, _) = s_listener.accept().unwrap();
            let mut g = [0u8; 3];
            sock.read_exact(&mut g).unwrap();
            assert_eq!(g, [5, 1, 0]);
            sock.write_all(&[5, 0]).unwrap();
            let mut req = [0u8; 64];
            let n = sock.read(&mut req).unwrap();
            assert_eq!(req[0], 5);
            assert_eq!(req[1], 1);
            assert_eq!(req[3], 3); // domain name (socks5h)
            assert!(n > 7);
            sock.write_all(&[5, 0, 0, 1, 127, 0, 0, 1, 0, 80]).unwrap();
        });
        let sp = ProxyConfig::parse(&format!("socks5h://127.0.0.1:{s_port}")).unwrap();
        assert!(sp.connect_tunnel_blocking("web.whatsapp.com", 443).is_ok());
        s_srv.join().unwrap();
    }
}
