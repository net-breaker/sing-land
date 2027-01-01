use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;

pub const EXIT_OK: i32 = 0;
pub const EXIT_ERROR: i32 = 1;
pub const EXIT_USAGE: i32 = 2;
pub const EXIT_APP_NOT_RUNNING: i32 = 3;
pub const EXIT_PRIVILEGE_REQUIRED: i32 = 4;
pub const EXIT_NOT_FOUND: i32 = 5;

pub const ERR_APP_NOT_RUNNING: &str = "APP_NOT_RUNNING";
pub const ERR_UNSUPPORTED_PLATFORM: &str = "UNSUPPORTED_PLATFORM";
pub const ERR_UNAUTHORIZED: &str = "UNAUTHORIZED";
pub const ERR_PROTOCOL_MISMATCH: &str = "PROTOCOL_MISMATCH";
pub const ERR_BAD_REQUEST: &str = "BAD_REQUEST";
pub const ERR_PRIVILEGE_REQUIRED: &str = "PRIVILEGE_REQUIRED";
pub const ERR_NOT_FOUND: &str = "NOT_FOUND";
pub const ERR_AMBIGUOUS: &str = "AMBIGUOUS";
pub const ERR_TIMEOUT: &str = "TIMEOUT";
pub const ERR_INTERNAL: &str = "INTERNAL_ERROR";

pub fn exit_code_for_error_code(code: &str) -> i32 {
    match code {
        ERR_APP_NOT_RUNNING => EXIT_APP_NOT_RUNNING,
        ERR_PRIVILEGE_REQUIRED => EXIT_PRIVILEGE_REQUIRED,
        ERR_NOT_FOUND | ERR_AMBIGUOUS => EXIT_NOT_FOUND,
        ERR_BAD_REQUEST => EXIT_USAGE,
        _ => EXIT_ERROR,
    }
}

/// Discovery & per-session authentication metadata written atomically to `~/.singland/ctl.json`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CtlConnectionInfo {
    pub protocol_version: u32,
    pub pid: u32,
    pub app_version: String,
    pub endpoint: String,
    pub token: String,
}

