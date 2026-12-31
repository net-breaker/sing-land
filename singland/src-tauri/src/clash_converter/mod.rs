mod dns;
mod groups;
mod proxies;
mod rules;

use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value as JsonValue};
use serde_yaml_ng::{Mapping as YamlMap, Value as YamlValue};
use std::collections::HashSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ProfileFormat {
    #[default]
    Auto,
    Singbox,
    Clash,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversionStats {
    pub converted_proxies: usize,
    pub skipped_proxies: usize,
    pub converted_groups: usize,
    pub converted_rules: usize,
    pub skipped_rules: usize,
    pub generated_rule_sets: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversionResult {
    pub singbox_json: String,
    pub warnings: Vec<String>,
    pub stats: ConversionStats,
}

pub(crate) fn yaml_get<'a>(map: &'a YamlMap, key: &str) -> Option<&'a YamlValue> {
    map.get(YamlValue::String(key.to_string()))
}

pub(crate) fn yaml_str<'a>(map: &'a YamlMap, key: &str) -> Option<&'a str> {
    yaml_get(map, key).and_then(YamlValue::as_str)
}

pub(crate) fn yaml_str_non_empty<'a>(map: &'a YamlMap, key: &str) -> Option<&'a str> {
    yaml_str(map, key).map(str::trim).filter(|s| !s.is_empty())
}

pub(crate) fn yaml_string_lossy(map: &YamlMap, key: &str) -> Option<String> {
    match yaml_get(map, key)? {
        YamlValue::String(s) => {
            let trimmed = s.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.to_string())
            }
        }
        YamlValue::Number(n) => Some(n.to_string()),
        YamlValue::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

pub(crate) fn yaml_bool(map: &YamlMap, key: &str) -> Option<bool> {
    match yaml_get(map, key)? {
        YamlValue::Bool(b) => Some(*b),
        YamlValue::String(s) => match s.trim().to_ascii_lowercase().as_str() {
            "true" | "yes" | "1" => Some(true),
            "false" | "no" | "0" => Some(false),
            _ => None,
        },
        YamlValue::Number(n) => n.as_i64().map(|v| v != 0),
        _ => None,
    }
}

pub(crate) fn yaml_u64(map: &YamlMap, key: &str) -> Option<u64> {
    match yaml_get(map, key)? {
        YamlValue::Number(n) => n.as_u64(),
        YamlValue::String(s) => s.trim().parse::<u64>().ok(),
        _ => None,
    }
}

pub(crate) fn yaml_u16(map: &YamlMap, key: &str) -> Option<u16> {
    yaml_u64(map, key).and_then(|v| u16::try_from(v).ok())
}

pub(crate) fn yaml_u32(map: &YamlMap, key: &str) -> Option<u32> {
    yaml_u64(map, key).and_then(|v| u32::try_from(v).ok())
}

pub(crate) fn yaml_string_list(map: &YamlMap, key: &str) -> Vec<String> {
    match yaml_get(map, key) {
        Some(YamlValue::Sequence(seq)) => seq
            .iter()
            .filter_map(|v| match v {
                YamlValue::String(s) => {
                    let t = s.trim();
                    (!t.is_empty()).then(|| t.to_string())
                }
                YamlValue::Number(n) => Some(n.to_string()),
                _ => None,
            })
            .collect(),
        Some(YamlValue::String(s)) => {
            let t = s.trim();
            if t.is_empty() {
                Vec::new()
            } else {
                vec![t.to_string()]
            }
        }
        _ => Vec::new(),
    }
}

pub(crate) fn yaml_map<'a>(map: &'a YamlMap, key: &str) -> Option<&'a YamlMap> {
    yaml_get(map, key).and_then(YamlValue::as_mapping)
}

pub(crate) fn yaml_seq<'a>(map: &'a YamlMap, key: &str) -> Option<&'a Vec<YamlValue>> {
    yaml_get(map, key).and_then(YamlValue::as_sequence)
}

