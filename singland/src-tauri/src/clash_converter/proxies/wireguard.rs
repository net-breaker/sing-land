#[allow(unused_imports)]
use super::*;

pub(super) fn normalize_wg_address(raw: &str, default_prefix: u8) -> String {
    let trimmed = raw.trim();
    if trimmed.contains('/') {
        trimmed.to_string()
    } else {
        format!("{trimmed}/{default_prefix}")
    }
}

pub(super) fn parse_wg_reserved(map: &YamlMap) -> Option<Vec<u8>> {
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

pub(super) fn convert_wireguard_endpoint(proxy: &YamlMap, tag: String) -> Option<JsonValue> {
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
