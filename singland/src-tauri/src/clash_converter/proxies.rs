use super::{
    yaml_bool, yaml_get, yaml_map, yaml_seq, yaml_str_non_empty, yaml_string_list,
    yaml_string_lossy, yaml_u16, yaml_u32, yaml_u64,
};
use serde_json::{json, Map, Value as JsonValue};
use serde_yaml_ng::{Mapping as YamlMap, Value as YamlValue};
use std::collections::HashSet;
use std::net::IpAddr;

#[derive(Debug, Clone)]
pub(crate) struct ProxyMeta {
    pub tag: String,
    pub clash_type: String,
}

#[derive(Debug, Default)]
pub(crate) struct ProxyConversionOutput {
    pub outbounds: Vec<JsonValue>,
    pub endpoints: Vec<JsonValue>,
    pub proxy_metas: Vec<ProxyMeta>,
    pub converted_count: usize,
    pub skipped_count: usize,
}

fn ensure_unique_tag(raw_name: &str, used: &mut HashSet<String>) -> String {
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

fn apply_common_dial_fields(proxy: &YamlMap, obj: &mut Map<String, JsonValue>) {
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

fn apply_udp_network(proxy: &YamlMap, obj: &mut Map<String, JsonValue>) {
    if yaml_bool(proxy, "udp") == Some(false) {
        obj.insert("network".to_string(), JsonValue::String("tcp".to_string()));
    }
}

fn build_tls_config(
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

fn yaml_headers_to_json(map: &YamlMap) -> Map<String, JsonValue> {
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

fn extract_ws_path_and_ed(raw_path: &str) -> (String, Option<u32>) {
    if let Some((base, query)) = raw_path.split_once("?ed=") {
        if let Ok(ed) = query.split('&').next().unwrap_or("").parse::<u32>() {
            let clean = if base.is_empty() { "/" } else { base };
            return (clean.to_string(), Some(ed));
        }
    }
    (raw_path.to_string(), None)
}

fn build_transport_config(proxy: &YamlMap) -> Option<JsonValue> {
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

fn build_multiplex_config(proxy: &YamlMap) -> Option<JsonValue> {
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

fn parse_bandwidth_mbps(val: &YamlValue) -> Option<u32> {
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

fn parse_duration_secs(map: &YamlMap, key: &str) -> Option<String> {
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

fn parse_duration_ms(map: &YamlMap, key: &str) -> Option<String> {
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

fn parse_port_ranges(raw: &str) -> Vec<String> {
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

fn convert_ss(proxy: &YamlMap, tag: String, warnings: &mut Vec<String>) -> Option<JsonValue> {
    let server = yaml_str_non_empty(proxy, "server")?;
    let port = yaml_u16(proxy, "port")?;
    let cipher = yaml_str_non_empty(proxy, "cipher")?;
    let password = yaml_string_lossy(proxy, "password").unwrap_or_default();

    let mut obj = Map::new();
    obj.insert("type".to_string(), json!("shadowsocks"));
    obj.insert("tag".to_string(), json!(tag));
    obj.insert("server".to_string(), json!(server));
    obj.insert("server_port".to_string(), json!(port));
    obj.insert("method".to_string(), json!(cipher));
    obj.insert("password".to_string(), json!(password));

    if let Some(plugin) = yaml_str_non_empty(proxy, "plugin") {
        let plugin_lower = plugin.to_ascii_lowercase();
        match plugin_lower.as_str() {
            "obfs" | "obfs-local" => {
                obj.insert("plugin".to_string(), json!("obfs-local"));
                if let Some(opts) = yaml_map(proxy, "plugin-opts") {
                    let mut parts = Vec::new();
                    if let Some(mode) = yaml_str_non_empty(opts, "mode") {
                        parts.push(format!("obfs={mode}"));
                    }
                    if let Some(host) = yaml_str_non_empty(opts, "host") {
                        parts.push(format!("obfs-host={host}"));
                    }
                    if !parts.is_empty() {
                        obj.insert("plugin_opts".to_string(), json!(parts.join(";")));
                    }
                } else if let Some(opts_str) = yaml_str_non_empty(proxy, "plugin-opts") {
                    obj.insert("plugin_opts".to_string(), json!(opts_str));
                }
            }
            "v2ray-plugin" => {
                obj.insert("plugin".to_string(), json!("v2ray-plugin"));
                if let Some(opts) = yaml_map(proxy, "plugin-opts") {
                    let mut parts = Vec::new();
                    if let Some(mode) = yaml_str_non_empty(opts, "mode") {
                        parts.push(format!("mode={mode}"));
                    }
                    if let Some(host) = yaml_str_non_empty(opts, "host") {
                        parts.push(format!("host={host}"));
                    }
                    if let Some(path) = yaml_str_non_empty(opts, "path") {
                        parts.push(format!("path={path}"));
                    }
                    if yaml_bool(opts, "tls") == Some(true) {
                        parts.push("tls".to_string());
                    }
                    if yaml_bool(opts, "mux") == Some(false) {
                        parts.push("mux=0".to_string());
                    }
                    if !parts.is_empty() {
                        obj.insert("plugin_opts".to_string(), json!(parts.join(";")));
                    }
                } else if let Some(opts_str) = yaml_str_non_empty(proxy, "plugin-opts") {
                    obj.insert("plugin_opts".to_string(), json!(opts_str));
                }
            }
            other => {
                warnings.push(format!(
                    "Proxy '{tag}': Shadowsocks plugin '{other}' is not supported by sing-box and was omitted"
                ));
            }
        }
    }

    if yaml_bool(proxy, "udp-over-tcp") == Some(true) || yaml_bool(proxy, "uot") == Some(true) {
        if let Some(ver) = yaml_u32(proxy, "udp-over-tcp-version") {
            obj.insert(
                "udp_over_tcp".to_string(),
                json!({ "enabled": true, "version": ver }),
            );
        } else {
            obj.insert("udp_over_tcp".to_string(), json!(true));
        }
    }

    apply_udp_network(proxy, &mut obj);
    if let Some(mux) = build_multiplex_config(proxy) {
        obj.insert("multiplex".to_string(), mux);
    }
    apply_common_dial_fields(proxy, &mut obj);

    Some(JsonValue::Object(obj))
}

fn convert_vmess(proxy: &YamlMap, tag: String) -> Option<JsonValue> {
    let server = yaml_str_non_empty(proxy, "server")?;
    let port = yaml_u16(proxy, "port")?;
    let uuid = yaml_str_non_empty(proxy, "uuid")?;
    let security = yaml_str_non_empty(proxy, "cipher").unwrap_or("auto");
    let alter_id = yaml_u32(proxy, "alterId")
        .or_else(|| yaml_u32(proxy, "alter-id"))
        .unwrap_or(0);

    let mut obj = Map::new();
    obj.insert("type".to_string(), json!("vmess"));
    obj.insert("tag".to_string(), json!(tag));
    obj.insert("server".to_string(), json!(server));
    obj.insert("server_port".to_string(), json!(port));
    obj.insert("uuid".to_string(), json!(uuid));
    obj.insert("security".to_string(), json!(security));
    obj.insert("alter_id".to_string(), json!(alter_id));

    if yaml_bool(proxy, "global-padding") == Some(true) {
        obj.insert("global_padding".to_string(), json!(true));
    }
    if yaml_bool(proxy, "authenticated-length") == Some(true) {
        obj.insert("authenticated_length".to_string(), json!(true));
    }
    if let Some(pe) = yaml_str_non_empty(proxy, "packet-encoding") {
        obj.insert("packet_encoding".to_string(), json!(pe));
    }

    apply_udp_network(proxy, &mut obj);
    if let Some(tls) = build_tls_config(proxy, false, server) {
        obj.insert("tls".to_string(), tls);
    }
    if let Some(tr) = build_transport_config(proxy) {
        obj.insert("transport".to_string(), tr);
    }
    if let Some(mux) = build_multiplex_config(proxy) {
        obj.insert("multiplex".to_string(), mux);
    }
    apply_common_dial_fields(proxy, &mut obj);

    Some(JsonValue::Object(obj))
}

fn convert_vless(proxy: &YamlMap, tag: String, warnings: &mut Vec<String>) -> Option<JsonValue> {
    let server = yaml_str_non_empty(proxy, "server")?;
    let port = yaml_u16(proxy, "port")?;
    let uuid = yaml_str_non_empty(proxy, "uuid")?;

    let mut obj = Map::new();
    obj.insert("type".to_string(), json!("vless"));
    obj.insert("tag".to_string(), json!(tag));
    obj.insert("server".to_string(), json!(server));
    obj.insert("server_port".to_string(), json!(port));
    obj.insert("uuid".to_string(), json!(uuid));

    let flow = yaml_str_non_empty(proxy, "flow");
    if let Some(f) = flow {
        obj.insert("flow".to_string(), json!(f));
    }
    if let Some(pe) = yaml_str_non_empty(proxy, "packet-encoding") {
        obj.insert("packet_encoding".to_string(), json!(pe));
    }

    apply_udp_network(proxy, &mut obj);
    if let Some(tls) = build_tls_config(proxy, false, server) {
        obj.insert("tls".to_string(), tls);
    }
    if let Some(tr) = build_transport_config(proxy) {
        obj.insert("transport".to_string(), tr);
    }
    if let Some(mux) = build_multiplex_config(proxy) {
        if flow.is_some() {
            warnings.push(format!(
                "Proxy '{tag}': omitted multiplex because VLESS flow is set"
            ));
        } else {
            obj.insert("multiplex".to_string(), mux);
        }
    }
    apply_common_dial_fields(proxy, &mut obj);

    Some(JsonValue::Object(obj))
}

fn convert_trojan(proxy: &YamlMap, tag: String) -> Option<JsonValue> {
    let server = yaml_str_non_empty(proxy, "server")?;
    let port = yaml_u16(proxy, "port")?;
    let password = yaml_string_lossy(proxy, "password")?;

    let mut obj = Map::new();
    obj.insert("type".to_string(), json!("trojan"));
    obj.insert("tag".to_string(), json!(tag));
    obj.insert("server".to_string(), json!(server));
    obj.insert("server_port".to_string(), json!(port));
    obj.insert("password".to_string(), json!(password));

    apply_udp_network(proxy, &mut obj);
    if let Some(tls) = build_tls_config(proxy, true, server) {
        obj.insert("tls".to_string(), tls);
    }
    if let Some(tr) = build_transport_config(proxy) {
        obj.insert("transport".to_string(), tr);
    }
    if let Some(mux) = build_multiplex_config(proxy) {
        obj.insert("multiplex".to_string(), mux);
    }
    apply_common_dial_fields(proxy, &mut obj);

    Some(JsonValue::Object(obj))
}

fn convert_hysteria2(proxy: &YamlMap, tag: String) -> Option<JsonValue> {
    let server = yaml_str_non_empty(proxy, "server")?;
    let port = yaml_u16(proxy, "port");
    let ports_raw = yaml_string_lossy(proxy, "ports");
    let port_ranges = ports_raw
        .as_deref()
        .map(parse_port_ranges)
        .unwrap_or_default();
    if port.is_none() && port_ranges.is_empty() {
        return None;
    }
    let password = yaml_string_lossy(proxy, "password").unwrap_or_default();

    let mut obj = Map::new();
    obj.insert("type".to_string(), json!("hysteria2"));
    obj.insert("tag".to_string(), json!(tag));
    obj.insert("server".to_string(), json!(server));
    if let Some(p) = port {
        obj.insert("server_port".to_string(), json!(p));
    }
    if !port_ranges.is_empty() {
        obj.insert("server_ports".to_string(), json!(port_ranges));
        if let Some(hop) = parse_duration_secs(proxy, "hop-interval") {
            obj.insert("hop_interval".to_string(), json!(hop));
        }
    }
    if !password.is_empty() {
        obj.insert("password".to_string(), json!(password));
    }
    if let Some(up) = yaml_get(proxy, "up").and_then(parse_bandwidth_mbps) {
        obj.insert("up_mbps".to_string(), json!(up));
    }
    if let Some(down) = yaml_get(proxy, "down").and_then(parse_bandwidth_mbps) {
        obj.insert("down_mbps".to_string(), json!(down));
    }
    if let Some(obfs_type) = yaml_str_non_empty(proxy, "obfs") {
        if obfs_type.eq_ignore_ascii_case("salamander") {
            if let Some(obfs_pw) = yaml_string_lossy(proxy, "obfs-password") {
                obj.insert(
                    "obfs".to_string(),
                    json!({
                        "type": "salamander",
                        "password": obfs_pw,
                    }),
                );
            }
        }
    }
    if let Some(tls) = build_tls_config(proxy, true, server) {
        obj.insert("tls".to_string(), tls);
    }
    apply_common_dial_fields(proxy, &mut obj);

    Some(JsonValue::Object(obj))
}

fn convert_hysteria(proxy: &YamlMap, tag: String, warnings: &mut Vec<String>) -> Option<JsonValue> {
    let server = yaml_str_non_empty(proxy, "server")?;
    let port = yaml_u16(proxy, "port")?;

    if let Some(proto) = yaml_str_non_empty(proxy, "protocol") {
        if !proto.eq_ignore_ascii_case("udp") {
            warnings.push(format!(
                "Proxy '{tag}': Hysteria protocol '{proto}' is not supported in sing-box; falling back to UDP"
            ));
        }
    }

    let mut obj = Map::new();
    obj.insert("type".to_string(), json!("hysteria"));
    obj.insert("tag".to_string(), json!(tag));
    obj.insert("server".to_string(), json!(server));
    obj.insert("server_port".to_string(), json!(port));

    if let Some(up) = yaml_get(proxy, "up").and_then(parse_bandwidth_mbps) {
        obj.insert("up_mbps".to_string(), json!(up));
    }
    if let Some(down) = yaml_get(proxy, "down").and_then(parse_bandwidth_mbps) {
        obj.insert("down_mbps".to_string(), json!(down));
    }
    if let Some(auth_str) = yaml_string_lossy(proxy, "auth-str")
        .or_else(|| yaml_string_lossy(proxy, "auth_str"))
    {
        obj.insert("auth_str".to_string(), json!(auth_str));
    } else if let Some(auth) = yaml_string_lossy(proxy, "auth") {
        obj.insert("auth".to_string(), json!(auth));
    }
    if let Some(obfs) = yaml_string_lossy(proxy, "obfs") {
        obj.insert("obfs".to_string(), json!(obfs));
    }
    if let Some(v) = yaml_u64(proxy, "recv-window-conn") {
        obj.insert("recv_window_conn".to_string(), json!(v));
    }
    if let Some(v) = yaml_u64(proxy, "recv-window") {
        obj.insert("recv_window".to_string(), json!(v));
    }
    if yaml_bool(proxy, "disable_mtu_discovery") == Some(true)
        || yaml_bool(proxy, "disable-mtu-discovery") == Some(true)
    {
        obj.insert("disable_mtu_discovery".to_string(), json!(true));
    }
    if let Some(tls) = build_tls_config(proxy, true, server) {
        obj.insert("tls".to_string(), tls);
    }
    apply_common_dial_fields(proxy, &mut obj);

    Some(JsonValue::Object(obj))
}

fn convert_tuic(proxy: &YamlMap, tag: String) -> Option<JsonValue> {
    let server = yaml_str_non_empty(proxy, "server")?;
    let port = yaml_u16(proxy, "port")?;
    let uuid = yaml_str_non_empty(proxy, "uuid")?;

    let mut obj = Map::new();
    obj.insert("type".to_string(), json!("tuic"));
    obj.insert("tag".to_string(), json!(tag));
    obj.insert("server".to_string(), json!(server));
    obj.insert("server_port".to_string(), json!(port));
    obj.insert("uuid".to_string(), json!(uuid));

    if let Some(pw) = yaml_string_lossy(proxy, "password") {
        obj.insert("password".to_string(), json!(pw));
    }
    if let Some(cc) = yaml_str_non_empty(proxy, "congestion-controller") {
        obj.insert("congestion_control".to_string(), json!(cc));
    }
    if let Some(mode) = yaml_str_non_empty(proxy, "udp-relay-mode") {
        obj.insert("udp_relay_mode".to_string(), json!(mode));
    }
    if yaml_bool(proxy, "udp-over-stream") == Some(true) {
        obj.insert("udp_over_stream".to_string(), json!(true));
    }
    if yaml_bool(proxy, "reduce-rtt") == Some(true) {
        obj.insert("zero_rtt_handshake".to_string(), json!(true));
    }
    if let Some(hb) = parse_duration_ms(proxy, "heartbeat-interval") {
        obj.insert("heartbeat".to_string(), json!(hb));
    }
    if let Some(tls) = build_tls_config(proxy, true, server) {
        obj.insert("tls".to_string(), tls);
    }
    apply_common_dial_fields(proxy, &mut obj);

    Some(JsonValue::Object(obj))
}

fn convert_anytls(proxy: &YamlMap, tag: String) -> Option<JsonValue> {
    let server = yaml_str_non_empty(proxy, "server")?;
    let port = yaml_u16(proxy, "port")?;
    let password = yaml_string_lossy(proxy, "password")?;

    let mut obj = Map::new();
    obj.insert("type".to_string(), json!("anytls"));
    obj.insert("tag".to_string(), json!(tag));
    obj.insert("server".to_string(), json!(server));
    obj.insert("server_port".to_string(), json!(port));
    obj.insert("password".to_string(), json!(password));

    if let Some(v) = parse_duration_secs(proxy, "idle-session-check-interval") {
        obj.insert("idle_session_check_interval".to_string(), json!(v));
    }
    if let Some(v) = parse_duration_secs(proxy, "idle-session-timeout") {
        obj.insert("idle_session_timeout".to_string(), json!(v));
    }
    if let Some(v) = yaml_u32(proxy, "min-idle-session") {
        obj.insert("min_idle_session".to_string(), json!(v));
    }
    if let Some(tls) = build_tls_config(proxy, true, server) {
        obj.insert("tls".to_string(), tls);
    }
    apply_common_dial_fields(proxy, &mut obj);

    Some(JsonValue::Object(obj))
}

fn convert_socks5(proxy: &YamlMap, tag: String) -> Option<JsonValue> {
    let server = yaml_str_non_empty(proxy, "server")?;
    let port = yaml_u16(proxy, "port")?;

    let mut obj = Map::new();
    obj.insert("type".to_string(), json!("socks"));
    obj.insert("tag".to_string(), json!(tag));
    obj.insert("server".to_string(), json!(server));
    obj.insert("server_port".to_string(), json!(port));
    obj.insert("version".to_string(), json!("5"));

    if let Some(u) = yaml_string_lossy(proxy, "username") {
        obj.insert("username".to_string(), json!(u));
    }
    if let Some(p) = yaml_string_lossy(proxy, "password") {
        obj.insert("password".to_string(), json!(p));
    }
    if yaml_bool(proxy, "udp-over-tcp") == Some(true) || yaml_bool(proxy, "uot") == Some(true) {
        obj.insert("udp_over_tcp".to_string(), json!(true));
    }
    apply_udp_network(proxy, &mut obj);
    apply_common_dial_fields(proxy, &mut obj);

    Some(JsonValue::Object(obj))
}

fn convert_http(proxy: &YamlMap, tag: String) -> Option<JsonValue> {
    let server = yaml_str_non_empty(proxy, "server")?;
    let port = yaml_u16(proxy, "port")?;

    let mut obj = Map::new();
    obj.insert("type".to_string(), json!("http"));
    obj.insert("tag".to_string(), json!(tag));
    obj.insert("server".to_string(), json!(server));
    obj.insert("server_port".to_string(), json!(port));

    if let Some(u) = yaml_string_lossy(proxy, "username") {
        obj.insert("username".to_string(), json!(u));
    }
    if let Some(p) = yaml_string_lossy(proxy, "password") {
        obj.insert("password".to_string(), json!(p));
    }
    if let Some(hdrs) = yaml_map(proxy, "headers") {
        let jhdrs = yaml_headers_to_json(hdrs);
        if !jhdrs.is_empty() {
            obj.insert("headers".to_string(), JsonValue::Object(jhdrs));
        }
    }
    if let Some(tls) = build_tls_config(proxy, false, server) {
        obj.insert("tls".to_string(), tls);
    }
    apply_common_dial_fields(proxy, &mut obj);

    Some(JsonValue::Object(obj))
}

fn normalize_wg_address(raw: &str, default_prefix: u8) -> String {
    let trimmed = raw.trim();
    if trimmed.contains('/') {
        trimmed.to_string()
    } else {
        format!("{trimmed}/{default_prefix}")
    }
}

fn parse_wg_reserved(map: &YamlMap) -> Option<Vec<u8>> {
    let seq = yaml_seq(map, "reserved")?;
    let bytes: Vec<u8> = seq
        .iter()
        .filter_map(|v| v.as_u64().and_then(|n| u8::try_from(n).ok()))
        .collect();
    if bytes.len() == 3 {
        Some(bytes)
    } else {
        None
    }
}

fn convert_wireguard_endpoint(proxy: &YamlMap, tag: String) -> Option<JsonValue> {
    let private_key = yaml_str_non_empty(proxy, "private-key")?;

    let mut addresses = Vec::new();
    if let Some(ip4) = yaml_str_non_empty(proxy, "ip") {
        addresses.push(normalize_wg_address(ip4, 32));
    }
    if let Some(ip6) = yaml_str_non_empty(proxy, "ipv6") {
        addresses.push(normalize_wg_address(ip6, 128));
    }
    if addresses.is_empty() {
        addresses.push("10.0.0.2/32".to_string());
    }

    let mut peers: Vec<JsonValue> = Vec::new();
    if let Some(raw_peers) = yaml_seq(proxy, "peers") {
        for raw_peer in raw_peers {
            let Some(pm) = raw_peer.as_mapping() else {
                continue;
            };
            let Some(server) = yaml_str_non_empty(pm, "server") else {
                continue;
            };
            let Some(port) = yaml_u16(pm, "port") else {
                continue;
            };
            let Some(pub_key) = yaml_str_non_empty(pm, "public-key") else {
                continue;
            };
            let mut peer = Map::new();
            peer.insert("address".to_string(), json!(server));
            peer.insert("port".to_string(), json!(port));
            peer.insert("public_key".to_string(), json!(pub_key));
            if let Some(psk) = yaml_str_non_empty(pm, "pre-shared-key") {
                peer.insert("pre_shared_key".to_string(), json!(psk));
            }
            if let Some(res) = parse_wg_reserved(pm) {
                peer.insert("reserved".to_string(), json!(res));
            }
            let allowed = yaml_string_list(pm, "allowed-ips");
            if !allowed.is_empty() {
                peer.insert("allowed_ips".to_string(), json!(allowed));
            } else {
                peer.insert("allowed_ips".to_string(), json!(["0.0.0.0/0", "::/0"]));
            }
            peers.push(JsonValue::Object(peer));
        }
    } else if let (Some(server), Some(port), Some(pub_key)) = (
        yaml_str_non_empty(proxy, "server"),
        yaml_u16(proxy, "port"),
        yaml_str_non_empty(proxy, "public-key"),
    ) {
        let mut peer = Map::new();
        peer.insert("address".to_string(), json!(server));
        peer.insert("port".to_string(), json!(port));
        peer.insert("public_key".to_string(), json!(pub_key));
        if let Some(psk) = yaml_str_non_empty(proxy, "pre-shared-key") {
            peer.insert("pre_shared_key".to_string(), json!(psk));
        }
        if let Some(res) = parse_wg_reserved(proxy) {
            peer.insert("reserved".to_string(), json!(res));
        }
        peer.insert("allowed_ips".to_string(), json!(["0.0.0.0/0", "::/0"]));
        peers.push(JsonValue::Object(peer));
    }

    if peers.is_empty() {
        return None;
    }

    let mut obj = Map::new();
    obj.insert("type".to_string(), json!("wireguard"));
    obj.insert("tag".to_string(), json!(tag));
    obj.insert("address".to_string(), json!(addresses));
    obj.insert("private_key".to_string(), json!(private_key));
    if let Some(mtu) = yaml_u32(proxy, "mtu").filter(|&m| m >= 1280) {
        obj.insert("mtu".to_string(), json!(mtu));
    }
    obj.insert("peers".to_string(), JsonValue::Array(peers));
    apply_common_dial_fields(proxy, &mut obj);

    Some(JsonValue::Object(obj))
}

pub(crate) fn convert_proxies(
    root: &YamlMap,
    warnings: &mut Vec<String>,
) -> ProxyConversionOutput {
    let mut output = ProxyConversionOutput::default();
    let Some(proxies) = yaml_seq(root, "proxies") else {
        return output;
    };

    let mut used_tags: HashSet<String> = HashSet::new();
    // Reserve "direct" to avoid colliding with the built-in direct outbound
    used_tags.insert("direct".to_string());

    for (idx, item) in proxies.iter().enumerate() {
        let Some(map) = item.as_mapping() else {
            output.skipped_count += 1;
            warnings.push(format!("Skipped non-mapping entry at proxies[{idx}]"));
            continue;
        };

        let raw_name = yaml_str_non_empty(map, "name").unwrap_or("proxy");
        let raw_type = yaml_str_non_empty(map, "type")
            .unwrap_or("")
            .to_ascii_lowercase();

        if raw_type.is_empty() {
            output.skipped_count += 1;
            warnings.push(format!("Skipped proxy '{raw_name}': missing 'type' field"));
            continue;
        }

        let tag = ensure_unique_tag(raw_name, &mut used_tags);

        if raw_type == "wireguard" {
            if let Some(ep) = convert_wireguard_endpoint(map, tag.clone()) {
                output.endpoints.push(ep);
                output.proxy_metas.push(ProxyMeta {
                    tag,
                    clash_type: raw_type,
                });
                output.converted_count += 1;
            } else {
                used_tags.remove(&tag);
                output.skipped_count += 1;
                warnings.push(format!(
                    "Skipped WireGuard proxy '{raw_name}': missing required fields (private-key, server, port, or public-key)"
                ));
            }
            continue;
        }

        let converted = match raw_type.as_str() {
            "ss" | "shadowsocks" => convert_ss(map, tag.clone(), warnings),
            "vmess" => convert_vmess(map, tag.clone()),
            "vless" => convert_vless(map, tag.clone(), warnings),
            "trojan" => convert_trojan(map, tag.clone()),
            "hysteria2" => convert_hysteria2(map, tag.clone()),
            "hysteria" => convert_hysteria(map, tag.clone(), warnings),
            "tuic" => convert_tuic(map, tag.clone()),
            "anytls" => convert_anytls(map, tag.clone()),
            "socks5" | "socks" => convert_socks5(map, tag.clone()),
            "http" => convert_http(map, tag.clone()),
            other => {
                used_tags.remove(&tag);
                output.skipped_count += 1;
                warnings.push(format!(
                    "Skipped proxy '{raw_name}': protocol '{other}' is not supported by sing-box 1.14"
                ));
                continue;
            }
        };

        if let Some(ob) = converted {
            output.outbounds.push(ob);
            output.proxy_metas.push(ProxyMeta {
                tag,
                clash_type: raw_type,
            });
            output.converted_count += 1;
        } else {
            used_tags.remove(&tag);
            output.skipped_count += 1;
            warnings.push(format!(
                "Skipped proxy '{raw_name}' ({raw_type}): missing required fields"
            ));
        }
    }

    output
}
