#[allow(unused_imports)]
use super::*;

pub(super) const MAX_TRAY_GROUPS: usize = 10;
pub(super) const MAX_TRAY_NODES_PER_GROUP: usize = 30;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrayProxyNodeItem {
    pub name: String,
    pub delay_ms: Option<u64>,
    pub delay_tested: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrayProxyGroup {
    pub name: String,
    pub now: String,
    pub nodes: Vec<TrayProxyNodeItem>,
    pub truncated: bool,
}

#[derive(Debug, Clone)]
pub(super) enum TrayDynamicAction {
    SelectProfile(String),
    SelectNode { group: String, node: String },
}

pub(super) struct TraySnapshot {
    core_status: String,
    raw_proxies: HashMap<String, ProxyNodeDto>,
    delay_cache: HashMap<String, Option<u64>>,
    action_map: HashMap<String, TrayDynamicAction>,
    fetch_generation: u64,
}

impl Default for TraySnapshot {
    fn default() -> Self {
        Self {
            core_status: "stopped".to_string(),
            raw_proxies: HashMap::new(),
            delay_cache: HashMap::new(),
            action_map: HashMap::new(),
            fetch_generation: 0,
        }
    }
}

#[derive(Default)]
pub struct TrayState {
    inner: Mutex<TraySnapshot>,
}

impl TrayState {
    fn core_status(&self) -> String {
        self.inner
            .lock()
            .map(|g| g.core_status.clone())
            .unwrap_or_else(|_| "stopped".to_string())
    }

    pub fn core_status_snapshot(&self) -> String {
        self.core_status()
    }

    fn selector_groups(&self, mode: &str) -> Vec<TrayProxyGroup> {
        let Ok(guard) = self.inner.lock() else {
            return Vec::new();
        };
        if guard.core_status != "running" || guard.raw_proxies.is_empty() {
            return Vec::new();
        }
        build_tray_proxy_groups_with_limits(
            &guard.raw_proxies,
            &guard.delay_cache,
            mode,
            MAX_TRAY_GROUPS,
            MAX_TRAY_NODES_PER_GROUP,
        )
    }

    pub fn all_selector_groups(&self, mode: &str) -> Vec<TrayProxyGroup> {
        let Ok(guard) = self.inner.lock() else {
            return Vec::new();
        };
        if guard.core_status != "running" || guard.raw_proxies.is_empty() {
            return Vec::new();
        }
        build_tray_proxy_groups_with_limits(
            &guard.raw_proxies,
            &guard.delay_cache,
            mode,
            usize::MAX,
            usize::MAX,
        )
    }

    fn set_action_map(&self, next: HashMap<String, TrayDynamicAction>) {
        if let Ok(mut guard) = self.inner.lock() {
            guard.action_map = next;
        }
    }

    fn lookup_action(&self, id: &str) -> Option<TrayDynamicAction> {
        self.inner
            .lock()
            .ok()
            .and_then(|g| g.action_map.get(id).cloned())
    }
}

pub(super) fn latest_delay_ms(entry: Option<&ProxyNodeDto>) -> Option<u64> {
    entry
        .and_then(|item| item.history.last())
        .map(|h| h.delay)
        .filter(|&d| d > 0)
}

pub fn build_tray_proxy_groups(
    proxies: &HashMap<String, ProxyNodeDto>,
    mode: &str,
) -> Vec<TrayProxyGroup> {
    let empty_cache = HashMap::new();
    build_tray_proxy_groups_with_limits(
        proxies,
        &empty_cache,
        mode,
        MAX_TRAY_GROUPS,
        MAX_TRAY_NODES_PER_GROUP,
    )
}

pub(super) fn resolve_cached_delay(
    proxies: &HashMap<String, ProxyNodeDto>,
    delay_cache: &HashMap<String, Option<u64>>,
    child_name: &str,
) -> (Option<u64>, bool) {
    if let Some(&cached) = delay_cache.get(child_name) {
        return (cached.filter(|&d| d > 0), true);
    }
    let leaf = nodes::resolve_leaf_name(proxies, child_name);
    if leaf != child_name {
        if let Some(&cached) = delay_cache.get(leaf) {
            return (cached.filter(|&d| d > 0), true);
        }
    }
    let from_history = latest_delay_ms(proxies.get(child_name))
        .or_else(|| (leaf != child_name).then(|| latest_delay_ms(proxies.get(leaf))).flatten());
    (from_history, from_history.is_some())
}

pub fn build_tray_proxy_groups_with_limits(
    proxies: &HashMap<String, ProxyNodeDto>,
    delay_cache: &HashMap<String, Option<u64>>,
    mode: &str,
    max_groups: usize,
    max_nodes_per_group: usize,
) -> Vec<TrayProxyGroup> {
    let is_group = |entry: &ProxyNodeDto| !entry.all.is_empty();
    let is_hidden_synthetic_global =
        |name: &str, entry: &ProxyNodeDto| name == "GLOBAL" && entry.proxy_type.eq_ignore_ascii_case("fallback");

    let mut other_names: Vec<String> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();

    let global_entry = proxies.get("GLOBAL");
    let has_real_global =
        global_entry.is_some_and(|e| is_group(e) && !is_hidden_synthetic_global("GLOBAL", e));

    if let Some(ge) = global_entry {
        for candidate in &ge.all {
            if candidate == "GLOBAL" {
                continue;
            }
            if let Some(entry) = proxies.get(candidate) {
                if is_group(entry) && seen.insert(candidate.clone()) {
                    other_names.push(candidate.clone());
                }
            }
        }
    }

    let mut remaining: Vec<String> = proxies
        .iter()
        .filter(|(name, entry)| *name != "GLOBAL" && is_group(entry) && !seen.contains(*name))
        .map(|(name, _)| name.clone())
        .collect();
    remaining.sort();
    other_names.extend(remaining);

    let mut ordered_names: Vec<String> = Vec::new();
    if has_real_global && (mode.eq_ignore_ascii_case("global") || other_names.is_empty()) {
        ordered_names.push("GLOBAL".to_string());
    }
    ordered_names.extend(other_names);

    let mut result = Vec::new();
    for group_name in ordered_names {
        let Some(group_entry) = proxies.get(&group_name) else {
            continue;
        };
        if !group_entry.proxy_type.eq_ignore_ascii_case("selector") {
            continue;
        }
        let now = group_entry.now.clone().unwrap_or_default();
        let all_nodes: Vec<TrayProxyNodeItem> = group_entry
            .all
            .iter()
            .map(|child_name| {
                let (delay_ms, delay_tested) = resolve_cached_delay(proxies, delay_cache, child_name);
                TrayProxyNodeItem {
                    name: child_name.clone(),
                    delay_ms,
                    delay_tested,
                }
            })
            .collect();

        let truncated = all_nodes.len() > max_nodes_per_group;
        let visible_nodes = if truncated {
            let mut slice: Vec<TrayProxyNodeItem> = all_nodes
                .iter()
                .take(max_nodes_per_group)
                .cloned()
                .collect();
            if !now.is_empty() && !slice.iter().any(|n| n.name == now) {
                if let Some(active_item) = all_nodes.iter().find(|n| n.name == now).cloned() {
                    if let Some(last) = slice.last_mut() {
                        *last = active_item;
                    }
                }
            }
            slice
        } else {
            all_nodes
        };

        result.push(TrayProxyGroup {
            name: group_name,
            now,
            nodes: visible_nodes,
            truncated,
        });
        if result.len() >= max_groups {
            break;
        }
    }

    result
}

