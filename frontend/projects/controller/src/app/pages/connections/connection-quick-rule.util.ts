import type { ConnectionRecord } from "src/app/core/service/connections.service";
import type {
  CustomRule,
  CustomRuleType,
  OutboundSummaryDto,
  ProfileRulesOverviewDto
} from "src/app/core/service/rules.service";

export type QuickRulePreset = "direct" | "proxy" | "reject";
export type QuickRuleTargetKind = "domain" | "ip" | "process";
export type QuickDomainScope = "domain_suffix" | "domain" | "root_domain_suffix";
export type QuickProcessScope = "process_name" | "process_path";

export interface QuickRuleTarget {
  ruleType: CustomRuleType;
  value: string;
  kind: QuickRuleTargetKind;
}

export interface QuickDomainOption extends QuickRuleTarget {
  scope: QuickDomainScope;
  kind: "domain";
}

export interface QuickProcessOption extends QuickRuleTarget {
  scope: QuickProcessScope;
  kind: "process";
}

export interface ConnectionQuickTargets {
  hostValue: string | null;
  isIp: boolean;
  defaultHostTarget: QuickRuleTarget | null;
  domainOptions: QuickDomainOption[];
  ipTarget: QuickRuleTarget | null;
  defaultProcessTarget: QuickRuleTarget | null;
  processOptions: QuickProcessOption[];
}

export interface QuickRuleOutbounds {
  directOutbound: string;
  defaultProxyOutbound: string | null;
  proxyOutbounds: OutboundSummaryDto[];
}

export interface QuickRuleMatch {
  rule: CustomRule;
  preset: QuickRulePreset;
  outbound: string;
}

const NON_PROXY_OUTBOUND_TYPES = new Set(["direct", "block", "reject", "dns"]);
const NON_PROXY_OUTBOUND_TAGS = new Set(["direct", "block", "reject", "global"]);
const PREFERRED_PROXY_NAME_RE = /proxy|select|节点|代理|auto/i;

const MULTI_PART_PUBLIC_SUFFIXES = new Set([
  "co.uk",
  "org.uk",
  "ac.uk",
  "gov.uk",
  "net.uk",
  "com.cn",
  "net.cn",
  "org.cn",
  "gov.cn",
  "edu.cn",
  "ac.cn",
  "com.hk",
  "org.hk",
  "net.hk",
  "gov.hk",
  "edu.hk",
  "com.tw",
  "org.tw",
  "net.tw",
  "gov.tw",
  "edu.tw",
  "co.jp",
  "ne.jp",
  "or.jp",
  "ac.jp",
  "go.jp",
  "com.au",
  "net.au",
  "org.au",
  "edu.au",
  "gov.au",
  "com.sg",
  "org.sg",
  "net.sg",
  "co.kr",
  "or.kr",
  "ne.kr",
  "com.br",
  "net.br",
  "org.br",
  "com.mx",
  "co.in",
  "net.in",
  "org.in",
  "co.nz",
  "co.za",
  "com.my",
  "com.tr",
  "com.vn",
  "com.ua",
  "com.ar",
  "com.ph",
  "com.co",
  "com.pe",
  "com.sa",
  "co.id",
  "co.th",
  "co.il"
]);

export function stripIpBrackets(raw: string): string {
  const trimmed = raw.trim();
  if (trimmed.startsWith("[") && trimmed.endsWith("]")) {
    return trimmed.slice(1, -1).trim();
  }
  return trimmed;
}

export function isValidIpv4(ip: string): boolean {
  const parts = ip.split(".");
  if (parts.length !== 4) return false;
  return parts.every((part) => {
    if (!/^\d{1,3}$/.test(part)) return false;
    if (part.length > 1 && part.startsWith("0")) return false;
    const num = Number(part);
    return num >= 0 && num <= 255;
  });
}

export function isValidIpv6(ip: string): boolean {
  if (!ip.includes(":") || ip.includes(":::") || /\s/.test(ip)) return false;
  const zoneIdx = ip.indexOf("%");
  const clean = zoneIdx >= 0 ? ip.slice(0, zoneIdx) : ip;
  const halves = clean.split("::");
  if (halves.length > 2) return false;
  const groups = halves.flatMap((half) => (half === "" ? [] : half.split(":")));
  if (halves.length === 1 && groups.length !== 8) return false;
  if (halves.length === 2 && groups.length >= 8) return false;
  return groups.every((group) => /^[0-9a-fA-F]{1,4}$/.test(group));
}

export function isIpLiteral(raw: string): boolean {
  const stripped = stripIpBrackets(raw);
  if (!stripped) return false;
  return isValidIpv4(stripped) || isValidIpv6(stripped);
}

