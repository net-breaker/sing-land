#[allow(unused_imports)]
use super::*;

pub(super) fn convert_ss(proxy: &YamlMap, tag: String, warnings: &mut Vec<String>) -> Option<JsonValue> {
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

pub(super) fn convert_vmess(proxy: &YamlMap, tag: String) -> Option<JsonValue> {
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

pub(super) fn convert_vless(proxy: &YamlMap, tag: String, warnings: &mut Vec<String>) -> Option<JsonValue> {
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

pub(super) fn convert_trojan(proxy: &YamlMap, tag: String) -> Option<JsonValue> {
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

pub(super) fn convert_hysteria2(proxy: &YamlMap, tag: String) -> Option<JsonValue> {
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

pub(super) fn convert_hysteria(proxy: &YamlMap, tag: String, warnings: &mut Vec<String>) -> Option<JsonValue> {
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

pub(super) fn convert_tuic(proxy: &YamlMap, tag: String) -> Option<JsonValue> {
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

pub(super) fn convert_anytls(proxy: &YamlMap, tag: String) -> Option<JsonValue> {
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

pub(super) fn convert_socks5(proxy: &YamlMap, tag: String) -> Option<JsonValue> {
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

pub(super) fn convert_http(proxy: &YamlMap, tag: String) -> Option<JsonValue> {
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

