use super::proxies::ProxyConversionOutput;
use super::{yaml_bool, yaml_seq, yaml_str_non_empty, yaml_string_list, yaml_u32};
use regex::Regex;
use serde_json::{json, Map, Value as JsonValue};
use serde_yaml_ng::Mapping as YamlMap;
use std::collections::{HashMap, HashSet};

#[derive(Debug, Default)]
pub(crate) struct GroupConversionOutput {
    pub group_outbounds: Vec<JsonValue>,
    /// Groups whose members were solely REJECT / REJECT-DROP, mapped to `"drop"` or `"default"`
    /// so rules targeting them are converted directly into `{"action": "reject"}`.
    pub reject_group_aliases: HashMap<String, Option<String>>,
    pub primary_group_tag: Option<String>,
    pub converted_count: usize,
}

#[derive(Debug, Clone)]
struct PendingGroup {
    tag: String,
    kind: String, // "selector" | "urltest"
    members: Vec<String>,
    url: Option<String>,
    interval: Option<String>,
    tolerance: Option<u32>,
}

fn compile_optional_regex(pattern: Option<&str>, group_name: &str, field: &str, warnings: &mut Vec<String>) -> Option<Regex> {
    let p = pattern?;
    match Regex::new(p) {
        Ok(re) => Some(re),
        Err(e) => {
            warnings.push(format!(
                "Group '{group_name}': invalid {field} regex '{p}': {e}"
            ));
            None
        }
    }
}

fn push_unique_str(list: &mut Vec<String>, seen: &mut HashSet<String>, item: String) {
    if seen.insert(item.clone()) {
        list.push(item);
    }
}

