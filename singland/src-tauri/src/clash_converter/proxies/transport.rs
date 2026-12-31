#[allow(unused_imports)]
use super::*;

pub(super) fn ensure_unique_tag(raw_name: &str, used: &mut HashSet<String>) -> String {
    let base = raw_name.trim();
    let base = if base.is_empty() { "proxy" } else { base };
    if used.insert(base.to_string()) {
        return base.to_string();
    }
    let mut i = 2usize;
    loop {
        let candidate = format!("{base} ({i})");
        if used.insert(candidate.clone()) {
            return candidate;
        }
        i += 1;
    }
}

pub(super) fn apply_common_dial_fields(proxy: &YamlMap, obj: &mut Map<String, JsonValue>) {
    if let Some(detour) = yaml_str_non_empty(proxy, "dialer-proxy") {
        obj.insert("detour".to_string(), JsonValue::String(detour.to_string()));
    }
    if yaml_bool(proxy, "tfo") == Some(true) {
        obj.insert("tcp_fast_open".to_string(), JsonValue::Bool(true));
    }
    if yaml_bool(proxy, "mptcp") == Some(true) {
        obj.insert("tcp_multi_path".to_string(), JsonValue::Bool(true));
    }
    if let Some(iface) = yaml_str_non_empty(proxy, "interface-name") {
        obj.insert(
            "bind_interface".to_string(),
            JsonValue::String(iface.to_string()),
        );
    }
    if let Some(mark) = yaml_u32(proxy, "routing-mark") {
        obj.insert("routing_mark".to_string(), json!(mark));
    }
}

pub(super) fn apply_udp_network(proxy: &YamlMap, obj: &mut Map<String, JsonValue>) {
    if yaml_bool(proxy, "udp") == Some(false) {
        obj.insert("network".to_string(), JsonValue::String("tcp".to_string()));
    }
}

pub(super) fn build_tls_config(
    proxy: &YamlMap,
    default_enabled: bool,
    fallback_server: &str,
) -> Option<JsonValue> {
    let reality_opts = yaml_map(proxy, "reality-opts");
    let has_reality = reality_opts
        .and_then(|m| yaml_str_non_empty(m, "public-key"))
        .is_some();
    let explicit_tls = yaml_bool(proxy, "tls");
    let enabled = has_reality || explicit_tls.unwrap_or(default_enabled);
    if !enabled {
        return None;
    }

    let mut tls = Map::new();
    tls.insert("enabled".to_string(), JsonValue::Bool(true));

    let sni = yaml_str_non_empty(proxy, "sni")
        .or_else(|| yaml_str_non_empty(proxy, "servername"))
        .or_else(|| {
            if default_enabled && fallback_server.parse::<IpAddr>().is_err() && !fallback_server.is_empty() {
                Some(fallback_server)
            } else {
                None
            }
        });
    if let Some(server_name) = sni {
        tls.insert(
            "server_name".to_string(),
            JsonValue::String(server_name.to_string()),
        );
    }

    if yaml_bool(proxy, "skip-cert-verify") == Some(true) {
        tls.insert("insecure".to_string(), JsonValue::Bool(true));
    }
    if yaml_bool(proxy, "disable-sni") == Some(true) {
        tls.insert("disable_sni".to_string(), JsonValue::Bool(true));
    }

    let alpn = yaml_string_list(proxy, "alpn");
    if !alpn.is_empty() {
        tls.insert("alpn".to_string(), json!(alpn));
    }

    let client_fp = yaml_str_non_empty(proxy, "client-fingerprint");
    if let Some(fp) = client_fp {
        tls.insert(
            "utls".to_string(),
            json!({
                "enabled": true,
                "fingerprint": fp,
            }),
        );
    } else if has_reality {
        // sing-box requires uTLS when Reality is enabled
        tls.insert(
            "utls".to_string(),
            json!({
                "enabled": true,
                "fingerprint": "chrome",
            }),
        );
    }

    if let Some(r_opts) = reality_opts {
        if let Some(pub_key) = yaml_str_non_empty(r_opts, "public-key") {
            let mut reality = Map::new();
            reality.insert("enabled".to_string(), JsonValue::Bool(true));
            reality.insert(
                "public_key".to_string(),
                JsonValue::String(pub_key.to_string()),
            );
            if let Some(short_id) = yaml_string_lossy(r_opts, "short-id") {
                reality.insert("short_id".to_string(), JsonValue::String(short_id));
            }
            tls.insert("reality".to_string(), JsonValue::Object(reality));
        }
    }

    Some(JsonValue::Object(tls))
}

