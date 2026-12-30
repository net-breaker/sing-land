export interface SingboxSnippet {
  id: string;
  labelEn: string;
  labelZh: string;
  hintEn: string;
  hintZh: string;
  body: string;
}

export const SINGBOX_SNIPPETS: readonly SingboxSnippet[] = [
  {
    id: "tailscale-endpoint",
    labelEn: "Tailscale / Headscale Endpoint",
    labelZh: "Tailscale / Headscale 组网端点",
    hintEn: "Insert inside endpoints[]",
    hintZh: "插入到 endpoints[] 中",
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
    labelEn: "WireGuard Endpoint",
    labelZh: "WireGuard 组网端点",
    hintEn: "Insert inside endpoints[]",
    hintZh: "插入到 endpoints[] 中",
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
    labelEn: "Remote .srs Rule-Set",
    labelZh: "远程 .srs 规则集",
    hintEn: "Insert inside route.rule_set[]",
    hintZh: "插入到 route.rule_set[] 中",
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
    labelEn: "Sniff & Hijack-DNS Actions",
    labelZh: "嗅探与 DNS 劫持规则动作",
    hintEn: "Insert at top of route.rules[]",
    hintZh: "插入到 route.rules[] 顶部",
    body: `${JSON.stringify({ action: "sniff" }, null, 2)},\n${JSON.stringify(
      { protocol: "dns", action: "hijack-dns" },
      null,
      2
    )}`
  },
  {
    id: "doh-dns-server",
    labelEn: "DoH DNS Server (1.12+)",
    labelZh: "DoH DNS 服务器（1.12+ 新格式）",
    hintEn: "Insert inside dns.servers[]",
    hintZh: "插入到 dns.servers[] 中",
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
    labelEn: "Selector Policy Group",
    labelZh: "Selector 手动策略组",
    hintEn: "Insert inside outbounds[]",
    hintZh: "插入到 outbounds[] 中",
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
