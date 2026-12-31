#[allow(unused_imports)]
use super::*;

pub(super) fn is_ip_host(host: &str) -> bool {
    host.trim_matches(['[', ']']).parse::<IpAddr>().is_ok()
}

/// Parses a user-supplied DNS upstream URL (DoH/DoH3/DoT/DoQ/UDP/TCP) into a sing-box 1.14
/// typed DNS server specification.
pub fn parse_dns_upstream_url(raw: &str) -> Result<ParsedDnsUpstream, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("DNS upstream URL cannot be empty".to_string());
    }
    if trimmed.chars().any(char::is_whitespace) {
        return Err(format!("DNS upstream URL must not contain whitespace: '{trimmed}'"));
    }

    let lower = trimmed.to_ascii_lowercase();
    let (server_type, default_port, url_to_parse, supports_path) =
        if lower.starts_with("https://") {
            ("https", 443u16, trimmed.to_string(), true)
        } else if lower.starts_with("h3://") {
            ("h3", 443u16, format!("https://{}", &trimmed[5..]), true)
        } else if lower.starts_with("tls://") {
            ("tls", 853u16, format!("https://{}", &trimmed[6..]), false)
        } else if lower.starts_with("quic://") {
            ("quic", 853u16, format!("https://{}", &trimmed[7..]), false)
        } else if lower.starts_with("tcp://") {
            ("tcp", 53u16, format!("http://{}", &trimmed[6..]), false)
        } else if lower.starts_with("udp://") {
            ("udp", 53u16, format!("http://{}", &trimmed[6..]), false)
        } else {
            return Err(format!(
                "Unsupported DNS scheme in '{trimmed}'; expected https://, tls://, quic://, h3://, udp://, or tcp://"
            ));
        };

    let parsed = Url::parse(&url_to_parse)
        .map_err(|e| format!("Invalid DNS upstream URL '{trimmed}': {e}"))?;

    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err(format!(
            "DNS upstream URL must not contain credentials: '{trimmed}'"
        ));
    }

    let host = parsed
        .host_str()
        .map(|h| h.trim_matches(['[', ']']).to_string())
        .filter(|h| !h.is_empty())
        .ok_or_else(|| format!("DNS upstream URL is missing host: '{trimmed}'"))?;

    let port = parsed.port().filter(|&p| p != default_port);

    let path = if supports_path {
        let p = parsed.path();
        if !p.is_empty() && p != "/" {
            Some(p.to_string())
        } else {
            None
        }
    } else {
        let p = parsed.path();
        if !p.is_empty() && p != "/" {
            return Err(format!(
                "{server_type}:// DNS upstream does not accept a URL path: '{trimmed}'"
            ));
        }
        None
    };

    Ok(ParsedDnsUpstream {
        server_type,
        is_ip: is_ip_host(&host),
        server: host,
        server_port: port,
        path,
    })
}

impl DnsSettings {
    pub fn has_active_overrides(&self) -> bool {
        self.disable_ipv6
            || self.disable_cache
            || self.fakeip_mode != DEFAULT_FAKEIP_MODE
            || (self.custom_upstream_enabled
                && (!self.remote_server.trim().is_empty() || !self.direct_server.trim().is_empty()))
    }

    pub fn validate(&self) -> Result<(), String> {
        if normalize_fakeip_mode(&self.fakeip_mode).is_none() {
            return Err(format!(
                "Invalid FakeIP mode '{}'; expected one of: {}",
                self.fakeip_mode,
                VALID_FAKEIP_MODES.join(", ")
            ));
        }

        if self.custom_upstream_enabled {
            let remote = self.remote_server.trim();
            let direct = self.direct_server.trim();
            if remote.is_empty() && direct.is_empty() {
                return Err(
                    "Please enter at least one custom remote or direct DNS upstream URL"
                        .to_string(),
                );
            }
            if !remote.is_empty() {
                parse_dns_upstream_url(remote)?;
            }
            if !direct.is_empty() {
                parse_dns_upstream_url(direct)?;
            }
        }

        Ok(())
    }

    pub fn normalized(&self) -> Result<Self, String> {
        self.validate()?;
        Ok(Self {
            disable_ipv6: self.disable_ipv6,
            disable_cache: self.disable_cache,
            fakeip_mode: normalize_fakeip_mode(&self.fakeip_mode)
                .unwrap_or(DEFAULT_FAKEIP_MODE)
                .to_string(),
            custom_upstream_enabled: self.custom_upstream_enabled,
            remote_server: self.remote_server.trim().to_string(),
            direct_server: self.direct_server.trim().to_string(),
        })
    }

    pub fn sanitized(mut self) -> Self {
        self.fakeip_mode = normalize_fakeip_mode(&self.fakeip_mode)
            .unwrap_or(DEFAULT_FAKEIP_MODE)
            .to_string();
        self.remote_server = self.remote_server.trim().to_string();
        self.direct_server = self.direct_server.trim().to_string();
        if self.custom_upstream_enabled {
            let remote_ok =
                self.remote_server.is_empty() || parse_dns_upstream_url(&self.remote_server).is_ok();
            let direct_ok =
                self.direct_server.is_empty() || parse_dns_upstream_url(&self.direct_server).is_ok();
            if !remote_ok
                || !direct_ok
                || (self.remote_server.is_empty() && self.direct_server.is_empty())
            {
                self.custom_upstream_enabled = false;
            }
        }
        self
    }
}

pub fn load_dns_settings(settings: &SettingsManager) -> DnsSettings {
    settings
        .get_value(DNS_SETTINGS_KEY)
        .and_then(|value| serde_json::from_value::<DnsSettings>(value).ok())
        .map(DnsSettings::sanitized)
        .unwrap_or_default()
}

pub fn persist_dns_settings(
    settings: &SettingsManager,
    dns: &DnsSettings,
) -> Result<DnsSettings, String> {
    let normalized = dns.normalized()?;
    let value = serde_json::to_value(&normalized).map_err(|e| e.to_string())?;
    settings.set(DNS_SETTINGS_KEY, value)?;
    Ok(normalized)
}

// ---------------------------------------------------------------------------
// Runtime config overlay (never modifies original profile on disk)
// ---------------------------------------------------------------------------