pub(crate) fn parse_clash_yaml_root(content: &str) -> Result<YamlMap, String> {
    let trimmed = content.trim_start_matches('\u{feff}').trim();
    if trimmed.is_empty() {
        return Err("Clash configuration content is empty".to_string());
    }
    let mut doc: YamlValue =
        serde_yaml_ng::from_str(trimmed).map_err(|e| format!("Invalid YAML syntax: {e}"))?;
    if trimmed.contains("<<") {
        doc.apply_merge()
            .map_err(|e| format!("Failed to resolve YAML merge keys: {e}"))?;
    }
    match doc {
        YamlValue::Mapping(map) => Ok(map),
        _ => Err("Clash configuration root must be a YAML mapping".to_string()),
    }
}

fn is_clash_mapping(map: &YamlMap) -> bool {
    let has_singbox_keys = yaml_get(map, "outbounds").is_some()
        || yaml_get(map, "inbounds").is_some()
        || yaml_get(map, "route").is_some()
        || yaml_get(map, "endpoints").is_some();

    let has_clash_core_keys = yaml_get(map, "proxies").is_some()
        || yaml_get(map, "proxy-groups").is_some()
        || yaml_get(map, "proxy-providers").is_some()
        || yaml_get(map, "rule-providers").is_some();

    let has_clash_secondary_keys = yaml_get(map, "rules").is_some()
        || yaml_get(map, "mixed-port").is_some()
        || yaml_get(map, "port").is_some()
        || yaml_get(map, "socks-port").is_some()
        || yaml_get(map, "redir-port").is_some()
        || yaml_get(map, "allow-lan").is_some()
        || yaml_get(map, "external-controller").is_some();

    if has_singbox_keys && !has_clash_core_keys {
        return false;
    }

    has_clash_core_keys || has_clash_secondary_keys
}

/// Returns `true` if `content` looks like a valid JSON sing-box configuration (not a Clash config
/// encoded in JSON).
pub fn is_likely_singbox_json(content: &str) -> bool {
    let trimmed = content.trim_start_matches('\u{feff}').trim();
    if !trimmed.starts_with('{') {
        return false;
    }
    let Ok(JsonValue::Object(obj)) = serde_json::from_str::<JsonValue>(trimmed) else {
        return false;
    };
    let has_clash_only = (obj.contains_key("proxies") || obj.contains_key("proxy-groups"))
        && !obj.contains_key("outbounds")
        && !obj.contains_key("inbounds")
        && !obj.contains_key("route")
        && !obj.contains_key("endpoints");
    !has_clash_only
}

/// Returns `true` if `content` parses as a YAML mapping with recognizable Clash / Mihomo fields.
#[cfg(test)]
pub fn is_likely_clash_yaml(content: &str) -> bool {
    let Ok(map) = parse_clash_yaml_root(content) else {
        return false;
    };
    is_clash_mapping(&map)
}

fn map_log_level(raw: Option<&str>) -> &'static str {
    match raw.map(|s| s.trim().to_ascii_lowercase()).as_deref() {
        Some("debug") => "debug",
        Some("info") => "info",
        Some("warning" | "warn") => "warn",
        Some("error" | "silent") => "error",
        _ => "info",
    }
}

fn map_clash_mode(raw: Option<&str>) -> &'static str {
    match raw.map(|s| s.trim().to_ascii_lowercase()).as_deref() {
        Some("global") => "global",
        Some("direct") => "direct",
        _ => "rule",
    }
}

fn build_inbounds(root: &YamlMap) -> Vec<JsonValue> {
    let allow_lan = yaml_bool(root, "allow-lan").unwrap_or(false);
    let listen = if allow_lan { "0.0.0.0" } else { "127.0.0.1" };
    let port = yaml_u16(root, "mixed-port")
        .filter(|&p| p > 0)
        .or_else(|| yaml_u16(root, "port").filter(|&p| p > 0))
        .or_else(|| yaml_u16(root, "socks-port").filter(|&p| p > 0))
        .unwrap_or(7890);

    vec![json!({
        "type": "mixed",
        "tag": "mixed-in",
        "listen": listen,
        "listen_port": port,
        "set_system_proxy": false,
    })]
}

