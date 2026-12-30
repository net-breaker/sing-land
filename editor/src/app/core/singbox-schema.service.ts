import { Injectable, signal } from "@angular/core";
import { invoke } from "@tauri-apps/api/core";
import { jsonDefaults } from "monaco-editor/languages/features/json/register";
import { Locale } from "./i18n.service";

export interface SingboxSchemaDto {
  version: string;
  schemaJson: string;
}

type DocDict = Record<string, { en: string; zh: string }>;

const TOP_LEVEL_DOCS: DocDict = {
  $schema: {
    en: "Optional JSON Schema reference URL.",
    zh: "可选的 JSON Schema 引用地址。"
  },
  log: {
    en: "**Logging** — Controls log level (`trace`, `debug`, `info`, `warn`, `error`, `fatal`), timestamp display, and output file.",
    zh: "**日志配置** — 控制日志级别（`trace`、`debug`、`info`、`warn`、`error`、`fatal`）、时间戳显示和输出文件。"
  },
  dns: {
    en: "**DNS Engine** — Configures typed DNS servers (`local`, `udp`, `https`, `tls`, `quic`, `tailscale`, `fakeip`), DNS routing rules, and caching strategy.",
    zh: "**DNS 引擎** — 配置类型化 DNS 服务器（`local`、`udp`、`https`、`tls`、`quic`、`tailscale`、`fakeip`）、DNS 分流规则与缓存策略。"
  },
  ntp: {
    en: "**NTP Client** — Synchronizes internal clock for TLS/time-sensitive protocols without modifying system time.",
    zh: "**NTP 时间同步** — 为 TLS 等时间敏感协议提供内部时钟校准（不修改系统时间）。"
  },
  certificate: {
    en: "**TLS Root Certificates** — Configures trusted CA certificate store (`system`, `mozilla`, `chrome`, `none`) and custom PEM certificates.",
    zh: "**TLS 根证书** — 配置受信任的 CA 证书库（`system`、`mozilla`、`chrome`、`none`）及自定义 PEM 证书。"
  },
  certificate_providers: {
    en: "**Certificate Providers** — Reusable TLS certificate providers (e.g. ACME) referenced by tag.",
    zh: "**证书提供者** — 可按 `tag` 复用的 TLS 证书提供者（如 ACME 自动签发）。"
  },
  http_clients: {
    en: "**HTTP Clients** — Reusable HTTP client definitions referenced by remote rule-sets or services.",
    zh: "**HTTP 客户端** — 可供远程规则集或服务按 `tag` 引用的复用 HTTP 客户端配置。"
  },
  network_namespaces: {
    en: "**Network Namespaces** — Linux network namespace definitions referenced by tag.",
    zh: "**网络命名空间** — Linux 网络命名空间定义，可按 `tag` 引用。"
  },
  endpoints: {
    en: "**Mesh & VPN Endpoints** — Bidirectional first-class network endpoints (`tailscale`, `wireguard`, etc.) usable as both inbound and outbound targets.",
    zh: "**组网端点（Endpoints）** — 双向网络端点（如 `tailscale`、`wireguard`），在路由中同时可作为入站和出站目标引用。"
  },
  inbounds: {
    en: "**Inbounds** — Local listeners and virtual interfaces (`mixed`, `tun`, `socks`, `http`, `tproxy`, `redirect`) accepting incoming traffic.",
    zh: "**入站（Inbounds）** — 本地代理监听与虚拟网卡入口（`mixed`、`tun`、`socks`、`http`、`tproxy`、`redirect`）。"
  },
  outbounds: {
    en: "**Outbounds** — Upstream proxy nodes and policy groups (`selector`, `urltest`, `direct`, `vless`, `vmess`, `trojan`, `shadowsocks`, `hysteria2`, `tuic`, `anytls`, etc.).",
    zh: "**出站（Outbounds）** — 上游代理节点与策略组（`selector`、`urltest`、`direct`、`vless`、`vmess`、`trojan`、`shadowsocks`、`hysteria2`、`tuic`、`anytls` 等）。"
  },
  route: {
    en: "**Routing Engine** — Defines ordered rule actions (`sniff`, `hijack-dns`, `resolve`, `route`, `reject`), binary/source `rule_set` definitions, `default_domain_resolver`, and `final` fallback.",
    zh: "**路由引擎（Route）** — 定义有序路由动作（`sniff`、`hijack-dns`、`resolve`、`route`、`reject`）、`rule_set` 规则集、`default_domain_resolver` 与默认兜底出口 `final`。"
  },
  services: {
    en: "**Services** — Auxiliary background network services (`resolved`, `derp`, etc.) managed by sing-box.",
    zh: "**内置服务（Services）** — 由 sing-box 托管的附加网络服务（如 `resolved`、`derp` 等）。"
  },
  experimental: {
    en: "**Experimental** — Runtime control & persistence (`clash_api` controller, `cache_file` for rule-set & FakeIP persistence, `v2ray_api`).",
    zh: "**实验性功能** — 运行时控制与持久化（`clash_api` 控制器、`cache_file` 规则集/FakeIP/节点选择缓存、`v2ray_api`）。"
  }
};