pub(super) fn yaml_headers_to_json(map: &YamlMap) -> Map<String, JsonValue> {
    let mut headers = Map::new();
    for (k, v) in map {
        let Some(key) = k.as_str() else { continue };
        match v {
            YamlValue::String(s) => {
                headers.insert(key.to_string(), JsonValue::String(s.clone()));
            }
            YamlValue::Number(n) => {
                headers.insert(key.to_string(), JsonValue::String(n.to_string()));
            }
            YamlValue::Sequence(seq) => {
                let vals: Vec<String> = seq
                    .iter()
                    .filter_map(|item| item.as_str().map(str::to_string))
                    .collect();
                if vals.len() == 1 {
                    headers.insert(key.to_string(), JsonValue::String(vals[0].clone()));
                } else if !vals.is_empty() {
                    headers.insert(key.to_string(), json!(vals));
                }
            }
            _ => {}
        }
    }
    headers
}

pub(super) fn extract_ws_path_and_ed(raw_path: &str) -> (String, Option<u32>) {
    if let Some((base, query)) = raw_path.split_once("?ed=") {
        if let Ok(ed) = query.split('&').next().unwrap_or("").parse::<u32>() {
            let clean = if base.is_empty() { "/" } else { base };
            return (clean.to_string(), Some(ed));
        }
    }
    (raw_path.to_string(), None)
}

pub(super) fn build_transport_config(proxy: &YamlMap) -> Option<JsonValue> {
    let network = yaml_str_non_empty(proxy, "network")?.to_ascii_lowercase();
    match network.as_str() {
        "ws" => {
            let mut tr = Map::new();
            tr.insert("type".to_string(), JsonValue::String("ws".to_string()));
            let mut ed_from_path: Option<u32> = None;
            if let Some(ws_opts) = yaml_map(proxy, "ws-opts") {
                if let Some(raw_path) = yaml_str_non_empty(ws_opts, "path") {
                    let (clean_path, ed) = extract_ws_path_and_ed(raw_path);
                    ed_from_path = ed;
                    tr.insert("path".to_string(), JsonValue::String(clean_path));
                }
                if let Some(hdrs) = yaml_map(ws_opts, "headers") {
                    let jhdrs = yaml_headers_to_json(hdrs);
                    if !jhdrs.is_empty() {
                        tr.insert("headers".to_string(), JsonValue::Object(jhdrs));
                    }
                }
                let max_ed = yaml_u32(ws_opts, "max-early-data").or(ed_from_path);
                if let Some(ed) = max_ed.filter(|&v| v > 0) {
                    tr.insert("max_early_data".to_string(), json!(ed));
                    let header_name = yaml_str_non_empty(ws_opts, "early-data-header-name")
                        .unwrap_or("Sec-WebSocket-Protocol");
                    tr.insert(
                        "early_data_header_name".to_string(),
                        JsonValue::String(header_name.to_string()),
                    );
                }
            }
            Some(JsonValue::Object(tr))
        }
        "grpc" => {
            let mut tr = Map::new();
            tr.insert("type".to_string(), JsonValue::String("grpc".to_string()));
            if let Some(grpc_opts) = yaml_map(proxy, "grpc-opts") {
                if let Some(svc) = yaml_str_non_empty(grpc_opts, "grpc-service-name") {
                    tr.insert("service_name".to_string(), JsonValue::String(svc.to_string()));
                }
            }
            Some(JsonValue::Object(tr))
        }
        "h2" => {
            let mut tr = Map::new();
            tr.insert("type".to_string(), JsonValue::String("http".to_string()));
            if let Some(h2_opts) = yaml_map(proxy, "h2-opts") {
                let hosts = yaml_string_list(h2_opts, "host");
                if !hosts.is_empty() {
                    tr.insert("host".to_string(), json!(hosts));
                }
                if let Some(path) = yaml_str_non_empty(h2_opts, "path") {
                    tr.insert("path".to_string(), JsonValue::String(path.to_string()));
                }
            }
            Some(JsonValue::Object(tr))
        }
        "http" => {
            let mut tr = Map::new();
            tr.insert("type".to_string(), JsonValue::String("http".to_string()));
            if let Some(http_opts) = yaml_map(proxy, "http-opts") {
                if let Some(method) = yaml_str_non_empty(http_opts, "method") {
                    tr.insert("method".to_string(), JsonValue::String(method.to_string()));
                }
                let paths = yaml_string_list(http_opts, "path");
                if let Some(first_path) = paths.first() {
                    tr.insert("path".to_string(), JsonValue::String(first_path.clone()));
                }
                if let Some(hdrs) = yaml_map(http_opts, "headers") {
                    let mut jhdrs = yaml_headers_to_json(hdrs);
                    if let Some(host_val) = jhdrs.remove("Host").or_else(|| jhdrs.remove("host")) {
                        let hosts = match host_val {
                            JsonValue::String(s) => vec![s],
                            JsonValue::Array(arr) => arr
                                .into_iter()
                                .filter_map(|v| v.as_str().map(str::to_string))
                                .collect(),
                            _ => Vec::new(),
                        };
                        if !hosts.is_empty() {
                            tr.insert("host".to_string(), json!(hosts));
                        }
                    }
                    if !jhdrs.is_empty() {
                        tr.insert("headers".to_string(), JsonValue::Object(jhdrs));
                    }
                }
            }
            Some(JsonValue::Object(tr))
        }
        "httpupgrade" => {
            let mut tr = Map::new();
            tr.insert(
                "type".to_string(),
                JsonValue::String("httpupgrade".to_string()),
            );
            let opts = yaml_map(proxy, "ws-opts").or_else(|| yaml_map(proxy, "httpupgrade-opts"));
            if let Some(m) = opts {
                if let Some(path) = yaml_str_non_empty(m, "path") {
                    tr.insert("path".to_string(), JsonValue::String(path.to_string()));
                }
                if let Some(hdrs) = yaml_map(m, "headers") {
                    let mut jhdrs = yaml_headers_to_json(hdrs);
                    if let Some(JsonValue::String(h)) =
                        jhdrs.remove("Host").or_else(|| jhdrs.remove("host"))
                    {
                        tr.insert("host".to_string(), JsonValue::String(h));
                    }
                    if !jhdrs.is_empty() {
                        tr.insert("headers".to_string(), JsonValue::Object(jhdrs));
                    }
                }
            }
            Some(JsonValue::Object(tr))
        }
        _ => None,
    }
}