pub(crate) fn convert_groups(
    root: &YamlMap,
    proxy_conv: &ProxyConversionOutput,
    warnings: &mut Vec<String>,
) -> GroupConversionOutput {
    let mut output = GroupConversionOutput::default();
    let Some(raw_groups) = yaml_seq(root, "proxy-groups") else {
        // No proxy-groups declared: synthesize a default selector if we have proxies
        if !proxy_conv.proxy_metas.is_empty() {
            let mut members: Vec<String> = proxy_conv
                .proxy_metas
                .iter()
                .map(|m| m.tag.clone())
                .collect();
            members.push("direct".to_string());
            output.group_outbounds.push(json!({
                "type": "selector",
                "tag": "Proxy",
                "outbounds": members,
            }));
            output.primary_group_tag = Some("Proxy".to_string());
            output.converted_count = 1;
        }
        return output;
    };

    let proxy_tags: HashSet<String> = proxy_conv
        .proxy_metas
        .iter()
        .map(|m| m.tag.clone())
        .collect();

    // First pass: collect candidate group definitions and detect pure-REJECT groups
    let mut pending: Vec<PendingGroup> = Vec::new();
    let mut seen_group_tags: HashSet<String> = HashSet::new();

    for (idx, item) in raw_groups.iter().enumerate() {
        let Some(map) = item.as_mapping() else {
            warnings.push(format!("Skipped non-mapping entry at proxy-groups[{idx}]"));
            continue;
        };

        let Some(raw_name) = yaml_str_non_empty(map, "name") else {
            warnings.push(format!("Skipped proxy-groups[{idx}]: missing 'name'"));
            continue;
        };
        if raw_name.eq_ignore_ascii_case("direct") {
            warnings.push(format!(
                "Skipped proxy group '{raw_name}': conflicts with built-in direct outbound"
            ));
            continue;
        }
        if !seen_group_tags.insert(raw_name.to_string()) {
            warnings.push(format!("Skipped duplicate proxy group '{raw_name}'"));
            continue;
        }

        let raw_type = yaml_str_non_empty(map, "type")
            .unwrap_or("select")
            .to_ascii_lowercase();

        let sb_type = match raw_type.as_str() {
            "select" => "selector",
            "url-test" => "urltest",
            "fallback" => {
                warnings.push(format!(
                    "Group '{raw_name}': Clash 'fallback' group converted to sing-box 'urltest'"
                ));
                "urltest"
            }
            "load-balance" => {
                warnings.push(format!(
                    "Group '{raw_name}': Clash 'load-balance' group converted to sing-box 'urltest'"
                ));
                "urltest"
            }
            "relay" => {
                warnings.push(format!(
                    "Skipped group '{raw_name}': Clash 'relay' groups are not supported (use outbound detour instead)"
                ));
                continue;
            }
            other => {
                warnings.push(format!(
                    "Group '{raw_name}': unknown group type '{other}', falling back to 'selector'"
                ));
                "selector"
            }
        };

        if !yaml_string_list(map, "use").is_empty() {
            warnings.push(format!(
                "Group '{raw_name}': 'use' (proxy-providers) references were skipped"
            ));
        }

        let raw_members = yaml_string_list(map, "proxies");
        let include_all = yaml_bool(map, "include-all") == Some(true)
            || yaml_bool(map, "include-all-proxies") == Some(true);

        let filter_re = compile_optional_regex(
            yaml_str_non_empty(map, "filter"),
            raw_name,
            "filter",
            warnings,
        );
        let exclude_re = compile_optional_regex(
            yaml_str_non_empty(map, "exclude-filter"),
            raw_name,
            "exclude-filter",
            warnings,
        );
        let exclude_types: Vec<String> = yaml_str_non_empty(map, "exclude-type")
            .map(|s| {
                s.split('|')
                    .map(|p| p.trim().to_ascii_lowercase())
                    .filter(|p| !p.is_empty())
                    .collect()
            })
            .unwrap_or_default();

        let mut members: Vec<String> = Vec::new();
        let mut members_seen: HashSet<String> = HashSet::new();
        let mut saw_reject = false;
        let mut reject_drop = false;

        for member in raw_members {
            let upper = member.to_ascii_uppercase();
            match upper.as_str() {
                "DIRECT" | "COMPATIBLE" => {
                    push_unique_str(&mut members, &mut members_seen, "direct".to_string())
                }
                "REJECT" => {
                    saw_reject = true;
                }
                "REJECT-DROP" => {
                    saw_reject = true;
                    reject_drop = true;
                }
                "PASS" => {}
                _ => {
                    if member != raw_name {
                        push_unique_str(&mut members, &mut members_seen, member);
                    }
                }
            }
        }

        if include_all {
            for meta in &proxy_conv.proxy_metas {
                if !exclude_types.is_empty()
                    && exclude_types
                        .iter()
                        .any(|et| et == &meta.clash_type)
                {
                    continue;
                }
                if let Some(ref re) = filter_re {
                    if !re.is_match(&meta.tag) {
                        continue;
                    }
                }
                if let Some(ref re) = exclude_re {
                    if re.is_match(&meta.tag) {
                        continue;
                    }
                }
                push_unique_str(&mut members, &mut members_seen, meta.tag.clone());
            }
        }

        // Pure REJECT group -> fold into reject_group_aliases so sing-box 1.14 rules use action: "reject"
        if saw_reject && members.is_empty() {
            let method = if reject_drop {
                Some("drop".to_string())
            } else {
                None
            };
            output
                .reject_group_aliases
                .insert(raw_name.to_string(), method);
            continue;
        }

        if saw_reject {
            warnings.push(format!(
                "Group '{raw_name}': removed 'REJECT' option because sing-box 1.14 removed legacy block outbound"
            ));
        }

        let url = yaml_str_non_empty(map, "url").map(str::to_string);
        let interval = yaml_u32(map, "interval")
            .filter(|&v| v > 0)
            .map(|v| format!("{v}s"));
        let tolerance = yaml_u32(map, "tolerance");

        pending.push(PendingGroup {
            tag: raw_name.to_string(),
            kind: sb_type.to_string(),
            members,
            url,
            interval,
            tolerance,
        });
    }

    // Second pass: validate member references against known proxies + surviving groups + "direct"
    let valid_group_tags: HashSet<String> = pending.iter().map(|g| g.tag.clone()).collect();
    let mut allowed_targets: HashSet<String> = HashSet::new();
    allowed_targets.insert("direct".to_string());
    allowed_targets.extend(proxy_tags);
    allowed_targets.extend(valid_group_tags);

    for mut group in pending {
        let mut filtered: Vec<String> = Vec::new();
        let mut filtered_seen: HashSet<String> = HashSet::new();
        for member in group.members.drain(..) {
            if output.reject_group_aliases.contains_key(&member) {
                continue;
            }
            if allowed_targets.contains(&member) && member != group.tag {
                push_unique_str(&mut filtered, &mut filtered_seen, member);
            }
        }

        if filtered.is_empty() {
            warnings.push(format!(
                "Group '{}' had no valid outbounds left after filtering; added 'direct' fallback",
                group.tag
            ));
            filtered.push("direct".to_string());
        }

        if output.primary_group_tag.is_none()
            && !group.tag.eq_ignore_ascii_case("GLOBAL")
            && filtered.iter().any(|m| m != "direct")
        {
            output.primary_group_tag = Some(group.tag.clone());
        }

        let mut obj = Map::new();
        obj.insert("type".to_string(), json!(group.kind));
        obj.insert("tag".to_string(), json!(group.tag));
        obj.insert("outbounds".to_string(), json!(filtered));

        if group.kind == "urltest" {
            if let Some(url) = group.url {
                obj.insert("url".to_string(), json!(url));
            }
            if let Some(interval) = group.interval {
                obj.insert("interval".to_string(), json!(interval));
            }
            if let Some(tol) = group.tolerance {
                obj.insert("tolerance".to_string(), json!(tol));
            }
        }

        output.group_outbounds.push(JsonValue::Object(obj));
        output.converted_count += 1;
    }

    if output.primary_group_tag.is_none() {
        output.primary_group_tag = output
            .group_outbounds
            .first()
            .and_then(|g| g.get("tag"))
            .and_then(JsonValue::as_str)
            .map(str::to_string);
    }

    output
}