const COMMON_PROPERTY_DOCS: DocDict = {
  tag: {
    en: "Unique identifier used to reference this item in rules, detours, or DNS servers.",
    zh: "唯一标识符（Tag），用于在路由规则、前置代理（detour）或 DNS 中引用此项。"
  },
  type: {
    en: "Protocol or component type discriminator.",
    zh: "协议或组件类型标识。"
  },
  detour: {
    en: "Tag of an upstream outbound or endpoint to dial through instead of connecting directly.",
    zh: "前置代理出口的 `tag`，用于通过另一节点或端点转发连接。"
  },
  domain_resolver: {
    en: "Tag of the DNS server used to resolve domain addresses for this dialer (required in sing-box 1.12+ when `route.default_domain_resolver` is unset).",
    zh: "用于解析此连接目标域名的 DNS 服务器 `tag`（sing-box 1.12+ 中若未设置 `route.default_domain_resolver` 则必须指定）。"
  },
  default_domain_resolver: {
    en: "Default DNS server tag (or object) used by all outbounds and endpoints when dialing domain names. Required in sing-box 1.14+.",
    zh: "默认域名解析器（DNS 服务器 `tag` 或对象），供所有出站与端点在连接域名时使用（sing-box 1.14+ 必需）。"
  },
  auto_detect_interface: {
    en: "Automatically bind outbound connections to the system's default network interface to avoid TUN routing loops.",
    zh: "自动绑定系统默认物理网卡发起出站连接，避免在开启 TUN 时产生路由回环。"
  },
  final: {
    en: "Fallback target tag used when no rule matches.",
    zh: "当所有规则均未命中时使用的默认兜底目标 `tag`。"
  },
  rule_set: {
    en: "Modular binary (`.srs`) or source (`.json`) rule-set definitions or tag references reusable across `route` and `dns`.",
    zh: "模块化二进制（`.srs`）或源码（`.json`）规则集定义或引用，可在 `route` 与 `dns` 中复用。"
  },
  action: {
    en: "Rule pipeline action (`route`, `reject`, `hijack-dns`, `sniff`, `resolve`, `route-options`).",
    zh: "规则动作类型（`route`、`reject`、`hijack-dns`、`sniff`、`resolve`、`route-options`）。"
  },
  outbound: {
    en: "Target outbound or endpoint `tag` when `action` is `route` (or omitted).",
    zh: "匹配此规则后的目标出站或端点 `tag`。"
  },
  clash_api: {
    en: "Clash-compatible REST & WebSocket API used by Singland for live node switching, connections, and rules inspection.",
    zh: "兼容 Clash 的 REST/WebSocket 控制器接口，供 Singland 实现节点切换、连接监控与规则查看。"
  },
  cache_file: {
    en: "SQLite cache file storing selected proxy group choices, remote `.srs` rule-sets, and FakeIP mappings across restarts.",
    zh: "本地缓存文件，用于在重启后持久化节点选择状态、远程 `.srs` 规则集与 FakeIP 映射。"
  },
  state_directory: {
    en: "Directory path storing persistent Tailscale node identity and keys across restarts.",
    zh: "用于跨重启持久化 Tailscale 设备身份与密钥的状态目录路径。"
  },
  control_url: {
    en: "Tailscale coordination server URL (default official Tailscale, or your self-hosted Headscale URL).",
    zh: "Tailscale 控制服务器地址（默认官方服务，或填写自建 Headscale 地址）。"
  },
  auth_key: {
    en: "Pre-authenticated key for unattended Tailscale/Headscale login. Leave empty to authenticate via browser URL.",
    zh: "Tailscale / Headscale 预认证密钥；留空时可通过日志输出的浏览器链接交互授权。"
  },
  accept_routes: {
    en: "Accept subnet routes advertised by other Tailscale peers.",
    zh: "接收 Tailnet 中其他节点通告的子网路由。"
  },
  exit_node: {
    en: "Route traffic through a Tailscale exit node (specified by Tailscale IP or hostname).",
    zh: "通过指定的 Tailscale 出口节点转发流量（可填 Tailscale IP 或主机名）。"
  },
  private_key: {
    en: "Base64-encoded WireGuard Curve25519 private key.",
    zh: "Base64 编码的 WireGuard Curve25519 私钥。"
  },
  public_key: {
    en: "Base64-encoded WireGuard peer public key.",
    zh: "Base64 编码的 WireGuard 对端公钥。"
  },
  peers: {
    en: "List of remote WireGuard peers (`address`, `port`, `public_key`, `allowed_ips`, `persistent_keepalive_interval`, `reserved`).",
    zh: "WireGuard 远端对端节点列表（包含 `address`、`port`、`public_key`、`allowed_ips`、`persistent_keepalive_interval`、`reserved`）。"
  }
};

