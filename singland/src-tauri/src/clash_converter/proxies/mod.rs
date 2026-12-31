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

mod transport;
pub use transport::*;
mod protocols;
pub use protocols::*;
mod wireguard;
pub use wireguard::*;
