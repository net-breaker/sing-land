import { Injectable, inject } from "@angular/core";
import * as monaco from "monaco-editor/editor/editor.api";
import { I18nService, Locale } from "./i18n.service";
import { JsonAstService, JsonNode, getProp, getStringProp } from "./json-ast.service";

export type MigrationCode =
  | "legacy-inbound-sniff"
  | "legacy-dns-outbound"
  | "legacy-block-outbound"
  | "legacy-wireguard-outbound"
  | "legacy-dns-server-address"
  | "missing-domain-resolver"
  | "legacy-geoip-geosite";

export interface MigrationIssue {
  id: string;
  code: MigrationCode;
  severity: "error" | "warning";
  range: monaco.IRange;
  message: string;
  fixTitle?: string;
  migrationUrl: string;
  autoFixable: boolean;
  applyFix?: (root: Record<string, unknown>) => boolean;
}

const LEGACY_INBOUND_FIELDS = [
  "sniff",
  "sniff_override_destination",
  "sniff_timeout",
  "domain_strategy"
];

function convertLegacyDnsServer(server: Record<string, unknown>): Record<string, unknown> | null {
  const rawAddr = typeof server["address"] === "string" ? server["address"].trim() : "";
  if (!rawAddr) return null;

  const base: Record<string, unknown> = {};
  if (typeof server["tag"] === "string" && server["tag"].trim()) {
    base["tag"] = server["tag"].trim();
  }
  if (typeof server["detour"] === "string" && server["detour"].trim()) {
    base["detour"] = server["detour"].trim();
  }

  const lower = rawAddr.toLowerCase();
  if (lower === "local") {
    return { ...base, type: "local" };
  }
  if (lower === "fakeip") {
    return { ...base, type: "fakeip" };
  }
  if (lower.startsWith("dhcp://")) {
    const iface = rawAddr.slice("dhcp://".length);
    return iface && iface !== "auto"
      ? { ...base, type: "dhcp", interface: iface }
      : { ...base, type: "dhcp" };
  }

  const parseHostPort = (urlStr: string, defaultPort: number): { host: string; port?: number; path?: string } | null => {
    try {
      const u = new URL(urlStr);
      const host = u.hostname.replace(/^\[|\]$/g, "");
      if (!host) return null;
      const port = u.port ? Number.parseInt(u.port, 10) : undefined;
      const path = u.pathname && u.pathname !== "/" ? u.pathname : undefined;
      return {
        host,
        port: port && port !== defaultPort ? port : undefined,
        path
      };
    } catch {
      return null;
    }
  };

  if (lower.startsWith("https://")) {
    const p = parseHostPort(rawAddr, 443);
    if (!p) return null;
    return {
      ...base,
      type: "https",
      server: p.host,
      ...(p.port ? { server_port: p.port } : {}),
      ...(p.path ? { path: p.path } : {})
    };
  }
  if (lower.startsWith("h3://")) {
    const p = parseHostPort(rawAddr.replace(/^h3:\/\//i, "https://"), 443);
    if (!p) return null;
    return {
      ...base,
      type: "h3",
      server: p.host,
      ...(p.port ? { server_port: p.port } : {}),
      ...(p.path ? { path: p.path } : {})
    };
  }
  if (lower.startsWith("tls://")) {
    const p = parseHostPort(rawAddr.replace(/^tls:\/\//i, "https://"), 853);
    if (!p) return null;
    return {
      ...base,
      type: "tls",
      server: p.host,
      ...(p.port ? { server_port: p.port } : {})
    };
  }
  if (lower.startsWith("quic://")) {
    const p = parseHostPort(rawAddr.replace(/^quic:\/\//i, "https://"), 853);
    if (!p) return null;
    return {
      ...base,
      type: "quic",
      server: p.host,
      ...(p.port ? { server_port: p.port } : {})
    };
  }
  if (lower.startsWith("tcp://")) {
    const p = parseHostPort(rawAddr.replace(/^tcp:\/\//i, "http://"), 53);
    if (!p) return null;
    return {
      ...base,
      type: "tcp",
      server: p.host,
      ...(p.port ? { server_port: p.port } : {})
    };
  }
  if (lower.startsWith("udp://")) {
    const p = parseHostPort(rawAddr.replace(/^udp:\/\//i, "http://"), 53);
    if (!p) return null;
    return {
      ...base,
      type: "udp",
      server: p.host,
      ...(p.port ? { server_port: p.port } : {})
    };
  }

  // Bare IPv4 / IPv6 or host:port -> UDP DNS server
  if (/^[0-9a-fA-F:.]+$/.test(rawAddr)) {
    return { ...base, type: "udp", server: rawAddr };
  }
  const hostPortMatch = /^([^:]+):(\d+)$/.exec(rawAddr);
  if (hostPortMatch) {
    const port = Number.parseInt(hostPortMatch[2], 10);
    return {
      ...base,
      type: "udp",
      server: hostPortMatch[1],
      ...(port !== 53 ? { server_port: port } : {})
    };
  }

  return null;
}

function ensureRouteRulesArray(root: Record<string, unknown>): Record<string, unknown>[] {
  if (!root["route"] || typeof root["route"] !== "object" || Array.isArray(root["route"])) {
    root["route"] = {};
  }
  const route = root["route"] as Record<string, unknown>;
  if (!Array.isArray(route["rules"])) {
    route["rules"] = [];
  }
  return route["rules"] as Record<string, unknown>[];
}

function rewriteRulesTargetingOutbound(
  rules: unknown[],
  targetTag: string,
  replacementAction: "hijack-dns" | "reject"
): void {
  for (const item of rules) {
    if (!item || typeof item !== "object" || Array.isArray(item)) continue;
    const rule = item as Record<string, unknown>;
    if (rule["outbound"] === targetTag) {
      delete rule["outbound"];
      rule["action"] = replacementAction;
    }
    if (Array.isArray(rule["rules"])) {
      rewriteRulesTargetingOutbound(rule["rules"], targetTag, replacementAction);
    }
  }
}

@Injectable({
  providedIn: "root"
})
export class SingboxMigrationService {
  private readonly astService = inject(JsonAstService);
  private readonly i18n = inject(I18nService);

  private latestIssues: MigrationIssue[] = [];
  private codeActionDisposable?: monaco.IDisposable;

  registerCodeActionProvider(): void {
    if (this.codeActionDisposable) return;
    this.codeActionDisposable = monaco.languages.registerCodeActionProvider("json", {
      provideCodeActions: (model, range) => {
        const actions: monaco.languages.CodeAction[] = [];
        for (const issue of this.latestIssues) {
          if (!issue.autoFixable || !issue.applyFix || !issue.fixTitle) continue;
          const overlaps =
            issue.range.startLineNumber <= range.endLineNumber &&
            issue.range.endLineNumber >= range.startLineNumber;
          if (!overlaps) continue;

          const transformed = this.computeFixedText(model.getValue(), [issue]);
          if (!transformed) continue;

          actions.push({
            title: issue.fixTitle,
            kind: "quickfix",
            isPreferred: true,
            edit: {
              edits: [
                {
                  resource: model.uri,
                  textEdit: {
                    range: model.getFullModelRange(),
                    text: transformed
                  },
                  versionId: model.getVersionId()
                }
              ]
            }
          });
        }
        return {
          actions,
          dispose: () => {}
        };
      }
    });
  }

  analyze(ast: JsonNode | null, model: monaco.editor.ITextModel): MigrationIssue[] {
    if (!ast || ast.type !== "object") {
      this.latestIssues = [];
      return [];
    }

    const locale = this.i18n.locale();
    const pick = (texts: Record<Locale, string>): string => texts[locale];
    const issues: MigrationIssue[] = [];
    let seq = 1;

    // 1. Legacy inbound fields (sniff, sniff_override_destination, domain_strategy)
    const inbounds = getProp(ast, "inbounds")?.value;
    if (inbounds?.type === "array" && inbounds.items) {
      inbounds.items.forEach((inbound, idx) => {
        if (inbound.type !== "object" || !inbound.properties) return;
        const foundProps = inbound.properties.filter((p) =>
          LEGACY_INBOUND_FIELDS.includes(p.key)
        );
        if (foundProps.length === 0) return;

        const firstProp = foundProps[0];
        const fieldNames = foundProps.map((p) => p.key).join(", ");
        const range = this.astService.offsetsToRange(model, firstProp.keyStart, firstProp.value.end);

        issues.push({
          id: `mig-${seq++}`,
          code: "legacy-inbound-sniff",
          severity: "error",
          range,
          message: pick({
            en: `Legacy inbound field(s) (${fieldNames}) in inbounds[${idx}] were removed in sing-box 1.13; migrate to route rule actions`,
            "zh-CN": `入站 inbounds[${idx}] 使用了 sing-box 1.13 已移除的旧字段（${fieldNames}），应迁移到 route.rules 动作`,
            "zh-TW": `入站 inbounds[${idx}] 使用了 sing-box 1.13 已移除的舊欄位（${fieldNames}），應遷移至 route.rules 動作`,
            hi: `inbounds[${idx}] में पुराने इनबाउंड फ़ील्ड (${fieldNames}) sing-box 1.13 में हटा दिए गए हैं; कृपया route.rules क्रियाओं में माइग्रेट करें`,
            es: `Los campos de entrada heredados (${fieldNames}) en inbounds[${idx}] se eliminaron en sing-box 1.13; migra a acciones de route.rules`,
            ar: `تمت إزالة حقول المدخل القديمة (${fieldNames}) في inbounds[${idx}] في sing-box 1.13؛ يرجى الترحيل إلى إجراءات route.rules`
          }),
          fixTitle: pick({
            en: `Migrate legacy inbound fields in inbounds[${idx}] to route sniff action`,
            "zh-CN": `迁移 inbounds[${idx}] 旧嗅探字段为 route.rules 的 sniff 动作`,
            "zh-TW": `遷移 inbounds[${idx}] 舊嗅探欄位為 route.rules 的 sniff 動作`,
            hi: `inbounds[${idx}] के पुराने स्निफ़ फ़ील्ड को route sniff क्रिया में माइग्रेट करें`,
            es: `Migrar los campos heredados de inbounds[${idx}] a la acción sniff de route.rules`,
            ar: `ترحيل حقول inbounds[${idx}] القديمة إلى إجراء sniff في route.rules`
          }),
          migrationUrl:
            "https://sing-box.sagernet.org/migration/#migrate-legacy-inbound-fields-to-rule-actions",
          autoFixable: true,
          applyFix: (root) => {
            if (!Array.isArray(root["inbounds"])) return false;
            const target = root["inbounds"][idx];
            if (!target || typeof target !== "object" || Array.isArray(target)) return false;
            const obj = target as Record<string, unknown>;
            const hadSniff = Boolean(obj["sniff"]);
            for (const f of LEGACY_INBOUND_FIELDS) {
              delete obj[f];
            }
            if (hadSniff) {
              const rules = ensureRouteRulesArray(root);
              const hasSniffAction = rules.some(
                (r) => r && typeof r === "object" && (r as Record<string, unknown>)["action"] === "sniff"
              );
              if (!hasSniffAction) {
                rules.unshift({ action: "sniff" });
              }
            }
            return true;
          }
        });
      });
    }

    // 2, 3, 4. Legacy outbounds: dns, block, wireguard
    const outbounds = getProp(ast, "outbounds")?.value;
    if (outbounds?.type === "array" && outbounds.items) {
      outbounds.items.forEach((ob, idx) => {
        if (ob.type !== "object") return;
        const obType = getStringProp(ob, "type");
        const obTag = getStringProp(ob, "tag") ?? "";
        const typeProp = getProp(ob, "type");
        const range = typeProp
          ? this.astService.offsetsToRange(model, typeProp.keyStart, typeProp.value.end)
          : this.astService.nodeHeadRange(model, ob);

        if (obType === "dns") {
          issues.push({
            id: `mig-${seq++}`,
            code: "legacy-dns-outbound",
            severity: "error",
            range,
            message: pick({
              en: `Legacy "dns" outbound was removed in sing-box 1.13; replace with "hijack-dns" route rule action`,
              "zh-CN": `旧版 "dns" 类型出站已在 sing-box 1.13 移除，应改用 route.rules 的 "hijack-dns" 动作`,
              "zh-TW": `舊版 "dns" 類型出站已在 sing-box 1.13 移除，應改用 route.rules 的 "hijack-dns" 動作`,
              hi: `पुराना "dns" आउटबाउंड sing-box 1.13 में हटा दिया गया है; इसे route.rules की "hijack-dns" क्रिया से बदलें`,
              es: `La salida heredada "dns" se eliminó en sing-box 1.13; sustitúyela por la acción "hijack-dns" en route.rules`,
              ar: `تمت إزالة مخرج "dns" القديم في sing-box 1.13؛ استبدله بإجراء "hijack-dns" في route.rules`
            }),
            fixTitle: pick({
              en: `Migrate "${obTag || "dns"}" outbound to hijack-dns route action`,
              "zh-CN": `将 "${obTag || "dns"}" 出站迁移为 hijack-dns 路由动作`,
              "zh-TW": `將 "${obTag || "dns"}" 出站遷移為 hijack-dns 路由動作`,
              hi: `"${obTag || "dns"}" आउटबाउंड को hijack-dns रूट क्रिया में माइग्रेट करें`,
              es: `Migrar la salida "${obTag || "dns"}" a la acción de ruta hijack-dns`,
              ar: `ترحيل مخرج "${obTag || "dns"}" إلى إجراء التوجيه hijack-dns`
            }),
            migrationUrl:
              "https://sing-box.sagernet.org/migration/#migrate-legacy-special-outbounds-to-rule-actions",
            autoFixable: true,
            applyFix: (root) => {
              if (!Array.isArray(root["outbounds"])) return false;
              const rules = ensureRouteRulesArray(root);
              if (obTag) {
                rewriteRulesTargetingOutbound(rules, obTag, "hijack-dns");
              }
              root["outbounds"] = (root["outbounds"] as unknown[]).filter(
                (item) =>
                  !(
                    item &&
                    typeof item === "object" &&
                    (item as Record<string, unknown>)["type"] === "dns" &&
                    ((item as Record<string, unknown>)["tag"] ?? "") === obTag
                  )
              );
              return true;
            }
          });
        } else if (obType === "block") {
          issues.push({
            id: `mig-${seq++}`,
            code: "legacy-block-outbound",
            severity: "error",
            range,
            message: pick({
              en: `Legacy "block" outbound was removed in sing-box 1.13; replace with "reject" route rule action`,
              "zh-CN": `旧版 "block" 类型出站已在 sing-box 1.13 移除，应改用 route.rules 的 "reject" 动作`,
              "zh-TW": `舊版 "block" 類型出站已在 sing-box 1.13 移除，應改用 route.rules 的 "reject" 動作`,
              hi: `पुराना "block" आउटबाउंड sing-box 1.13 में हटा दिया गया है; इसे route.rules की "reject" क्रिया से बदलें`,
              es: `La salida heredada "block" se eliminó en sing-box 1.13; sustitúyela por la acción "reject" en route.rules`,
              ar: `تمت إزالة مخرج "block" القديم في sing-box 1.13؛ استبدله بإجراء "reject" في route.rules`
            }),
            fixTitle: pick({
              en: `Migrate "${obTag || "block"}" outbound to reject route action`,
              "zh-CN": `将 "${obTag || "block"}" 出站迁移为 reject 路由动作`,
              "zh-TW": `將 "${obTag || "block"}" 出站遷移為 reject 路由動作`,
              hi: `"${obTag || "block"}" आउटबाउंड को reject रूट क्रिया में माइग्रेट करें`,
              es: `Migrar la salida "${obTag || "block"}" a la acción de ruta reject`,
              ar: `ترحيل مخرج "${obTag || "block"}" إلى إجراء التوجيه reject`
            }),
            migrationUrl:
              "https://sing-box.sagernet.org/migration/#migrate-legacy-special-outbounds-to-rule-actions",
            autoFixable: true,
            applyFix: (root) => {
              if (!Array.isArray(root["outbounds"])) return false;
              const rules = ensureRouteRulesArray(root);
              if (obTag) {
                rewriteRulesTargetingOutbound(rules, obTag, "reject");
              }
              root["outbounds"] = (root["outbounds"] as unknown[]).filter(
                (item) =>
                  !(
                    item &&
                    typeof item === "object" &&
                    (item as Record<string, unknown>)["type"] === "block" &&
                    ((item as Record<string, unknown>)["tag"] ?? "") === obTag
                  )
              );
              return true;
            }
          });
        } else if (obType === "wireguard") {
          issues.push({
            id: `mig-${seq++}`,
            code: "legacy-wireguard-outbound",
            severity: "error",
            range,
            message: pick({
              en: `Legacy WireGuard outbound was removed in sing-box 1.13; migrate to top-level "endpoints"`,
              "zh-CN": `旧版 WireGuard 出站已废弃并移除，请迁移至顶层 "endpoints"`,
              "zh-TW": `舊版 WireGuard 出站已棄用並移除，請遷移至頂層 "endpoints"`,
              hi: `पुराना WireGuard आउटबाउंड sing-box 1.13 में हटा दिया गया है; शीर्ष-स्तरीय "endpoints" में माइग्रेट करें`,
              es: `La salida heredada WireGuard se eliminó en sing-box 1.13; migra al nivel superior "endpoints"`,
              ar: `تمت إزالة مخرج WireGuard القديم في sing-box 1.13؛ يرجى الترحيل إلى المستوى الأعلى "endpoints"`
            }),
            fixTitle: pick({
              en: `Migrate WireGuard outbound "${obTag || `#${idx}`}" to endpoints[]`,
              "zh-CN": `将 WireGuard 出站 "${obTag || `#${idx}`}" 迁移至 endpoints[]`,
              "zh-TW": `將 WireGuard 出站 "${obTag || `#${idx}`}" 遷移至 endpoints[]`,
              hi: `WireGuard आउटबाउंड "${obTag || `#${idx}`}" को endpoints[] में माइग्रेट करें`,
              es: `Migrar la salida WireGuard "${obTag || `#${idx}`}" a endpoints[]`,
              ar: `ترحيل مخرج WireGuard "${obTag || `#${idx}`}" إلى endpoints[]`
            }),
            migrationUrl:
              "https://sing-box.sagernet.org/migration/#migrate-wireguard-outbound-to-endpoint",
            autoFixable: true,
            applyFix: (root) => {
              if (!Array.isArray(root["outbounds"])) return false;
              const arr = root["outbounds"] as Record<string, unknown>[];
              const matchIdx = arr.findIndex(
                (item) =>
                  item &&
                  typeof item === "object" &&
                  item["type"] === "wireguard" &&
                  (item["tag"] ?? "") === obTag
              );
              if (matchIdx === -1) return false;
              const legacy = arr[matchIdx];
              const address = Array.isArray(legacy["local_address"])
                ? legacy["local_address"]
                : typeof legacy["local_address"] === "string"
                  ? [legacy["local_address"]]
                  : [];

              const peer: Record<string, unknown> = {
                address: legacy["server"] ?? "",
                port: legacy["server_port"] ?? 51820,
                public_key: legacy["peer_public_key"] ?? "",
                allowed_ips: ["0.0.0.0/0", "::/0"]
              };
              if (legacy["pre_shared_key"]) peer["pre_shared_key"] = legacy["pre_shared_key"];
              if (legacy["reserved"]) peer["reserved"] = legacy["reserved"];

              const ep: Record<string, unknown> = {
                type: "wireguard",
                tag: legacy["tag"] ?? "wg-ep",
                address,
                private_key: legacy["private_key"] ?? "",
                peers: Array.isArray(legacy["peers"]) ? legacy["peers"] : [peer]
              };
              if (legacy["mtu"]) ep["mtu"] = legacy["mtu"];
              if (legacy["system_interface"]) ep["system"] = legacy["system_interface"];
              if (legacy["interface_name"]) ep["name"] = legacy["interface_name"];
              if (legacy["detour"]) ep["detour"] = legacy["detour"];

              if (!Array.isArray(root["endpoints"])) {
                root["endpoints"] = [];
              }
              (root["endpoints"] as unknown[]).push(ep);
              arr.splice(matchIdx, 1);
              return true;
            }
          });
        }
      });
    }

    // 5. Legacy DNS server format (`address` without `type`)
    const dns = getProp(ast, "dns")?.value;
    const dnsServers = getProp(dns, "servers")?.value;
    if (dnsServers?.type === "array" && dnsServers.items) {
      dnsServers.items.forEach((srv, idx) => {
        if (srv.type !== "object") return;
        const addrProp = getProp(srv, "address");
        const typeProp = getProp(srv, "type");
        if (!addrProp || typeProp) return;

        const addrVal = getStringProp(srv, "address") ?? "";
        const canConvert = convertLegacyDnsServer({ address: addrVal }) !== null;
        const range = this.astService.offsetsToRange(model, addrProp.keyStart, addrProp.value.end);

        issues.push({
          id: `mig-${seq++}`,
          code: "legacy-dns-server-address",
          severity: "error",
          range,
          message: pick({
            en: `Legacy DNS server format ("address": "${addrVal}") in dns.servers[${idx}] was removed in sing-box 1.14`,
            "zh-CN": `dns.servers[${idx}] 使用了 sing-box 1.14 已移除的旧版 address 格式（"${addrVal}"），需改为新版 type + server 格式`,
            "zh-TW": `dns.servers[${idx}] 使用了 sing-box 1.14 已移除的舊版 address 格式（"${addrVal}"），需改為新版 type + server 格式`,
            hi: `dns.servers[${idx}] में पुराना DNS सर्वर प्रारूप ("address": "${addrVal}") sing-box 1.14 में हटा दिया गया है; नए type + server प्रारूप का उपयोग करें`,
            es: `El formato heredado de servidor DNS ("address": "${addrVal}") en dns.servers[${idx}] se eliminó en sing-box 1.14`,
            ar: `تمت إزالة صيغة خادم DNS القديمة ("address": "${addrVal}") في dns.servers[${idx}] في sing-box 1.14`
          }),
          fixTitle: canConvert
            ? pick({
                en: `Migrate dns.servers[${idx}] to typed sing-box 1.12+ DNS format`,
                "zh-CN": `自动迁移 dns.servers[${idx}] 为 sing-box 1.12+ 类型化 DNS 格式`,
                "zh-TW": `自動遷移 dns.servers[${idx}] 為 sing-box 1.12+ 類型化 DNS 格式`,
                hi: `dns.servers[${idx}] को टाइप किए गए sing-box 1.12+ DNS प्रारूप में माइग्रेट करें`,
                es: `Migrar dns.servers[${idx}] al formato DNS tipado de sing-box 1.12+`,
                ar: `ترحيل dns.servers[${idx}] إلى صيغة DNS المصنّفة في sing-box 1.12+`
              })
            : undefined,
          migrationUrl:
            "https://sing-box.sagernet.org/migration/#migrate-to-new-dns-server-formats",
          autoFixable: canConvert,
          applyFix: canConvert
            ? (root) => {
                const dnsObj = root["dns"] as Record<string, unknown> | undefined;
                if (!dnsObj || !Array.isArray(dnsObj["servers"])) return false;
                const target = dnsObj["servers"][idx];
                if (!target || typeof target !== "object" || Array.isArray(target)) return false;
                const converted = convertLegacyDnsServer(target as Record<string, unknown>);
                if (!converted) return false;
                dnsObj["servers"][idx] = converted;
                return true;
              }
            : undefined
        });
      });
    }

    // 6. Missing route.default_domain_resolver when dns.servers is declared
    const route = getProp(ast, "route")?.value;
    const hasDefaultResolver = Boolean(getProp(route, "default_domain_resolver"));
    const hasDnsServers =
      dnsServers?.type === "array" && Array.isArray(dnsServers.items) && dnsServers.items.length > 0;
    if (hasDnsServers && !hasDefaultResolver) {
      const routeProp = getProp(ast, "route");
      const range = routeProp
        ? this.astService.offsetsToRange(model, routeProp.keyStart, routeProp.keyEnd)
        : this.astService.offsetsToRange(model, 0, Math.min(20, model.getValueLength()));

      issues.push({
        id: `mig-${seq++}`,
        code: "missing-domain-resolver",
        severity: "warning",
        range,
        message: pick({
          en: `Missing route.default_domain_resolver: sing-box 1.14 requires a default DNS resolver for dialing domain addresses`,
          "zh-CN": `未设置 route.default_domain_resolver：sing-box 1.14 要求为出站/端点域名拨号提供默认 DNS 解析器`,
          "zh-TW": `未設定 route.default_domain_resolver：sing-box 1.14 要求為出站/端點網域連線提供預設 DNS 解析器`,
          hi: `route.default_domain_resolver अनुपस्थित है: sing-box 1.14 में डोमेन पतों को डायल करने के लिए डिफ़ॉल्ट DNS रिज़ॉल्वर आवश्यक है`,
          es: `Falta route.default_domain_resolver: sing-box 1.14 requiere un resolutor DNS predeterminado para conectar por dominio`,
          ar: `حقل route.default_domain_resolver مفقود: يتطلب sing-box 1.14 محلّل DNS افتراضياً للاتصال بعناوين النطاقات`
        }),
        fixTitle: pick({
          en: `Add route.default_domain_resolver automatically`,
          "zh-CN": `自动补充 route.default_domain_resolver`,
          "zh-TW": `自動補充 route.default_domain_resolver`,
          hi: `route.default_domain_resolver स्वचालित रूप से जोड़ें`,
          es: `Añadir route.default_domain_resolver automáticamente`,
          ar: `إضافة route.default_domain_resolver تلقائياً`
        }),
        migrationUrl:
          "https://sing-box.sagernet.org/migration/#migrate-outbound-dns-rule-items-to-domain-resolver",
        autoFixable: true,
        applyFix: (root) => {
          if (!root["route"] || typeof root["route"] !== "object" || Array.isArray(root["route"])) {
            root["route"] = {};
          }
          const routeObj = root["route"] as Record<string, unknown>;
          if (routeObj["default_domain_resolver"]) return false;

          const dnsObj = root["dns"] as Record<string, unknown> | undefined;
          const servers = Array.isArray(dnsObj?.["servers"])
            ? (dnsObj!["servers"] as Record<string, unknown>[])
            : [];
          let candidateTag = "";
          for (const srv of servers) {
            if (!srv || typeof srv !== "object") continue;
            const t = String(srv["type"] ?? "");
            const tag = typeof srv["tag"] === "string" ? srv["tag"].trim() : "";
            if (tag && t !== "fakeip" && t !== "tailscale") {
              candidateTag = tag;
              if (t === "local") break;
            }
          }
          if (!candidateTag) {
            if (!root["dns"] || typeof root["dns"] !== "object" || Array.isArray(root["dns"])) {
              root["dns"] = { servers: [] };
            }
            const d = root["dns"] as Record<string, unknown>;
            if (!Array.isArray(d["servers"])) d["servers"] = [];
            candidateTag = "dns-local";
            (d["servers"] as unknown[]).push({ type: "local", tag: candidateTag });
          }
          routeObj["default_domain_resolver"] = candidateTag;
          return true;
        }
      });
    }

    // 7. Legacy geoip / geosite rule matchers
    const scanLegacyGeo = (rulesNode: JsonNode | undefined, prefix: string) => {
      if (!rulesNode || rulesNode.type !== "array" || !rulesNode.items) return;
      rulesNode.items.forEach((rule, idx) => {
        if (rule.type !== "object" || !rule.properties) return;
        for (const key of ["geoip", "geosite", "source_geoip"]) {
          const prop = getProp(rule, key);
          if (prop) {
            issues.push({
              id: `mig-${seq++}`,
              code: "legacy-geoip-geosite",
              severity: "error",
              range: this.astService.offsetsToRange(model, prop.keyStart, prop.value.end),
              message: pick({
                en: `Removed field "${key}" in ${prefix}[${idx}]; migrate to modular "rule_set" (.srs)`,
                "zh-CN": `${prefix}[${idx}] 使用了已移除的 "${key}" 字段，请改用 "rule_set"（.srs 规则集）`,
                "zh-TW": `${prefix}[${idx}] 使用了已移除的 "${key}" 欄位，請改用 "rule_set"（.srs 規則集）`,
                hi: `${prefix}[${idx}] में हटाया गया फ़ील्ड "${key}" प्रयुक्त है; मॉड्यूलर "rule_set" (.srs) में माइग्रेट करें`,
                es: `Campo eliminado "${key}" en ${prefix}[${idx}]; migra a "rule_set" modular (.srs)`,
                ar: `الحقل "${key}" في ${prefix}[${idx}] تمت إزالته؛ يرجى الترحيل إلى "rule_set" المعيارية (.srs)`
              }),
              migrationUrl: "https://sing-box.sagernet.org/migration/#migrate-geoip-to-rule-sets",
              autoFixable: false
            });
          }
        }
        scanLegacyGeo(getProp(rule, "rules")?.value, `${prefix}[${idx}].rules`);
      });
    };
    scanLegacyGeo(getProp(route, "rules")?.value, "route.rules");
    scanLegacyGeo(getProp(dns, "rules")?.value, "dns.rules");

    this.latestIssues = issues;
    return issues;
  }

  computeFixedText(rawText: string, targetIssues: MigrationIssue[]): string | null {
    const fixable = targetIssues.filter((i) => i.autoFixable && i.applyFix);
    if (fixable.length === 0) return null;

    let parsed: unknown;
    try {
      parsed = JSON.parse(rawText);
    } catch {
      return null;
    }
    if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) return null;

    const root = parsed as Record<string, unknown>;
    let changed = false;
    for (const issue of fixable) {
      if (issue.applyFix && issue.applyFix(root)) {
        changed = true;
      }
    }
    if (!changed) return null;
    return `${JSON.stringify(root, null, 2)}\n`;
  }

  applyAllSafeFixes(rawText: string): string | null {
    return this.computeFixedText(rawText, this.latestIssues);
  }

  dispose(): void {
    this.codeActionDisposable?.dispose();
    this.codeActionDisposable = undefined;
  }
}
