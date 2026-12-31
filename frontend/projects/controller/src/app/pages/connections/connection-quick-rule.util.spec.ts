import { ConnectionRecord } from "src/app/core/service/connections.service";
import { CustomRule, ProfileRulesOverviewDto } from "src/app/core/service/rules.service";
import {
  extractConnectionHost,
  extractConnectionQuickTargets,
  extractRootDomain,
  findMatchingQuickRule,
  isIpLiteral,
  normalizeIpToCidr,
  resolveQuickRuleOutbounds
} from "./connection-quick-rule.util";

function makeConnection(overrides?: Partial<ConnectionRecord>): ConnectionRecord {
  return {
    id: "conn-1",
    metadata: {
      network: "tcp",
      type: "tun",
      sourceIP: "172.19.0.1",
      sourcePort: "50000",
      destinationIP: "140.82.121.4",
      destinationPort: "443",
      host: "api.github.com",
      dnsMode: "normal",
      processPath: "C:\\Program Files\\Google\\Chrome\\chrome.exe",
      specialProxy: ""
    },
    upload: 1024,
    download: 4096,
    uploadSpeed: 0,
    downloadSpeed: 0,
    start: "2026-12-31T00:00:00Z",
    startMs: 1700000000000,
    chains: ["HK-01", "Proxy"],
    displayChains: ["Proxy", "HK-01"],
    chainText: "Proxy → HK-01",
    rule: "geosite=github",
    rulePayload: "github",
    ruleText: "geosite=github",
    hostDisplay: "api.github.com:443",
    destinationDisplay: "140.82.121.4:443",
    sourceDisplay: "172.19.0.1:50000",
    processName: "chrome.exe",
    network: "TCP",
    inboundType: "tun",
    active: true,
    ...overrides
  };
}

