#[allow(unused_imports)]
use super::*;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveDnsSettingsResult {
    pub settings: DnsSettings,
    pub core_restart_required: bool,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DnsServerSummaryDto {
    pub tag: String,
    pub server_type: String,
    pub address: String,
    pub detour: String,
    pub role: String,
    pub overridden: bool,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FakeipStatusDto {
    pub enabled: bool,
    pub server_tag: String,
    pub inet4_range: String,
    pub inet6_range: String,
    pub store_fakeip: bool,
    pub can_flush: bool,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CacheFileStatusDto {
    pub enabled: bool,
    pub path: String,
    pub exists: bool,
    pub size_bytes: u64,
    pub modified_ms: Option<i64>,
    pub direct_exists: bool,
    pub direct_size_bytes: u64,
    pub service_exists: bool,
    pub service_size_bytes: u64,
    pub store_rdrc: bool,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DnsOverviewDto {
    pub has_profile: bool,
    pub singbox_status: String,
    pub active_backend: String,
    pub effective_strategy: String,
    pub disable_cache: bool,
    pub final_server: String,
    pub default_domain_resolver: String,
    pub servers: Vec<DnsServerSummaryDto>,
    pub fakeip: FakeipStatusDto,
    pub cache_file: CacheFileStatusDto,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClearCacheResultDto {
    pub removed_bytes: u64,
    pub removed_files: u32,
    pub restarted: bool,
}

impl From<ClearCacheResult> for ClearCacheResultDto {
    fn from(value: ClearCacheResult) -> Self {
        Self {
            removed_bytes: value.removed_bytes,
            removed_files: value.removed_files,
            restarted: value.restarted,
        }
    }
}

pub(super) fn format_dns_server_address(srv: &Value) -> String {
    let kind = server_type(srv);
    match kind {
        "local" => "local".to_string(),
        "dhcp" => {
            let iface = srv
                .get("interface")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty());
            match iface {
                Some(i) => format!("dhcp://{i}"),
                None => "dhcp://auto".to_string(),
            }
        }
        "fakeip" => {
            let mut ranges = Vec::new();
            if let Some(v4) = srv
                .get("inet4_range")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                ranges.push(v4);
            }
            if let Some(v6) = srv
                .get("inet6_range")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                ranges.push(v6);
            }
            if ranges.is_empty() {
                "fakeip".to_string()
            } else {
                ranges.join(", ")
            }
        }
        "hosts" => {
            let count = srv
                .get("predefined")
                .and_then(Value::as_object)
                .map_or(0, Map::len);
            if count > 0 {
                format!("hosts ({count})")
            } else {
                "hosts".to_string()
            }
        }
        "tailscale" => srv
            .get("endpoint")
            .and_then(Value::as_str)
            .map(|ep| format!("tailscale://{ep}"))
            .unwrap_or_else(|| "tailscale".to_string()),
        "https" | "h3" | "tls" | "quic" | "udp" | "tcp" => {
            let host = srv
                .get("server")
                .and_then(Value::as_str)
                .map(str::trim)
                .unwrap_or("");
            if host.is_empty() {
                return kind.to_string();
            }
            let formatted_host = if host.contains(':') && !host.starts_with('[') {
                format!("[{host}]")
            } else {
                host.to_string()
            };
            let port_part = srv
                .get("server_port")
                .and_then(Value::as_u64)
                .map(|p| format!(":{p}"))
                .unwrap_or_default();
            let path_part = if matches!(kind, "https" | "h3") {
                srv.get("path")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|p| !p.is_empty())
                    .map(str::to_string)
                    .unwrap_or_else(|| "/dns-query".to_string())
            } else {
                String::new()
            };
            format!("{kind}://{formatted_host}{port_part}{path_part}")
        }
        _ => srv
            .get("address")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| kind.to_string()),
    }
}