pub(super) fn build_multiplex_config(proxy: &YamlMap) -> Option<JsonValue> {
    let smux = yaml_map(proxy, "smux")?;
    if yaml_bool(smux, "enabled") != Some(true) {
        return None;
    }
    let mut mux = Map::new();
    mux.insert("enabled".to_string(), JsonValue::Bool(true));
    if let Some(proto) = yaml_str_non_empty(smux, "protocol") {
        mux.insert("protocol".to_string(), JsonValue::String(proto.to_string()));
    }
    if let Some(v) = yaml_u32(smux, "max-connections") {
        mux.insert("max_connections".to_string(), json!(v));
    }
    if let Some(v) = yaml_u32(smux, "min-streams") {
        mux.insert("min_streams".to_string(), json!(v));
    }
    if let Some(v) = yaml_u32(smux, "max-streams") {
        mux.insert("max_streams".to_string(), json!(v));
    }
    if yaml_bool(smux, "padding") == Some(true) {
        mux.insert("padding".to_string(), JsonValue::Bool(true));
    }
    Some(JsonValue::Object(mux))
}

pub(super) fn parse_bandwidth_mbps(val: &YamlValue) -> Option<u32> {
    match val {
        YamlValue::Number(n) => n.as_u64().and_then(|v| u32::try_from(v).ok()),
        YamlValue::String(s) => {
            let lower = s.trim().to_ascii_lowercase();
            let num_end = lower
                .find(|c: char| !c.is_ascii_digit() && c != '.')
                .unwrap_or(lower.len());
            let num: f64 = lower[..num_end].trim().parse().ok()?;
            let unit = lower[num_end..].trim();
            let mbps = if unit.starts_with("gbps") || unit == "g" || unit == "gb" {
                num * 1000.0
            } else if unit.starts_with("kbps") || unit == "k" || unit == "kb" {
                (num / 1000.0).ceil().max(1.0)
            } else {
                num
            };
            if mbps > 0.0 && mbps <= u32::MAX as f64 {
                Some(mbps.round() as u32)
            } else {
                None
            }
        }
        _ => None,
    }
}

pub(super) fn parse_duration_secs(map: &YamlMap, key: &str) -> Option<String> {
    match yaml_get(map, key)? {
        YamlValue::Number(n) => n.as_u64().filter(|&v| v > 0).map(|v| format!("{v}s")),
        YamlValue::String(s) => {
            let t = s.trim();
            if t.is_empty() {
                None
            } else if t.chars().all(|c| c.is_ascii_digit()) {
                Some(format!("{t}s"))
            } else {
                Some(t.to_string())
            }
        }
        _ => None,
    }
}

pub(super) fn parse_duration_ms(map: &YamlMap, key: &str) -> Option<String> {
    match yaml_get(map, key)? {
        YamlValue::Number(n) => n.as_u64().filter(|&v| v > 0).map(|v| {
            if v % 1000 == 0 {
                format!("{}s", v / 1000)
            } else {
                format!("{v}ms")
            }
        }),
        YamlValue::String(s) => {
            let t = s.trim();
            if t.is_empty() {
                None
            } else if t.chars().all(|c| c.is_ascii_digit()) {
                Some(format!("{t}ms"))
            } else {
                Some(t.to_string())
            }
        }
        _ => None,
    }
}

pub(super) fn parse_port_ranges(raw: &str) -> Vec<String> {
    let mut out = Vec::new();
    for segment in raw.split([',', '/']) {
        let s = segment.trim();
        if s.is_empty() {
            continue;
        }
        if let Some((start, end)) = s.split_once('-').or_else(|| s.split_once(':')) {
            if let (Ok(a), Ok(b)) = (start.trim().parse::<u16>(), end.trim().parse::<u16>()) {
                if a > 0 && b >= a {
                    out.push(format!("{a}:{b}"));
                }
            }
        } else if let Ok(p) = s.parse::<u16>() {
            if p > 0 {
                out.push(format!("{p}:{p}"));
            }
        }
    }
    out
}