describe("connection-quick-rule.util", () => {
  describe("IP and CIDR helpers", () => {
    it("detects IPv4 and IPv6 literals", () => {
      expect(isIpLiteral("1.1.1.1")).toBe(true);
      expect(isIpLiteral("2606:4700:4700::1111")).toBe(true);
      expect(isIpLiteral("[2606:4700:4700::1111]")).toBe(true);
      expect(isIpLiteral("github.com")).toBe(false);
      expect(isIpLiteral("999.1.1.1")).toBe(false);
    });

    it("normalizes bare IPs and CIDRs", () => {
      expect(normalizeIpToCidr("140.82.121.4")).toBe("140.82.121.4/32");
      expect(normalizeIpToCidr("10.0.0.0/8")).toBe("10.0.0.0/8");
      expect(normalizeIpToCidr("[2001:DB8::1]")).toBe("2001:db8::1/128");
      expect(normalizeIpToCidr("2001:db8::/32")).toBe("2001:db8::/32");
      expect(normalizeIpToCidr("github.com")).toBeNull();
    });
  });

  describe("extractRootDomain", () => {
    it("extracts registrable root domain for subdomains", () => {
      expect(extractRootDomain("api.github.com")).toBe("github.com");
      expect(extractRootDomain("rr1---sn-abc.googlevideo.com.")).toBe("googlevideo.com");
      expect(extractRootDomain("github.com")).toBeNull();
      expect(extractRootDomain("localhost")).toBeNull();
      expect(extractRootDomain("1.1.1.1")).toBeNull();
    });

    it("respects common multi-part public suffixes", () => {
      expect(extractRootDomain("cdn.bbc.co.uk")).toBe("bbc.co.uk");
      expect(extractRootDomain("bbc.co.uk")).toBeNull();
      expect(extractRootDomain("img.static.example.com.cn")).toBe("example.com.cn");
      expect(extractRootDomain("example.com.cn")).toBeNull();
    });
  });

  describe("extractConnectionQuickTargets", () => {
    it("builds domain suffix, exact domain, root domain, and process options", () => {
      const conn = makeConnection();
      const targets = extractConnectionQuickTargets(conn);

      expect(targets.hostValue).toBe("api.github.com");
      expect(targets.isIp).toBe(false);
      expect(targets.defaultHostTarget).toEqual({
        scope: "domain_suffix",
        ruleType: "domain_suffix",
        value: "api.github.com",
        kind: "domain"
      });
      expect(targets.domainOptions.map((o) => [o.scope, o.ruleType, o.value])).toEqual([
        ["domain_suffix", "domain_suffix", "api.github.com"],
        ["domain", "domain", "api.github.com"],
        ["root_domain_suffix", "domain_suffix", "github.com"]
      ]);
      expect(targets.ipTarget).toBeNull();
      expect(targets.processOptions.map((o) => [o.scope, o.ruleType, o.value])).toEqual([
        ["process_name", "process_name", "chrome.exe"],
        ["process_path", "process_path", "C:\\Program Files\\Google\\Chrome\\chrome.exe"]
      ]);
    });

    it("falls back to destination IP when host is empty or an IP literal", () => {
      const conn = makeConnection({
        metadata: {
          ...makeConnection().metadata,
          host: "",
          destinationIP: "8.8.8.8",
          processPath: ""
        },
        processName: ""
      });

      expect(extractConnectionHost(conn)).toEqual({ value: "8.8.8.8", isIp: true });
      const targets = extractConnectionQuickTargets(conn);
      expect(targets.isIp).toBe(true);
      expect(targets.domainOptions).toEqual([]);
      expect(targets.defaultHostTarget).toEqual({
        ruleType: "ip_cidr",
        value: "8.8.8.8/32",
        kind: "ip"
      });
      expect(targets.defaultProcessTarget).toBeNull();
    });
  });

  describe("resolveQuickRuleOutbounds", () => {
    it("prefers route.final when it is a proxy outbound", () => {
      const overview: ProfileRulesOverviewDto = {
        finalOutbound: "🚀 节点选择",
        profileRulesCount: 10,
        ruleSets: [],
        outbounds: [
          { tag: "direct", outboundType: "direct" },
          { tag: "block", outboundType: "block" },
          { tag: "Auto", outboundType: "urltest" },
          { tag: "🚀 节点选择", outboundType: "selector" },
          { tag: "HK-01", outboundType: "vless" }
        ]
      };

      const resolved = resolveQuickRuleOutbounds(overview);
      expect(resolved.directOutbound).toBe("direct");
      expect(resolved.defaultProxyOutbound).toBe("🚀 节点选择");
      expect(resolved.proxyOutbounds.map((o) => o.tag)).toEqual([
        "Auto",
        "🚀 节点选择",
        "HK-01"
      ]);
    });

    it("falls back to selector / urltest when route.final is direct", () => {
      const overview: ProfileRulesOverviewDto = {
        finalOutbound: "DIRECT",
        profileRulesCount: 5,
        ruleSets: [],
        outbounds: [
          { tag: "DIRECT", outboundType: "direct" },
          { tag: "GLOBAL", outboundType: "selector" },
          { tag: "Proxy", outboundType: "selector" },
          { tag: "US-01", outboundType: "trojan" }
        ]
      };

      const resolved = resolveQuickRuleOutbounds(overview);
      expect(resolved.directOutbound).toBe("DIRECT");
      expect(resolved.defaultProxyOutbound).toBe("Proxy");
    });

    it("returns null defaultProxyOutbound for direct-only profiles", () => {
      const overview: ProfileRulesOverviewDto = {
        finalOutbound: "direct",
        profileRulesCount: 1,
        ruleSets: [],
        outbounds: [{ tag: "direct", outboundType: "direct" }]
      };
      const resolved = resolveQuickRuleOutbounds(overview);
      expect(resolved.directOutbound).toBe("direct");
      expect(resolved.defaultProxyOutbound).toBeNull();
      expect(resolved.proxyOutbounds).toEqual([]);
    });
  });

  describe("findMatchingQuickRule", () => {
    const rules: CustomRule[] = [
      {
        id: "r1",
        enabled: false,
        ruleType: "domain_suffix",
        value: "github.com",
        action: "reject",
        outbound: "",
        invert: false,
        remark: ""
      },
      {
        id: "r2",
        enabled: true,
        ruleType: "domain_suffix",
        value: "GitHub.com",
        action: "route",
        outbound: "direct",
        invert: false,
        remark: ""
      },
      {
        id: "r3",
        enabled: true,
        ruleType: "process_name",
        value: "chrome.exe",
        action: "route",
        outbound: "Proxy",
        invert: false,
        remark: ""
      },
      {
        id: "r4",
        enabled: true,
        ruleType: "ip_cidr",
        value: "1.1.1.1",
        action: "reject",
        outbound: "",
        invert: false,
        remark: ""
      }
    ];

    it("matches enabled single-value rules case-insensitively and classifies presets", () => {
      expect(findMatchingQuickRule(rules, "domain_suffix", "github.com")?.preset).toBe("direct");
      expect(findMatchingQuickRule(rules, "process_name", "CHROME.EXE")?.preset).toBe("proxy");
      expect(findMatchingQuickRule(rules, "ip_cidr", "1.1.1.1/32")?.preset).toBe("reject");
      expect(findMatchingQuickRule(rules, "domain", "github.com")).toBeNull();
    });
  });
});