/// Authenticated RPC request envelope sent from CLI client to running Singland GUI.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CtlEnvelope {
    pub protocol_version: u32,
    pub token: String,
    pub request: CtlRequest,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum CtlRequest {
    Status,
    ModeGet,
    ModeSet {
        mode: String,
    },
    ModeToggle,
    ModeCycle,
    TunGet,
    TunSet {
        enabled: bool,
    },
    TunToggle,
    SysproxyGet,
    SysproxySet {
        enabled: bool,
    },
    SysproxyToggle,
    CoreStatus,
    CoreStart,
    CoreStop,
    CoreRestart,
    CoreToggle,
    ProfileList,
    ProfileSelect {
        target: String,
    },
    NodeList {
        #[serde(default)]
        group: Option<String>,
    },
    NodeSelect {
        group: String,
        node: String,
    },
    NodeTest {
        target: String,
        #[serde(default)]
        is_group: bool,
        #[serde(default)]
        url: Option<String>,
        #[serde(default)]
        timeout_ms: Option<u64>,
    },
    EnvCommand {
        #[serde(default)]
        shell: Option<String>,
    },
    OpenUi {
        #[serde(default)]
        route: Option<String>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CtlError {
    pub code: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CtlResponse {
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<CtlData>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<CtlError>,
}

impl CtlResponse {
    pub fn ok(data: CtlData) -> Self {
        Self {
            ok: true,
            data: Some(data),
            error: None,
        }
    }

    pub fn err(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            ok: false,
            data: None,
            error: Some(CtlError {
                code: code.into(),
                message: message.into(),
            }),
        }
    }

    /// Converts the wire response into clean public JSON (unwrapping the internal `CtlData` tag).
    pub fn to_public_json(&self) -> Value {
        let mut map = serde_json::Map::new();
        map.insert("ok".to_string(), Value::Bool(self.ok));
        if let Some(ref data) = self.data {
            map.insert("data".to_string(), data.to_public_json());
        }
        if let Some(ref error) = self.error {
            map.insert(
                "error".to_string(),
                serde_json::to_value(error).unwrap_or(Value::Null),
            );
        }
        Value::Object(map)
    }

    /// Returns the offline JSON payload specifically shaped for `status --json` when Singland is not running.
    pub fn offline_status_json(message: &str) -> Value {
        json!({
            "ok": false,
            "error": {
                "code": ERR_APP_NOT_RUNNING,
                "message": message,
            },
            "data": {
                "appRunning": false,
                "coreStatus": "stopped",
            }
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CtlData {
    Status(StatusPayload),
    Mode(ModePayload),
    Toggle(TogglePayload),
    Core(CorePayload),
    ProfileList(ProfileListPayload),
    ProfileSelect(ProfileSelectPayload),
    NodeList(NodeListPayload),
    NodeSelect(NodeSelectPayload),
    NodeTest(NodeTestPayload),
    Env(EnvPayload),
    Ui(UiPayload),
}

impl CtlData {
    pub fn to_public_json(&self) -> Value {
        match self {
            Self::Status(v) => serde_json::to_value(v).unwrap_or(Value::Null),
            Self::Mode(v) => serde_json::to_value(v).unwrap_or(Value::Null),
            Self::Toggle(v) => serde_json::to_value(v).unwrap_or(Value::Null),
            Self::Core(v) => serde_json::to_value(v).unwrap_or(Value::Null),
            Self::ProfileList(v) => serde_json::to_value(v).unwrap_or(Value::Null),
            Self::ProfileSelect(v) => serde_json::to_value(v).unwrap_or(Value::Null),
            Self::NodeList(v) => serde_json::to_value(v).unwrap_or(Value::Null),
            Self::NodeSelect(v) => serde_json::to_value(v).unwrap_or(Value::Null),
            Self::NodeTest(v) => serde_json::to_value(v).unwrap_or(Value::Null),
            Self::Env(v) => serde_json::to_value(v).unwrap_or(Value::Null),
            Self::Ui(v) => serde_json::to_value(v).unwrap_or(Value::Null),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TunStatusSummary {
    pub enabled: bool,
    pub stack: String,
    pub strict_route: bool,
    pub mtu: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ProfileRef {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct GroupActiveRef {
    pub name: String,
    pub now: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct StatusPayload {
    pub app_running: bool,
    pub app_version: String,
    pub pid: u32,
    pub core_status: String,
    pub active_backend: String,
    pub mode: String,
    pub port: u16,
    pub allow_lan: bool,
    pub system_proxy: bool,
    pub tun: TunStatusSummary,
    pub profile: Option<ProfileRef>,
    pub groups: Vec<GroupActiveRef>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ModePayload {
    pub mode: String,
    pub previous_mode: String,
    pub changed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TogglePayload {
    pub target: String,
    pub enabled: bool,
    pub previous_enabled: bool,
    pub changed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CorePayload {
    pub core_status: String,
    pub active_backend: String,
    pub profile: Option<ProfileRef>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ProfileSummary {
    pub id: String,
    pub name: String,
    pub selected: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ProfileListPayload {
    pub selected_id: Option<String>,
    pub profiles: Vec<ProfileSummary>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ProfileSelectPayload {
    pub profile: ProfileSummary,
    pub restarted_core: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ProxyNodeSummary {
    pub name: String,
    pub delay_ms: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ProxyGroupSummary {
    pub name: String,
    pub now: String,
    pub nodes: Vec<ProxyNodeSummary>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct NodeListPayload {
    pub groups: Vec<ProxyGroupSummary>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct NodeSelectPayload {
    pub group: String,
    pub node: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct NodeTestPayload {
    pub target: String,
    pub is_group: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub delay_ms: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub delays: Option<BTreeMap<String, u64>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct EnvPayload {
    pub shell: String,
    pub port: u16,
    pub command: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct UiPayload {
    pub route: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrips_wire_envelope_and_unwraps_public_json() {
        let env = CtlEnvelope {
            protocol_version: 1,
            token: "abc".to_string(),
            request: CtlRequest::ModeSet {
                mode: "global".to_string(),
            },
        };
        let encoded = serde_json::to_string(&env).unwrap();
        let decoded: CtlEnvelope = serde_json::from_str(&encoded).unwrap();
        assert_eq!(decoded, env);

        let resp = CtlResponse::ok(CtlData::Mode(ModePayload {
            mode: "global".to_string(),
            previous_mode: "rule".to_string(),
            changed: true,
        }));
        let wire = serde_json::to_string(&resp).unwrap();
        let decoded_resp: CtlResponse = serde_json::from_str(&wire).unwrap();
        assert_eq!(decoded_resp, resp);

        let public = decoded_resp.to_public_json();
        assert_eq!(public["ok"], Value::Bool(true));
        assert_eq!(public["data"]["mode"], "global");
        assert!(public["data"].get("kind").is_none());
    }

    #[test]
    fn maps_error_codes_to_expected_exit_codes() {
        assert_eq!(exit_code_for_error_code(ERR_APP_NOT_RUNNING), EXIT_APP_NOT_RUNNING);
        assert_eq!(exit_code_for_error_code(ERR_PRIVILEGE_REQUIRED), EXIT_PRIVILEGE_REQUIRED);
        assert_eq!(exit_code_for_error_code(ERR_NOT_FOUND), EXIT_NOT_FOUND);
        assert_eq!(exit_code_for_error_code(ERR_AMBIGUOUS), EXIT_NOT_FOUND);
        assert_eq!(exit_code_for_error_code(ERR_BAD_REQUEST), EXIT_USAGE);
        assert_eq!(exit_code_for_error_code(ERR_INTERNAL), EXIT_ERROR);
    }
}
