//! The proxy RustCord's connections go through, if the user set one.
//!
//! Three kinds of connection leave this program, and all of them have to go
//! through the same proxy, or the client is half-reachable:
//!
//! - Discord's API and the login page's own requests, over the browser-shaped
//!   client (`http::discord_client`);
//! - everything else (pictures, themes, the plugin registry, translations,
//!   updates), over ordinary clients;
//! - the login page's own files (its scripts and styles), which the embedded
//!   browser fetches by itself, without RustCord in between.
//!
//! So the address is kept here, once, and each of those three asks for it.

use std::sync::RwLock;

/// The proxy's address, with its scheme (`http://127.0.0.1:7890`,
/// `socks5://127.0.0.1:1080`), or `None` for a direct connection.
static PROXY: RwLock<Option<String>> = RwLock::new(None);

/// Addresses that always go direct, whatever the proxy is: the ones on this
/// PC, where a proxy would only get in the way.
const LOCAL: [&str; 4] = ["localhost", "127.0.0.1", "0.0.0.0", "::1"];

/// The proxy in effect, if any.
pub fn current() -> Option<String> {
    PROXY.read().ok().and_then(|p| p.clone())
}

/// Sets the proxy (or clears it, with `None`).
///
/// An address that can't be used is refused here, so a mistake is reported
/// where the user made it, and not later as a connection that fails.
pub fn set(url: Option<&str>) -> Result<(), String> {
    let url = match url {
        Some(url) => {
            let url = url.trim();
            if url.is_empty() {
                None
            } else {
                let parsed = parse(url)?;
                Some(parsed)
            }
        }
        None => None,
    };
    let mut proxy = PROXY.write().map_err(|_| "the proxy's lock is poisoned")?;
    *proxy = url.clone();
    if let Some(url) = &url {
        log::info!("proxy: {}", url);
    } else {
        log::info!("proxy: none (direct)");
    }
    Ok(())
}

/// The address, checked and put in the shape the clients want:
/// `http://host:port` or `socks5://host:port`.
///
/// The proxy is usually on this PC (a Clash, a V2Ray, a sing-box), so a
/// local address is the ordinary case, not a mistake.
fn parse(url: &str) -> Result<String, String> {
    let (scheme, rest) = url.split_once("://").ok_or_else(|| "the address needs a scheme (http:// or socks5://)".to_string())?;
    let scheme = scheme.to_ascii_lowercase();
    if !matches!(scheme.as_str(), "http" | "https" | "socks5" | "socks5h") {
        return Err(format!("{scheme}:// isn't a proxy RustCord knows (http://, https://, socks5://)"));
    }
    let host_port = rest.split('/').next().unwrap_or(rest).trim();
    if host_port.is_empty() {
        return Err("the address needs a host (http://127.0.0.1:7890)".to_string());
    }
    if !host_port.contains(':') {
        return Err("the address needs a port (http://127.0.0.1:7890)".to_string());
    }
    // The scheme the clients take: an https proxy is reached the way an http
    // one is (the tunnel's own TLS is the proxy's business).
    let scheme = if scheme == "socks5h" { "socks5".to_string() } else { scheme };
    Ok(format!("{scheme}://{host_port}"))
}

/// The proxy as the embedded browser wants it: the host and the port, and
/// whether it is reached over HTTP CONNECT or SOCKS v5.
pub fn for_browser() -> Option<(String, String, bool)> {
    let url = current()?;
    let (scheme, rest) = url.split_once("://")?;
    let host_port = rest.split('/').next().unwrap_or(rest).trim();
    let (host, port) = host_port.split_once(':')?;
    Some((host.to_string(), port.to_string(), scheme.eq_ignore_ascii_case("socks5")))
}

/// Puts the proxy on a builder for Discord's own client, if there is one.
pub fn apply_wreq(builder: &mut wreq::ClientBuilder) -> &mut wreq::ClientBuilder {
    let Some(url) = current() else { return builder };
    // A socks proxy is told as "http": that is how a client is told to reach
    // it (the tunnel's own protocol is the proxy's business).
    let proxy = if url.starts_with("socks5://") {
        wreq::Proxy::http(url.as_str())
    } else {
        wreq::Proxy::all(url.as_str())
    };
    match proxy {
        Ok(proxy) => builder.proxy(proxy.no_proxy(wreq::NoProxy::from_string(&LOCAL))),
        Err(e) => {
            log::warn!("proxy: {} couldn't be used ({e}); connecting directly", url);
            builder
        }
    }
}

/// Puts the proxy on a builder for the ordinary clients, if there is one.
pub fn apply_reqwest(builder: &mut reqwest::ClientBuilder) -> &mut reqwest::ClientBuilder {
    let Some(url) = current() else { return builder };
    let proxy = if url.starts_with("socks5://") {
        reqwest::Proxy::http(url.as_str())
    } else {
        reqwest::Proxy::all(url.as_str())
    };
    match proxy {
        Ok(proxy) => builder.proxy(proxy.no_proxy(reqwest::NoProxy::from_string(&LOCAL))),
        Err(e) => {
            log::warn!("proxy: {} couldn't be used ({e}); connecting directly", url);
            builder
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The address is checked where the user typed it, so a mistake is
    /// reported there and not later as a connection that fails.
    #[test]
    fn an_address_needs_a_scheme_a_host_and_a_port() {
        assert!(parse("127.0.0.1:7890").is_err());
        assert!(parse("http://").is_err());
        assert!(parse("http://example.test").is_err());
        assert!(parse("ftp://example.test:21").is_err());
        assert!(parse("http://example.test:8080").is_ok());
        assert!(parse("socks5://example.test:1080").is_ok());
    }

    /// The proxy is usually on this PC (a Clash, a V2Ray): that is the
    /// ordinary case, not a mistake.
    #[test]
    fn a_proxy_on_this_pc_is_taken_as_it_is() {
        assert_eq!(parse("http://127.0.0.1:7890").unwrap(), "http://127.0.0.1:7890");
        assert_eq!(parse("http://localhost:7890").unwrap(), "http://localhost:7890");
    }

    /// The address goes to the clients the way they want it.
    #[test]
    fn the_scheme_is_kept_as_the_clients_want_it() {
        assert_eq!(parse("HTTP://example.test:8080").unwrap(), "http://example.test:8080");
        assert_eq!(parse("socks5h://example.test:1080").unwrap(), "socks5://example.test:1080");
    }
}