const SCHEMA_URI = "https://sing-box.sagernet.org/schema.json";

@Injectable({
  providedIn: "root"
})
export class SingboxSchemaService {
  readonly loaded = signal(false);
  readonly singboxVersion = signal<string>("");
  readonly loadError = signal<string | null>(null);

  private rawSchemaObject: Record<string, unknown> | null = null;
  private currentLocale: Locale = "en";

  async init(locale: Locale): Promise<void> {
    this.currentLocale = locale;
    try {
      const dto = await invoke<SingboxSchemaDto>("get_singbox_schema");
      const parsed = JSON.parse(dto.schemaJson) as Record<string, unknown>;
      this.rawSchemaObject = parsed;
      this.singboxVersion.set(dto.version);
      this.loadError.set(null);
      this.applyToMonaco(locale);
      this.loaded.set(true);
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      this.loadError.set(msg);
      // Still enable strict JSON validation even if binary schema is unavailable.
      jsonDefaults.setDiagnosticsOptions({
        validate: true,
        allowComments: false,
        trailingCommas: "error",
        schemaValidation: "warning",
        schemas: []
      });
    }
  }

  updateLocale(locale: Locale): void {
    if (this.currentLocale === locale) return;
    this.currentLocale = locale;
    if (this.rawSchemaObject) {
      this.applyToMonaco(locale);
    }
  }

  private applyToMonaco(locale: Locale): void {
    if (!this.rawSchemaObject) return;
    const cloned = structuredClone(this.rawSchemaObject);
    this.enrichSchemaDescriptions(cloned, locale);

    jsonDefaults.setDiagnosticsOptions({
      validate: true,
      allowComments: false,
      trailingCommas: "error",
      enableSchemaRequest: false,
      schemaValidation: "warning",
      schemas: [
        {
          uri: SCHEMA_URI,
          fileMatch: ["*"],
          schema: cloned
        }
      ]
    });
  }

  private enrichSchemaDescriptions(schema: Record<string, unknown>, locale: Locale): void {
    const lang = locale === "zh-CN" ? "zh" : "en";
    const topProps = schema["properties"];
    if (topProps && typeof topProps === "object" && !Array.isArray(topProps)) {
      for (const [key, propVal] of Object.entries(topProps as Record<string, unknown>)) {
        const doc = TOP_LEVEL_DOCS[key];
        if (doc && propVal && typeof propVal === "object" && !Array.isArray(propVal)) {
          (propVal as Record<string, unknown>)["markdownDescription"] = doc[lang];
        }
      }
    }

    const walk = (node: unknown) => {
      if (!node || typeof node !== "object") return;
      if (Array.isArray(node)) {
        for (const item of node) walk(item);
        return;
      }
      const obj = node as Record<string, unknown>;
      const props = obj["properties"];
      if (props && typeof props === "object" && !Array.isArray(props)) {
        for (const [key, propVal] of Object.entries(props as Record<string, unknown>)) {
          if (propVal && typeof propVal === "object" && !Array.isArray(propVal)) {
            const pObj = propVal as Record<string, unknown>;
            const doc = COMMON_PROPERTY_DOCS[key];
            if (doc && !pObj["markdownDescription"]) {
              pObj["markdownDescription"] = doc[lang];
            }
          }
          walk(propVal);
        }
      }
      for (const branchKey of ["$defs", "definitions"]) {
        const defs = obj[branchKey];
        if (defs && typeof defs === "object" && !Array.isArray(defs)) {
          for (const defVal of Object.values(defs as Record<string, unknown>)) {
            walk(defVal);
          }
        }
      }
      for (const listKey of ["oneOf", "anyOf", "allOf"]) {
        const arr = obj[listKey];
        if (Array.isArray(arr)) {
          for (const item of arr) walk(item);
        }
      }
      if (obj["items"]) {
        walk(obj["items"]);
      }
    };

    walk(schema);
  }
}