export function normalizeIpToCidr(raw: string): string | null {
  const trimmed = stripIpBrackets(raw);
  if (!trimmed || /\s/.test(trimmed)) return null;

  const slashIdx = trimmed.indexOf("/");
  if (slashIdx >= 0) {
    const ip = stripIpBrackets(trimmed.slice(0, slashIdx));
    const prefixStr = trimmed.slice(slashIdx + 1);
    if (!/^\d{1,3}$/.test(prefixStr)) return null;
    const prefix = Number(prefixStr);
    if (isValidIpv4(ip) && prefix >= 0 && prefix <= 32) {
      return `${ip}/${prefix}`;
    }
    if (isValidIpv6(ip) && prefix >= 0 && prefix <= 128) {
      return `${ip.toLowerCase()}/${prefix}`;
    }
    return null;
  }

  if (isValidIpv4(trimmed)) {
    return `${trimmed}/32`;
  }
  if (isValidIpv6(trimmed)) {
    const zoneIdx = trimmed.indexOf("%");
    const clean = zoneIdx >= 0 ? trimmed.slice(0, zoneIdx) : trimmed;
    return `${clean.toLowerCase()}/128`;
  }
  return null;
}

export function normalizeDomainHost(raw: string): string {
  return raw.trim().replace(/\.+$/, "").toLowerCase();
}

/**
 * Extracts a registrable root domain (e.g. `api.github.com` -> `github.com`,
 * `cdn.example.co.uk` -> `example.co.uk`). Returns null when the host is already
 * a root domain, an IP literal, or lacks enough labels.
 */
export function extractRootDomain(rawHost: string): string | null {
  const host = normalizeDomainHost(rawHost);
  if (!host || isIpLiteral(host)) return null;

  const labels = host.split(".").filter(Boolean);
  if (labels.length < 3) return null;

  const lastTwo = `${labels[labels.length - 2]}.${labels[labels.length - 1]}`;
  if (MULTI_PART_PUBLIC_SUFFIXES.has(lastTwo)) {
    if (labels.length <= 3) return null;
    const root = labels.slice(-3).join(".");
    return root !== host ? root : null;
  }

  const root = labels.slice(-2).join(".");
  return root !== host ? root : null;
}

export function extractConnectionHost(
  conn: ConnectionRecord
): { value: string; isIp: boolean } | null {
  const rawHost = (conn.metadata.host ?? "").trim();
  if (rawHost) {
    if (isIpLiteral(rawHost)) {
      return { value: stripIpBrackets(rawHost).toLowerCase(), isIp: true };
    }
    const domain = normalizeDomainHost(rawHost);
    if (domain) {
      return { value: domain, isIp: false };
    }
  }

  const destIp = stripIpBrackets(conn.metadata.destinationIP ?? "");
  if (destIp) {
    return { value: destIp.toLowerCase(), isIp: true };
  }

  return null;
}

export function extractConnectionQuickTargets(conn: ConnectionRecord): ConnectionQuickTargets {
  const hostInfo = extractConnectionHost(conn);
  const domainOptions: QuickDomainOption[] = [];
  let ipTarget: QuickRuleTarget | null = null;
  let defaultHostTarget: QuickRuleTarget | null = null;

  if (hostInfo) {
    if (hostInfo.isIp) {
      const cidr = normalizeIpToCidr(hostInfo.value);
      if (cidr) {
        ipTarget = { ruleType: "ip_cidr", value: cidr, kind: "ip" };
        defaultHostTarget = ipTarget;
      }
    } else {
      const suffixOption: QuickDomainOption = {
        scope: "domain_suffix",
        ruleType: "domain_suffix",
        value: hostInfo.value,
        kind: "domain"
      };
      const exactOption: QuickDomainOption = {
        scope: "domain",
        ruleType: "domain",
        value: hostInfo.value,
        kind: "domain"
      };
      domainOptions.push(suffixOption, exactOption);

      const rootDomain = extractRootDomain(hostInfo.value);
      if (rootDomain) {
        domainOptions.push({
          scope: "root_domain_suffix",
          ruleType: "domain_suffix",
          value: rootDomain,
          kind: "domain"
        });
      }

      defaultHostTarget = suffixOption;
    }
  }

  const processOptions: QuickProcessOption[] = [];
  const processName = (conn.processName ?? "").trim();
  const processPath = (conn.metadata.processPath ?? "").trim();

  if (processName) {
    processOptions.push({
      scope: "process_name",
      ruleType: "process_name",
      value: processName,
      kind: "process"
    });
  }
  if (processPath && processPath !== processName) {
    processOptions.push({
      scope: "process_path",
      ruleType: "process_path",
      value: processPath,
      kind: "process"
    });
  }

  return {
    hostValue: hostInfo?.value ?? null,
    isIp: hostInfo?.isIp ?? false,
    defaultHostTarget,
    domainOptions,
    ipTarget,
    defaultProcessTarget: processOptions[0] ?? null,
    processOptions
  };
}

