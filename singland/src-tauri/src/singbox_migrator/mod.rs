//! Automatic compatibility migrator for legacy sing-box (1.10–1.13) JSON configurations
//! targeting sing-box 1.14+.
//!
//! Many subscription providers and user-supplied sing-box JSON profiles still emit pre-1.14
//! syntax (legacy `dns.servers[*].address`, `dns.fakeip`, `dns.rules[*].outbound`,
//! `detour: "direct"` pointing to an empty direct outbound, legacy inbound `sniff` /
//! `domain_strategy` / `inet4_address`, legacy `type: "dns"` outbounds, or outbound
//! `domain_strategy`). This module upgrades those constructs in-place into valid sing-box 1.14
//! JSON while leaving already-modern configurations completely untouched.

use serde_json::{json, Map, Value};
use std::collections::{HashMap, HashSet};
use std::net::IpAddr;
use url::Url;

mod helpers;
pub use helpers::*;
mod inbounds;
pub use inbounds::*;
mod dns;
pub use dns::*;
mod resolver;
pub use resolver::*;
#[cfg(test)]
mod tests;