pub(super) fn extract_safe_cache_rel_path_from_root(root: &Value) -> String {
    root.get("experimental")
        .and_then(|e| e.get("cache_file"))
        .and_then(|c| c.get("path"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|p| !p.is_empty() && is_safe_cache_relative_path(p))
        .unwrap_or(DEFAULT_CACHE_FILE_NAME)
        .to_string()
}

pub fn extract_cache_relative_path_for_profile(profile_path: Option<&str>) -> Option<String> {
    let path = profile_path.map(str::trim).filter(|s| !s.is_empty())?;
    let content = fs::read_to_string(path).ok()?;
    let root: Value = serde_json::from_str(&content).ok()?;
    Some(extract_safe_cache_rel_path_from_root(&root))
}

pub(super) fn build_overview_from_configs(
    baseline_json: Option<&str>,
    effective_json: Option<&str>,
    singbox_status: String,
    active_backend: String,
    direct_cache: CacheFileMetadata,
    service_cache: CacheFileMetadata,
) -> DnsOverviewDto {
    let mut dto = DnsOverviewDto {
        has_profile: effective_json.is_some(),
        singbox_status: singbox_status.clone(),
        active_backend,
        ..DnsOverviewDto::default()
    };

    let mut baseline_servers_by_tag: HashMap<String, String> = HashMap::new();
    if let Some(base_str) = baseline_json {
        if let Ok(base_root) = serde_json::from_str::<Value>(base_str) {
            if let Some(servers) = base_root
                .get("dns")
                .and_then(|d| d.get("servers"))
                .and_then(Value::as_array)
            {
                for srv in servers {
                    if let Some(tag) = server_tag(srv) {
                        baseline_servers_by_tag
                            .insert(tag.to_string(), format_dns_server_address(srv));
                    }
                }
            }
        }
    }

    let mut cache_rel_path = DEFAULT_CACHE_FILE_NAME.to_string();

    if let Some(eff_str) = effective_json {
        if let Ok(root) = serde_json::from_str::<Value>(eff_str) {
            cache_rel_path = extract_safe_cache_rel_path_from_root(&root);

            dto.default_domain_resolver = root
                .get("route")
                .and_then(|r| r.get("default_domain_resolver"))
                .and_then(domain_resolver_tag)
                .unwrap_or("")
                .to_string();

            if let Some(cf) = root
                .get("experimental")
                .and_then(|e| e.get("cache_file"))
                .and_then(Value::as_object)
            {
                dto.cache_file.enabled = cf.get("enabled").and_then(Value::as_bool).unwrap_or(false);
                dto.fakeip.store_fakeip = cf
                    .get("store_fakeip")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                dto.cache_file.store_rdrc = cf
                    .get("store_rdrc")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
            }

            if let Some(dns_obj) = root.get("dns").and_then(Value::as_object) {
                dto.effective_strategy = dns_obj
                    .get("strategy")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .trim()
                    .to_string();
                dto.disable_cache = dns_obj
                    .get("disable_cache")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                dto.final_server = dns_obj
                    .get("final")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .trim()
                    .to_string();

                let rules = dns_obj
                    .get("rules")
                    .and_then(Value::as_array)
                    .map(Vec::as_slice)
                    .unwrap_or(&[]);

                if let Some(servers) = dns_obj.get("servers").and_then(Value::as_array) {
                    let (remote_indices, direct_indices, bootstrap_indices) =
                        classify_dns_server_indices(
                            servers,
                            rules,
                            (!dto.final_server.is_empty()).then_some(dto.final_server.as_str()),
                        );
                    let remote_set: HashSet<usize> = remote_indices.into_iter().collect();
                    let direct_set: HashSet<usize> = direct_indices.into_iter().collect();

                    for (idx, srv) in servers.iter().enumerate() {
                        let kind = server_type(srv).to_string();
                        let tag = server_tag(srv).unwrap_or("").to_string();
                        let address = format_dns_server_address(srv);
                        let detour = server_detour(srv).unwrap_or("").to_string();

                        if kind == "fakeip" && !dto.fakeip.enabled {
                            dto.fakeip.enabled = true;
                            dto.fakeip.server_tag = tag.clone();
                            dto.fakeip.inet4_range = srv
                                .get("inet4_range")
                                .and_then(Value::as_str)
                                .unwrap_or("")
                                .trim()
                                .to_string();
                            dto.fakeip.inet6_range = srv
                                .get("inet6_range")
                                .and_then(Value::as_str)
                                .unwrap_or("")
                                .trim()
                                .to_string();
                        }

                        let role = if kind == "fakeip" {
                            "fakeip"
                        } else if matches!(kind.as_str(), "hosts" | "tailscale" | "dhcp") {
                            "special"
                        } else if bootstrap_indices.contains(&idx) {
                            "bootstrap"
                        } else if remote_set.contains(&idx) {
                            "remote"
                        } else if direct_set.contains(&idx) {
                            "direct"
                        } else {
                            "other"
                        };

                        let overridden = if tag.starts_with("singland-dns-")
                            || tag.starts_with("singland-fakeip")
                            || tag == crate::custom_hosts::CUSTOM_HOSTS_DNS_TAG
                        {
                            true
                        } else if !tag.is_empty() {
                            baseline_servers_by_tag
                                .get(&tag)
                                .is_some_and(|base_addr| base_addr != &address)
                        } else {
                            false
                        };

                        dto.servers.push(DnsServerSummaryDto {
                            tag,
                            server_type: kind,
                            address,
                            detour,
                            role: role.to_string(),
                            overridden,
                        });
                    }
                }
            }
        }
    }

    dto.fakeip.can_flush = singbox_status == "running" && dto.fakeip.enabled;

    let combined_exists = direct_cache.exists || service_cache.exists;
    let combined_size = direct_cache
        .size_bytes
        .saturating_add(service_cache.size_bytes);
    let combined_modified = match (direct_cache.modified_ms, service_cache.modified_ms) {
        (Some(a), Some(b)) => Some(a.max(b)),
        (Some(a), None) => Some(a),
        (None, Some(b)) => Some(b),
        (None, None) => None,
    };

    dto.cache_file.path = cache_rel_path;
    dto.cache_file.exists = combined_exists;
    dto.cache_file.size_bytes = combined_size;
    dto.cache_file.modified_ms = combined_modified;
    dto.cache_file.direct_exists = direct_cache.exists;
    dto.cache_file.direct_size_bytes = direct_cache.size_bytes;
    dto.cache_file.service_exists = service_cache.exists;
    dto.cache_file.service_size_bytes = service_cache.size_bytes;

    dto
}

// ---------------------------------------------------------------------------
// Tauri Commands
// ---------------------------------------------------------------------------