fn build_experimental(root: &YamlMap) -> JsonValue {
    let mut clash_api = Map::new();
    if let Some(controller) = yaml_str_non_empty(root, "external-controller") {
        clash_api.insert(
            "external_controller".to_string(),
            JsonValue::String(controller.to_string()),
        );
    }
    if let Some(secret) = yaml_str_non_empty(root, "secret") {
        clash_api.insert(
            "secret".to_string(),
            JsonValue::String(secret.to_string()),
        );
    }
    clash_api.insert(
        "default_mode".to_string(),
        JsonValue::String(map_clash_mode(yaml_str(root, "mode")).to_string()),
    );

    json!({
        "clash_api": JsonValue::Object(clash_api),
        "cache_file": {
            "enabled": true
        }
    })
}

/// Single-pass detection and conversion: parses YAML once and returns `Ok(Some(...))` if the
/// document is a Clash configuration, or `Ok(None)` if it is not a Clash YAML mapping.
pub fn try_convert_clash_yaml(yaml_content: &str) -> Result<Option<ConversionResult>, String> {
    let Ok(root) = parse_clash_yaml_root(yaml_content) else {
        return Ok(None);
    };
    if !is_clash_mapping(&root) {
        return Ok(None);
    }
    convert_clash_map_to_singbox(&root).map(Some)
}

/// Converts a Clash / Mihomo (Clash.Meta) YAML configuration string into a sing-box 1.14
/// compliant JSON configuration string along with structured conversion warnings and statistics.
pub fn convert_clash_yaml_to_singbox(yaml_content: &str) -> Result<ConversionResult, String> {
    let root = parse_clash_yaml_root(yaml_content)?;
    if !is_clash_mapping(&root) {
        return Err(
            "YAML document does not appear to be a Clash configuration (missing proxies, proxy-groups, or rules)"
                .to_string(),
        );
    }
    convert_clash_map_to_singbox(&root)
}

