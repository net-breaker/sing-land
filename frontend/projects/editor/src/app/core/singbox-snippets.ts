import { Locale } from "./i18n.service";

export interface SingboxSnippet {
  id: string;
  label: Record<Locale, string>;
  hint: Record<Locale, string>;
  body: string;
}

export const SINGBOX_SNIPPETS: readonly SingboxSnippet[] = [
  {
    id: "tailscale-endpoint",
    label: {
      en: "Tailscale / Headscale Endpoint",
      "zh-CN": "Tailscale / Headscale 组网端点",
      "zh-TW": "Tailscale / Headscale 組網端點",
      hi: "Tailscale / Headscale एंडपॉइंट",
      es: "Endpoint de Tailscale / Headscale",
      ar: "نقطة نهاية Tailscale / Headscale"
    },
    hint: {
      en: "Insert inside endpoints[]",
      "zh-CN": "插入到 endpoints[] 中",
      "zh-TW": "插入至 endpoints[] 中",
      hi: "endpoints[] के अंदर डालें",
      es: "Insertar dentro de endpoints[]",
      ar: "إدراج داخل endpoints[]"
    },
    body: JSON.stringify(
      {
        type: "tailscale",
        tag: "ts-ep",
        state_directory: "tailscale",
        control_url: "https://controlplane.tailscale.com",
        hostname: "singland-node",
        accept_routes: true
      },
      null,
      2
    )
  },
  {
    id: "wireguard-endpoint",
    label: {
      en: "WireGuard Endpoint",
      "zh-CN": "WireGuard 组网端点",
      "zh-TW": "WireGuard 組網端點",
      hi: "WireGuard एंडपॉइंट",
      es: "Endpoint de WireGuard",
      ar: "نقطة نهاية WireGuard"
    },
    hint: {
      en: "Insert inside endpoints[]",
      "zh-CN": "插入到 endpoints[] 中",
      "zh-TW": "插入至 endpoints[] 中",
      hi: "endpoints[] के अंदर डालें",
      es: "Insertar dentro de endpoints[]",
      ar: "إدراج داخل endpoints[]"
    },
    body: JSON.stringify(
      {
        type: "wireguard",
        tag: "wg-ep",
        mtu: 1408,
        address: ["10.0.0.2/32"],
        private_key: "REPLACE_WITH_PRIVATE_KEY",
        peers: [
          {
            address: "203.0.113.1",
            port: 51820,
            public_key: "REPLACE_WITH_PEER_PUBLIC_KEY",
            allowed_ips: ["0.0.0.0/0", "::/0"],
            persistent_keepalive_interval: 25
          }
        ]
      },
      null,
      2
    )
  },
  {
    id: "remote-rule-set",
    label: {
      en: "Remote .srs Rule-Set",
      "zh-CN": "远程 .srs 规则集",
      "zh-TW": "遠端 .srs 規則集",
      hi: "रिमोट .srs रूल-सेट",
      es: "Conjunto de reglas .srs remoto",
      ar: "مجموعة قواعد .srs عن بُعد"
    },
    hint: {
      en: "Insert inside route.rule_set[]",
      "zh-CN": "插入到 route.rule_set[] 中",
      "zh-TW": "插入至 route.rule_set[] 中",
      hi: "route.rule_set[] के अंदर डालें",
      es: "Insertar dentro de route.rule_set[]",
      ar: "إدراج داخل route.rule_set[]"
    },
    body: JSON.stringify(
      {
        type: "remote",
        tag: "geoip-cn",
        format: "binary",
        url: "https://raw.githubusercontent.com/SagerNet/sing-geoip/rule-set/geoip-cn.srs",
        download_detour: "direct"
      },
      null,
      2
    )
  },
  {
    id: "rule-actions-infra",
    label: {
      en: "Sniff & Hijack-DNS Actions",
      "zh-CN": "嗅探与 DNS 劫持规则动作",
      "zh-TW": "嗅探與 DNS 劫持規則動作",
      hi: "Sniff और Hijack-DNS क्रियाएँ",
      es: "Acciones Sniff y Hijack-DNS",
      ar: "إجراءات Sniff وHijack-DNS"
    },
    hint: {
      en: "Insert at top of route.rules[]",
      "zh-CN": "插入到 route.rules[] 顶部",
      "zh-TW": "插入至 route.rules[] 頂部",
      hi: "route.rules[] के शीर्ष पर डालें",
      es: "Insertar al inicio de route.rules[]",
      ar: "إدراج في أعلى route.rules[]"
    },
    body: `${JSON.stringify({ action: "sniff" }, null, 2)},\n${JSON.stringify(
      { protocol: "dns", action: "hijack-dns" },
      null,
      2
    )}`
  },
  {
    id: "doh-dns-server",
    label: {
      en: "DoH DNS Server (1.12+)",
      "zh-CN": "DoH DNS 服务器（1.12+ 新格式）",
      "zh-TW": "DoH DNS 伺服器（1.12+ 新格式）",
      hi: "DoH DNS सर्वर (1.12+)",
      es: "Servidor DNS DoH (1.12+)",
      ar: "خادم DoH DNS (+1.12)"
    },
    hint: {
      en: "Insert inside dns.servers[]",
      "zh-CN": "插入到 dns.servers[] 中",
      "zh-TW": "插入至 dns.servers[] 中",
      hi: "dns.servers[] के अंदर डालें",
      es: "Insertar dentro de dns.servers[]",
      ar: "إدراج داخل dns.servers[]"
    },
    body: JSON.stringify(
      {
        type: "https",
        tag: "dns-remote",
        server: "1.1.1.1",
        path: "/dns-query"
      },
      null,
      2
    )
  },
  {
    id: "selector-outbound",
    label: {
      en: "Selector Policy Group",
      "zh-CN": "Selector 手动策略组",
      "zh-TW": "Selector 手動策略組",
      hi: "Selector पॉलिसी समूह",
      es: "Grupo de políticas Selector",
      ar: "مجموعة سياسات Selector"
    },
    hint: {
      en: "Insert inside outbounds[]",
      "zh-CN": "插入到 outbounds[] 中",
      "zh-TW": "插入至 outbounds[] 中",
      hi: "outbounds[] के अंदर डालें",
      es: "Insertar dentro de outbounds[]",
      ar: "إدراج داخل outbounds[]"
    },
    body: JSON.stringify(
      {
        type: "selector",
        tag: "Proxy",
        outbounds: ["auto", "direct"],
        default: "auto"
      },
      null,
      2
    )
  }
];