export function resolveQuickRuleOutbounds(
  overview: ProfileRulesOverviewDto | null
): QuickRuleOutbounds {
  const outbounds = overview?.outbounds ?? [];

  const directCandidate = outbounds.find(
    (ob) =>
      ob.outboundType.trim().toLowerCase() === "direct" ||
      ob.tag.trim().toLowerCase() === "direct"
  );
  const directOutbound = directCandidate?.tag.trim() || "direct";

  const proxyOutbounds = outbounds.filter((ob) => {
    const tag = ob.tag.trim();
    const typeLower = ob.outboundType.trim().toLowerCase();
    const tagLower = tag.toLowerCase();
    if (!tag) return false;
    if (NON_PROXY_OUTBOUND_TYPES.has(typeLower)) return false;
    if (NON_PROXY_OUTBOUND_TAGS.has(tagLower)) return false;
    return true;
  });

  let defaultProxyOutbound: string | null = null;
  const finalTag = (overview?.finalOutbound ?? "").trim();
  if (finalTag) {
    const finalMatch =
      proxyOutbounds.find((ob) => ob.tag === finalTag) ??
      proxyOutbounds.find((ob) => ob.tag.toLowerCase() === finalTag.toLowerCase());
    if (finalMatch) {
      defaultProxyOutbound = finalMatch.tag;
    }
  }

  if (!defaultProxyOutbound) {
    const selectors = proxyOutbounds.filter(
      (ob) => ob.outboundType.trim().toLowerCase() === "selector"
    );
    const preferredSelector = selectors.find((ob) => PREFERRED_PROXY_NAME_RE.test(ob.tag));
    if (preferredSelector) {
      defaultProxyOutbound = preferredSelector.tag;
    } else if (selectors.length > 0) {
      defaultProxyOutbound = selectors[0].tag;
    }
  }

  if (!defaultProxyOutbound) {
    const urltest = proxyOutbounds.find(
      (ob) => ob.outboundType.trim().toLowerCase() === "urltest"
    );
    if (urltest) {
      defaultProxyOutbound = urltest.tag;
    }
  }

  if (!defaultProxyOutbound && proxyOutbounds.length > 0) {
    defaultProxyOutbound = proxyOutbounds[0].tag;
  }

  return {
    directOutbound,
    defaultProxyOutbound,
    proxyOutbounds
  };
}

export function splitRuleValues(raw: string): string[] {
  return raw
    .split(/[,，\n\r]/)
    .map((item) => item.trim())
    .filter((item) => item.length > 0);
}

export function normalizeQuickRuleComparisonKey(
  ruleType: CustomRuleType,
  rawValue: string
): string {
  const trimmed = rawValue.trim();
  switch (ruleType) {
    case "domain":
    case "domain_suffix":
    case "domain_keyword":
      return normalizeDomainHost(trimmed);
    case "ip_cidr":
    case "source_ip_cidr":
      return (normalizeIpToCidr(trimmed) ?? trimmed).toLowerCase();
    case "process_name":
      return trimmed.toLowerCase();
    case "process_path":
      return trimmed.replace(/\\/g, "/").toLowerCase();
    default:
      return trimmed.toLowerCase();
  }
}

export function findMatchingSingleValueRuleIndex(
  rules: readonly CustomRule[],
  ruleType: CustomRuleType,
  value: string,
  options?: { enabledOnly?: boolean }
): number {
  const targetKey = normalizeQuickRuleComparisonKey(ruleType, value);
  if (!targetKey) return -1;

  for (let i = 0; i < rules.length; i++) {
    const rule = rules[i];
    if (options?.enabledOnly && !rule.enabled) continue;
    if (rule.invert || rule.ruleType !== ruleType) continue;
    const values = splitRuleValues(rule.value);
    if (values.length !== 1) continue;
    if (normalizeQuickRuleComparisonKey(ruleType, values[0]) === targetKey) {
      return i;
    }
  }
  return -1;
}

export function classifyQuickRulePreset(
  rule: CustomRule,
  directOutbound = "direct"
): QuickRulePreset {
  if (rule.action === "reject") {
    return "reject";
  }
  const outboundLower = rule.outbound.trim().toLowerCase();
  if (outboundLower === "direct" || outboundLower === directOutbound.trim().toLowerCase()) {
    return "direct";
  }
  return "proxy";
}

export function findMatchingQuickRule(
  rules: readonly CustomRule[],
  ruleType: CustomRuleType,
  value: string,
  directOutbound = "direct"
): QuickRuleMatch | null {
  const idx = findMatchingSingleValueRuleIndex(rules, ruleType, value, { enabledOnly: true });
  if (idx < 0) return null;
  const rule = rules[idx];
  return {
    rule,
    preset: classifyQuickRulePreset(rule, directOutbound),
    outbound: rule.outbound
  };
}