fn convert_clash_map_to_singbox(root: &YamlMap) -> Result<ConversionResult, String> {
    let mut warnings: Vec<String> = Vec::new();
    let mut stats = ConversionStats::default();

    if yaml_map(root, "proxy-providers").is_some_and(|m| !m.is_empty()) {
        warnings.push(
            "Clash 'proxy-providers' are not fetched during conversion and were skipped".to_string(),
        );
    }
    if yaml_map(root, "rule-providers").is_some_and(|m| !m.is_empty()) {
        warnings.push(
            "Clash 'rule-providers' are not fetched during conversion; RULE-SET rules referencing them will be skipped"
                .to_string(),
        );
    }

    // 1. Convert proxies -> sing-box outbounds + WireGuard endpoints
    let proxy_conv = proxies::convert_proxies(root, &mut warnings);
    stats.converted_proxies = proxy_conv.converted_count;
    stats.skipped_proxies = proxy_conv.skipped_count;

    // 2. Convert proxy-groups -> selector / urltest outbounds + direct outbound
    let group_conv = groups::convert_groups(root, &proxy_conv, &mut warnings);
    stats.converted_groups = group_conv.converted_count;

    // Combine outbounds: groups first (better visibility in UI), then proxy outbounds, then direct
    let mut outbounds: Vec<JsonValue> = Vec::with_capacity(
        group_conv.group_outbounds.len() + proxy_conv.outbounds.len() + 1,
    );
    outbounds.extend(group_conv.group_outbounds);
    outbounds.extend(proxy_conv.outbounds);
    outbounds.push(json!({
        "type": "direct",
        "tag": "direct",
    }));

    // Build set of all valid outbound + endpoint tags for reference validation
    let mut valid_tags: HashSet<String> = HashSet::new();
    for ob in &outbounds {
        if let Some(tag) = ob.get("tag").and_then(JsonValue::as_str) {
            valid_tags.insert(tag.to_string());
        }
    }
    for ep in &proxy_conv.endpoints {
        if let Some(tag) = ep.get("tag").and_then(JsonValue::as_str) {
            valid_tags.insert(tag.to_string());
        }
    }

    // Remove dangling `detour` fields on proxy outbounds/endpoints
    for ob in &mut outbounds {
        if let Some(obj) = ob.as_object_mut() {
            if let Some(detour) = obj.get("detour").and_then(JsonValue::as_str).map(str::to_string) {
                if !valid_tags.contains(&detour) {
                    let tag = obj.get("tag").and_then(JsonValue::as_str).unwrap_or("unknown").to_string();
                    obj.remove("detour");
                    warnings.push(format!(
                        "Removed missing detour '{detour}' from outbound '{tag}'"
                    ));
                }
            }
        }
    }

    // Determine primary proxy tag (used for default final / download_detour / remote DNS detour)
    let primary_proxy_tag = group_conv
        .primary_group_tag
        .clone()
        .or_else(|| proxy_conv.proxy_metas.first().map(|m| m.tag.clone()));

    // 3. Convert rules -> sing-box route (rules, rule_set, final)
    let route_conv = rules::convert_rules(
        root,
        &valid_tags,
        &group_conv.reject_group_aliases,
        primary_proxy_tag.as_deref(),
        &mut warnings,
    );
    stats.converted_rules = route_conv.converted_rules;
    stats.skipped_rules = route_conv.skipped_rules;
    stats.generated_rule_sets = route_conv.rule_sets.len();

    // 4. Convert dns + hosts -> sing-box 1.14 dns
    let dns_conv = dns::convert_dns(
        root,
        &valid_tags,
        primary_proxy_tag.as_deref(),
        &route_conv.rule_sets,
        &mut warnings,
    );

    // Assemble final sing-box 1.14 configuration object
    let mut sb_root = Map::new();
    sb_root.insert(
        "log".to_string(),
        json!({
            "level": map_log_level(yaml_str(root, "log-level")),
            "timestamp": true,
        }),
    );
    sb_root.insert("dns".to_string(), dns_conv.dns_value);
    sb_root.insert(
        "inbounds".to_string(),
        JsonValue::Array(build_inbounds(root)),
    );
    if !proxy_conv.endpoints.is_empty() {
        sb_root.insert(
            "endpoints".to_string(),
            JsonValue::Array(proxy_conv.endpoints),
        );
    }
    sb_root.insert("outbounds".to_string(), JsonValue::Array(outbounds));

    let mut route_obj = Map::new();
    route_obj.insert("auto_detect_interface".to_string(), JsonValue::Bool(true));
    route_obj.insert(
        "default_domain_resolver".to_string(),
        JsonValue::String(dns_conv.bootstrap_tag),
    );
    route_obj.insert("rules".to_string(), JsonValue::Array(route_conv.rules));
    if !route_conv.rule_sets.is_empty() {
        route_obj.insert(
            "rule_set".to_string(),
            JsonValue::Array(route_conv.rule_sets),
        );
    }
    route_obj.insert(
        "final".to_string(),
        JsonValue::String(route_conv.final_outbound),
    );
    sb_root.insert("route".to_string(), JsonValue::Object(route_obj));
    sb_root.insert("experimental".to_string(), build_experimental(root));

    let singbox_json = serde_json::to_string_pretty(&JsonValue::Object(sb_root))
        .map_err(|e| format!("Failed to serialize sing-box JSON: {e}"))?;

    Ok(ConversionResult {
        singbox_json,
        warnings,
        stats,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::proxy_settings::{apply_proxy_settings_to_config, ProxySettings};
    use singland_service_protocol::security::prepare_runtime_config_json;
    use std::path::Path;

    const SAMPLE_CLASH_YAML: &str = r#"
mixed-port: 7890
allow-lan: true
mode: rule
log-level: info
external-controller: 127.0.0.1:9090

dns:
  enable: true
  enhanced-mode: fake-ip
  default-nameserver:
    - 223.5.5.5
    - 119.29.29.29
  nameserver:
    - https://dns.alidns.com/dns-query
    - tls://223.5.5.5:853
  fallback:
    - https://cloudflare-dns.com/dns-query
  nameserver-policy:
    "+.internal.corp": 10.0.0.53

hosts:
  "my.local": 127.0.0.1
  "multi.local":
    - 192.168.1.10
    - 192.168.1.11

base-ss: &ss_base
  type: ss
  cipher: aes-256-gcm
  password: secret
  udp: true

proxies:
  - <<: *ss_base
    name: HK-SS
    server: hk.example.com
    port: 8388
    plugin: obfs
    plugin-opts:
      mode: tls
      host: bing.com

  - name: JP-VMess
    type: vmess
    server: jp.example.com
    port: 443
    uuid: 11111111-1111-1111-1111-111111111111
    alterId: 0
    cipher: auto
    tls: true
    servername: jp.example.com
    client-fingerprint: chrome
    network: ws
    ws-opts:
      path: /ws
      headers:
        Host: jp.example.com

  - name: US-VLESS-Reality
    type: vless
    server: us.example.com
    port: 443
    uuid: 22222222-2222-2222-2222-222222222222
    flow: xtls-rprx-vision
    tls: true
    servername: www.microsoft.com
    reality-opts:
      public-key: pubkey123456
      short-id: abcd

  - name: SG-Trojan
    type: trojan
    server: sg.example.com
    port: 443
    password: trojan-password
    sni: sg.example.com
    alpn:
      - h2
      - http/1.1
    network: grpc
    grpc-opts:
      grpc-service-name: gun

  - name: TW-Hy2
    type: hysteria2
    server: tw.example.com
    port: 443
    ports: 20000-20010
    password: hy2-password
    up: 50 Mbps
    down: 200 Mbps
    obfs: salamander
    obfs-password: sala
    sni: tw.example.com

  - name: UK-TUIC
    type: tuic
    server: uk.example.com
    port: 8443
    uuid: 33333333-3333-3333-3333-333333333333
    password: tuic-password
    congestion-controller: bbr
    udp-relay-mode: native
    reduce-rtt: true
    heartbeat-interval: 10000

  - name: DE-AnyTLS
    type: anytls
    server: de.example.com
    port: 443
    password: anytls-password
    sni: de.example.com
    idle-session-check-interval: 30
    idle-session-timeout: 30
    min-idle-session: 5

  - name: WG-Home
    type: wireguard
    server: wg.example.com
    port: 51820
    ip: 10.0.0.2
    ipv6: fd00::2
    private-key: AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=
    public-key: BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB=
    mtu: 1420
    reserved: [1, 2, 3]

  - name: Local-Socks
    type: socks5
    server: 127.0.0.1
    port: 1080
    username: u
    password: p

  - name: Local-Http
    type: http
    server: 127.0.0.1
    port: 8080

  - name: Legacy-SSR
    type: ssr
    server: ssr.example.com
    port: 1000
    cipher: aes-256-cfb
    password: pass
    protocol: origin
    obfs: plain

proxy-groups:
  - name: Proxy
    type: select
    proxies:
      - Auto
      - HK-SS
      - JP-VMess
      - US-VLESS-Reality
      - SG-Trojan
      - TW-Hy2
      - UK-TUIC
      - DE-AnyTLS
      - WG-Home
      - Legacy-SSR
      - DIRECT

  - name: Auto
    type: url-test
    include-all-proxies: true
    exclude-filter: "Local-"
    url: http://www.gstatic.com/generate_204
    interval: 300
    tolerance: 50

  - name: AdBlock
    type: select
    proxies:
      - REJECT

rules:
  - DOMAIN,ads.example.com,AdBlock
  - DOMAIN-SUFFIX,google.com,Proxy
  - DOMAIN-SUFFIX,github.com,Proxy
  - DOMAIN-KEYWORD,openai,Proxy
  - IP-CIDR,192.168.0.0/16,DIRECT,no-resolve
  - DST-PORT,22,DIRECT
  - PROCESS-NAME,curl,DIRECT
  - AND,((DOMAIN-SUFFIX,special.example.com),(DST-PORT,443)),Proxy
  - GEOSITE,cn,DIRECT
  - GEOIP,LAN,DIRECT
  - GEOIP,CN,DIRECT
  - RULE-SET,custom-provider,Proxy
  - MATCH,Proxy
"#;

    #[test]
    fn detects_clash_yaml_and_singbox_json_accurately() {
        assert!(is_likely_clash_yaml(SAMPLE_CLASH_YAML));
        assert!(!is_likely_singbox_json(SAMPLE_CLASH_YAML));

        let sb = r#"{"inbounds":[],"outbounds":[{"type":"direct","tag":"direct"}]}"#;
        assert!(is_likely_singbox_json(sb));
        assert!(!is_likely_clash_yaml(sb));

        assert!(!is_likely_clash_yaml("dm1lc3M6Ly9leGFtcGxlCg=="));
        assert!(!is_likely_singbox_json("dm1lc3M6Ly9leGFtcGxlCg=="));
    }

    #[test]
    fn converts_full_clash_yaml_to_valid_singbox_1_14_json() {
        let res = convert_clash_yaml_to_singbox(SAMPLE_CLASH_YAML).expect("convert should succeed");
        assert_eq!(res.stats.converted_proxies, 10);
        assert_eq!(res.stats.skipped_proxies, 1); // Legacy-SSR
        assert_eq!(res.stats.converted_groups, 2); // Proxy, Auto (AdBlock folded to reject)
        assert_eq!(res.stats.generated_rule_sets, 2); // geosite-cn, geoip-cn
        assert!(res.stats.skipped_rules >= 1); // RULE-SET skipped

        let root: JsonValue = serde_json::from_str(&res.singbox_json).expect("valid JSON");

        // Verify WireGuard went into endpoints (not legacy wireguard outbound)
        let endpoints = root["endpoints"].as_array().expect("endpoints array");
        assert_eq!(endpoints.len(), 1);
        assert_eq!(endpoints[0]["type"], "wireguard");
        assert_eq!(endpoints[0]["tag"], "WG-Home");
        assert_eq!(endpoints[0]["address"], json!(["10.0.0.2/32", "fd00::2/128"]));

        // Verify outbounds contain no legacy block/dns/wireguard and no skipped Legacy-SSR
        let outbounds = root["outbounds"].as_array().expect("outbounds array");
        assert!(outbounds.iter().all(|o| {
            let t = o["type"].as_str().unwrap_or("");
            !matches!(t, "block" | "dns" | "wireguard")
        }));
        let proxy_group = outbounds
            .iter()
            .find(|o| o["tag"] == "Proxy")
            .expect("Proxy group");
        let proxy_members: Vec<&str> = proxy_group["outbounds"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(JsonValue::as_str)
            .collect();
        assert!(proxy_members.contains(&"HK-SS"));
        assert!(proxy_members.contains(&"WG-Home"));
        assert!(proxy_members.contains(&"direct"));
        assert!(!proxy_members.contains(&"Legacy-SSR"));

        // Verify Auto group filter excluded Local-*
        let auto_group = outbounds
            .iter()
            .find(|o| o["tag"] == "Auto")
            .expect("Auto group");
        let auto_members: Vec<&str> = auto_group["outbounds"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(JsonValue::as_str)
            .collect();
        assert!(auto_members.contains(&"HK-SS"));
        assert!(!auto_members.contains(&"Local-Socks"));
        assert!(!auto_members.contains(&"Local-Http"));

        // Verify VLESS Reality auto-injected uTLS
        let vless = outbounds
            .iter()
            .find(|o| o["tag"] == "US-VLESS-Reality")
            .expect("VLESS outbound");
        assert_eq!(vless["tls"]["reality"]["enabled"], true);
        assert_eq!(vless["tls"]["utls"]["enabled"], true);

        // Verify Hysteria2 port range uses ':' separator
        let hy2 = outbounds
            .iter()
            .find(|o| o["tag"] == "TW-Hy2")
            .expect("Hy2 outbound");
        assert_eq!(hy2["server_ports"], json!(["20000:20010"]));
        assert_eq!(hy2["up_mbps"], 50);
        assert_eq!(hy2["down_mbps"], 200);

        // Verify rules: leading sniff + hijack-dns, AdBlock folded to reject, adjacent DOMAIN-SUFFIX merged
        let rules = root["route"]["rules"].as_array().expect("route rules");
        assert_eq!(rules[0]["action"], "sniff");
        assert_eq!(rules[1]["action"], "hijack-dns");
        assert!(rules
            .iter()
            .any(|r| r["domain"] == json!(["ads.example.com"]) && r["action"] == "reject"));
        assert!(rules.iter().any(|r| {
            r["domain_suffix"] == json!(["google.com", "github.com"]) && r["outbound"] == "Proxy"
        }));
        assert!(rules
            .iter()
            .any(|r| r["ip_is_private"] == true && r["outbound"] == "direct"));
        assert!(rules
            .iter()
            .any(|r| r["type"] == "logical" && r["mode"] == "and" && r["outbound"] == "Proxy"));
        assert_eq!(root["route"]["final"], "Proxy");
        assert_eq!(root["route"]["default_domain_resolver"], "dns-bootstrap");

        // Verify DNS hosts and default_domain_resolver
        let dns_servers = root["dns"]["servers"].as_array().expect("dns servers");
        assert!(dns_servers.iter().any(|s| s["tag"] == "dns-bootstrap"));
        assert!(dns_servers
            .iter()
            .any(|s| s["type"] == "hosts" && s["predefined"]["my.local"] == "127.0.0.1"));

        // Verify converted config passes Singland's runtime pipeline cleanly
        let runtime_after_proxy =
            apply_proxy_settings_to_config(&res.singbox_json, &ProxySettings::default())
                .expect("apply_proxy_settings_to_config should succeed");
        let tmp_dir = std::env::temp_dir().join(format!(
            "singland-clash-conv-test-{}",
            std::process::id()
        ));
        let _ = std::fs::create_dir_all(&tmp_dir);
        let (cfg_path, clash_api) =
            prepare_runtime_config_json(&runtime_after_proxy, &tmp_dir)
                .expect("prepare_runtime_config_json should succeed");
        assert!(cfg_path.exists());
        assert!(clash_api.is_some());

        // Optional: if sing-box binary is bundled locally, validate with `sing-box check`
        let bin_name = if cfg!(target_os = "windows") {
            "sing-box.exe"
        } else {
            "sing-box"
        };
        let singbox_bin = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("resources")
            .join("sing-box")
            .join(bin_name);
        if singbox_bin.is_file() {
            let out = std::process::Command::new(&singbox_bin)
                .args(["check", "-c", cfg_path.to_string_lossy().as_ref()])
                .output()
                .expect("run sing-box check");
            assert!(
                out.status.success(),
                "sing-box check failed: {}",
                String::from_utf8_lossy(&out.stderr)
            );
        }

        let _ = std::fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn handles_minimal_clash_without_groups_and_special_rules() {
        let yaml = r#"
proxies:
  - name: Hy1
    type: hysteria
    server: hy1.example.com
    port: 443
    up: 100
    down: 1 Gbps
    auth-str: secret
    obfs: xplus
    sni: hy1.example.com
rules:
  - OR,((DST-PORT,8000-8100),(SRC-PORT,50000)),Hy1
  - NOT,((DOMAIN-SUFFIX,lan)),Hy1
  - MATCH,REJECT
"#;
        let res = convert_clash_yaml_to_singbox(yaml).expect("should convert minimal clash yaml");
        assert_eq!(res.stats.converted_proxies, 1);
        assert_eq!(res.stats.converted_groups, 1); // synthesized Proxy selector
        let root: JsonValue = serde_json::from_str(&res.singbox_json).unwrap();
        let outbounds = root["outbounds"].as_array().unwrap();
        let hy1 = outbounds.iter().find(|o| o["tag"] == "Hy1").unwrap();
        assert_eq!(hy1["type"], "hysteria");
        assert_eq!(hy1["up_mbps"], 100);
        assert_eq!(hy1["down_mbps"], 1000);

        let rules = root["route"]["rules"].as_array().unwrap();
        assert!(rules.iter().any(|r| r["type"] == "logical" && r["mode"] == "or"));
        assert!(rules
            .iter()
            .any(|r| r["invert"] == true && r["domain_suffix"] == json!(["lan"])));
        assert_eq!(rules.last().unwrap()["action"], "reject");
    }

    #[test]
    fn handles_fallback_load_balance_and_relay_groups_safely() {
        let yaml = r#"
proxies:
  - name: N1
    type: socks5
    server: 1.1.1.1
    port: 1080
    udp: false
proxy-groups:
  - name: FB
    type: fallback
    proxies: [N1, REJECT]
    interval: 120
  - name: LB
    type: load-balance
    proxies: [N1]
  - name: Chain
    type: relay
    proxies: [N1]
rules:
  - DOMAIN,a.com,Chain
  - MATCH,FB
"#;
        let res = convert_clash_yaml_to_singbox(yaml).expect("should convert");
        let root: JsonValue = serde_json::from_str(&res.singbox_json).unwrap();
        let outbounds = root["outbounds"].as_array().unwrap();
        let fb = outbounds.iter().find(|o| o["tag"] == "FB").unwrap();
        assert_eq!(fb["type"], "urltest");
        assert_eq!(fb["interval"], "120s");
        assert_eq!(fb["outbounds"], json!(["N1"]));
        assert!(outbounds.iter().any(|o| o["tag"] == "LB" && o["type"] == "urltest"));
        assert!(!outbounds.iter().any(|o| o["tag"] == "Chain"));
        assert!(res.warnings.iter().any(|w| w.contains("relay")));
        assert!(res.warnings.iter().any(|w| w.contains("REJECT")));
    }

    #[test]
    fn converts_large_50k_rule_clash_yaml_in_linear_time() {
        let mut yaml = String::with_capacity(2 * 1024 * 1024);
        yaml.push_str(
            "proxies:\n  - name: Node1\n    type: ss\n    server: 1.2.3.4\n    port: 8388\n    cipher: aes-256-gcm\n    password: pass\nproxy-groups:\n  - name: Proxy\n    type: select\n    proxies: [Node1, DIRECT]\nrules:\n",
        );
        for i in 0..50_000 {
            yaml.push_str(&format!("  - DOMAIN-SUFFIX,site{i}.example.com,DIRECT\n"));
        }
        yaml.push_str("  - MATCH,Proxy\n");

        let started = std::time::Instant::now();
        let res = convert_clash_yaml_to_singbox(&yaml).expect("should convert 50k rules");
        let elapsed = started.elapsed();

        assert_eq!(res.stats.converted_rules, 50_001);
        let root: JsonValue = serde_json::from_str(&res.singbox_json).unwrap();
        let rules = root["route"]["rules"].as_array().unwrap();
        // sniff + hijack-dns + 1 merged domain_suffix rule
        assert_eq!(rules.len(), 3);
        assert_eq!(rules[2]["domain_suffix"].as_array().unwrap().len(), 50_000);
        assert!(
            elapsed < std::time::Duration::from_secs(5),
            "50k rule conversion took too long: {elapsed:?}"
        );
    }
}
