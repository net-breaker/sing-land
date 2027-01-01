#[allow(unused_imports)]
use super::*;

pub const CUSTOM_HOSTS_KEY: &str = "custom_hosts";
pub const CUSTOM_HOSTS_DNS_TAG: &str = "singland-custom-hosts";

pub(super) fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CustomHostEntry {
    pub id: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    pub domain: String,
    #[serde(default)]
    pub ips: Vec<String>,
    #[serde(default)]
    pub remark: String,
}

pub fn normalize_host_domain(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim().trim_end_matches('.').to_ascii_lowercase();
    if trimmed.is_empty() {
        return Err("Host domain cannot be empty".to_string());
    }
    if trimmed.len() > 253 {
        return Err(format!("Host domain '{trimmed}' exceeds 253 characters"));
    }
    if trimmed.contains("://") || trimmed.contains('/') || trimmed.contains(':') {
        return Err(format!(
            "Host domain '{raw}' must be a plain hostname without scheme, port, or path"
        ));
    }
    if trimmed.contains('*') || trimmed.starts_with('+') || trimmed.starts_with('.') {
        return Err(format!(
            "Host domain '{raw}' must be an exact hostname (wildcards are not supported by sing-box hosts)"
        ));
    }
    if trimmed.chars().any(char::is_whitespace) {
        return Err(format!("Host domain '{raw}' must not contain whitespace"));
    }
    if trimmed.parse::<IpAddr>().is_ok() {
        return Err(format!(
            "Host domain '{raw}' must be a hostname, not an IP address"
        ));
    }

    for label in trimmed.split('.') {
        if label.is_empty() || label.len() > 63 {
            return Err(format!("Invalid label in host domain '{raw}'"));
        }
        if label.starts_with('-') || label.ends_with('-') {
            return Err(format!("Invalid label '{label}' in host domain '{raw}'"));
        }
        if !label
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
        {
            return Err(format!(
                "Host domain '{raw}' contains unsupported characters"
            ));
        }
    }

    Ok(trimmed)
}

pub fn normalize_host_ips(raw_ips: &[String]) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();

    for raw in raw_ips {
        for part in raw.split([',', '，', ';', ' ', '\t', '\n', '\r']) {
            let trimmed = part.trim();
            if trimmed.is_empty() {
                continue;
            }
            let ip: IpAddr = trimmed
                .parse()
                .map_err(|_| format!("Invalid IP address '{trimmed}'"))?;
            let canonical = ip.to_string();
            if seen.insert(canonical.clone()) {
                out.push(canonical);
            }
        }
    }

    if out.is_empty() {
        return Err("Host mapping requires at least one valid IPv4 or IPv6 address".to_string());
    }
    Ok(out)
}

impl CustomHostEntry {
    pub fn normalized(&self) -> Result<Self, String> {
        let id = self.id.trim().to_string();
        if id.is_empty() {
            return Err("Custom host entry ID cannot be empty".to_string());
        }
        let domain = normalize_host_domain(&self.domain)?;
        let ips = normalize_host_ips(&self.ips)?;
        Ok(Self {
            id,
            enabled: self.enabled,
            domain,
            ips,
            remark: self.remark.trim().to_string(),
        })
    }
}

pub fn load_custom_hosts(settings: &SettingsManager) -> Vec<CustomHostEntry> {
    let Some(value) = settings.get_value(CUSTOM_HOSTS_KEY) else {
        return Vec::new();
    };
    let Ok(raw_list) = serde_json::from_value::<Vec<CustomHostEntry>>(value) else {
        return Vec::new();
    };
    raw_list
        .into_iter()
        .filter_map(|entry| entry.normalized().ok())
        .collect()
}

pub fn persist_custom_hosts(
    settings: &SettingsManager,
    entries: &[CustomHostEntry],
) -> Result<Vec<CustomHostEntry>, String> {
    let mut normalized = Vec::with_capacity(entries.len());
    let mut seen_ids = HashSet::new();
    let mut seen_domains = HashSet::new();

    for entry in entries {
        let item = entry.normalized()?;
        if !seen_ids.insert(item.id.clone()) {
            return Err(format!("Duplicate custom host ID '{}'", item.id));
        }
        if !seen_domains.insert(item.domain.clone()) {
            return Err(format!("Duplicate custom host domain '{}'", item.domain));
        }
        normalized.push(item);
    }

    let value = serde_json::to_value(&normalized).map_err(|e| e.to_string())?;
    settings.set(CUSTOM_HOSTS_KEY, value)?;
    Ok(normalized)
}

/// Parses standard `/etc/hosts` format text into deduplicated `CustomHostEntry` items.
/// Supports `#` comments (inline comments become remarks), multiple domains per line,
/// and merges multiple IPs (e.g. IPv4 + IPv6) declared for the same domain across lines.
pub fn parse_hosts_text_entries(content: &str) -> Result<Vec<CustomHostEntry>, String> {
    let mut order: Vec<String> = Vec::new();
    let mut by_domain: HashMap<String, (Vec<String>, String)> = HashMap::new();

    for (line_idx, raw_line) in content.lines().enumerate() {
        let (code_part, comment_part) = match raw_line.split_once('#') {
            Some((before, after)) => (before.trim(), after.trim()),
            None => (raw_line.trim(), ""),
        };
        if code_part.is_empty() {
            continue;
        }

        let mut tokens = code_part.split_whitespace();
        let Some(ip_tok) = tokens.next() else {
            continue;
        };
        let ip: IpAddr = ip_tok.parse().map_err(|_| {
            format!(
                "Line {}: invalid IP address '{ip_tok}'",
                line_idx + 1
            )
        })?;
        let ip_str = ip.to_string();

        let domains: Vec<&str> = tokens.collect();
        if domains.is_empty() {
            return Err(format!(
                "Line {}: missing hostname after IP '{ip_tok}'",
                line_idx + 1
            ));
        }

        for raw_domain in domains {
            let domain = normalize_host_domain(raw_domain)
                .map_err(|e| format!("Line {}: {e}", line_idx + 1))?;
            if let Some((ips, remark)) = by_domain.get_mut(&domain) {
                if !ips.contains(&ip_str) {
                    ips.push(ip_str.clone());
                }
                if remark.is_empty() && !comment_part.is_empty() {
                    *remark = comment_part.to_string();
                }
            } else {
                order.push(domain.clone());
                by_domain.insert(
                    domain,
                    (vec![ip_str.clone()], comment_part.to_string()),
                );
            }
        }
    }

    if order.is_empty() {
        return Err("No valid host mappings found in the provided text".to_string());
    }

    let now = chrono::Utc::now().timestamp_millis();
    let entries = order
        .into_iter()
        .enumerate()
        .filter_map(|(idx, domain)| {
            by_domain.remove(&domain).map(|(ips, remark)| CustomHostEntry {
                id: format!("host-{now}-{idx}"),
                enabled: true,
                domain,
                ips,
                remark,
            })
        })
        .collect();

    Ok(entries)
}
