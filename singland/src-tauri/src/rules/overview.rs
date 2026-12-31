#[allow(unused_imports)]
use super::*;

pub(super) fn has_bundled_ruleset_match(
    dir: &Path,
    url: &str,
    path: &str,
    tag: &str,
    is_safe: fn(&str) -> bool,
) -> bool {
    let mut candidates = Vec::new();
    for raw in [url, path] {
        if let Some(segment) = raw
            .split(['?', '#'])
            .next()
            .and_then(|s| s.rsplit('/').next())
        {
            let decoded = segment.replace("%21", "!").replace("%40", "@");
            if is_safe(&decoded) {
                candidates.push(decoded.to_ascii_lowercase());
            }
        }
    }
    let trimmed_tag = tag.trim();
    if !trimmed_tag.is_empty() {
        let lower = trimmed_tag.to_ascii_lowercase();
        let candidate = if lower.ends_with(".srs") {
            lower
        } else {
            format!("{lower}.srs")
        };
        if is_safe(&candidate) && !candidates.contains(&candidate) {
            candidates.push(candidate);
        }
    }

    candidates.iter().any(|name| dir.join(name).is_file())
}

pub(super) fn parse_profile_overview_json(
    raw_json: &str,
    geoip_dir: &Path,
    geosite_dir: &Path,
) -> Result<ProfileRulesOverviewDto, String> {
    let root: Value = serde_json::from_str(raw_json)
        .map_err(|e| format!("Invalid sing-box JSON profile: {e}"))?;

    let mut outbounds = Vec::new();
    let mut seen_tags = HashSet::new();
    if let Some(items) = root.get("outbounds").and_then(Value::as_array) {
        for item in items {
            let Some(tag) = item
                .get("tag")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
            else {
                continue;
            };
            let outbound_type = item
                .get("type")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            if outbound_type == "dns" {
                continue;
            }
            if seen_tags.insert(tag.to_string()) {
                outbounds.push(OutboundSummaryDto {
                    tag: tag.to_string(),
                    outbound_type,
                });
            }
        }
    }

    if let Some(items) = root.get("endpoints").and_then(Value::as_array) {
        for item in items {
            let Some(tag) = item
                .get("tag")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
            else {
                continue;
            };
            let ep_type = item
                .get("type")
                .and_then(Value::as_str)
                .unwrap_or("endpoint")
                .to_string();
            if seen_tags.insert(tag.to_string()) {
                outbounds.push(OutboundSummaryDto {
                    tag: tag.to_string(),
                    outbound_type: ep_type,
                });
            }
        }
    }

    let route = root.get("route").and_then(Value::as_object);
    let final_outbound = route
        .and_then(|r| r.get("final"))
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or("")
        .to_string();

    let profile_rules_count = route
        .and_then(|r| r.get("rules"))
        .and_then(Value::as_array)
        .map(Vec::len)
        .unwrap_or(0);

    let mut rule_sets = Vec::new();
    if let Some(items) = route
        .and_then(|r| r.get("rule_set"))
        .and_then(Value::as_array)
    {
        for item in items {
            let Some(obj) = item.as_object() else {
                continue;
            };
            let tag = obj
                .get("tag")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_string();
            if tag.is_empty() {
                continue;
            }
            let rule_set_type = obj
                .get("type")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let format = obj
                .get("format")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let url = obj
                .get("url")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let path = obj
                .get("path")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let download_detour = obj
                .get("download_detour")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let update_interval = obj
                .get("update_interval")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let rules_count = obj
                .get("rules")
                .and_then(Value::as_array)
                .map(Vec::len)
                .unwrap_or(0);
            let builtin_geoip = (rule_set_type == "remote" || rule_set_type == "local")
                && has_bundled_ruleset_match(
                    geoip_dir,
                    &url,
                    &path,
                    &tag,
                    is_safe_geoip_filename,
                );
            let builtin_geosite = (rule_set_type == "remote" || rule_set_type == "local")
                && has_bundled_ruleset_match(
                    geosite_dir,
                    &url,
                    &path,
                    &tag,
                    is_safe_geosite_filename,
                );

            rule_sets.push(RuleSetInfoDto {
                tag,
                rule_set_type,
                format,
                url,
                path,
                download_detour,
                update_interval,
                rules_count,
                builtin_geoip,
                builtin_geosite,
            });
        }
    }

    Ok(ProfileRulesOverviewDto {
        final_outbound,
        rule_sets,
        outbounds,
        profile_rules_count,
    })
}

