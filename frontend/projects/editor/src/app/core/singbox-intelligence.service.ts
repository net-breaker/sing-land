import { Injectable, inject } from "@angular/core";
import * as monaco from "monaco-editor/editor/editor.api";
import { I18nService, Locale } from "./i18n.service";
import {
  DocumentTagIndex,
  JsonAstService,
  JsonNode,
  TagRefKind,
  getProp,
  getStringProp
} from "./json-ast.service";

export interface TagReferenceDiagnostic {
  range: monaco.IRange;
  message: string;
  kind: TagRefKind;
  missingTag: string;
}

function resolveRefKindForContext(
  propertyKey: string,
  parentPath: Array<string | number>
): TagRefKind | null {
  const topSection = typeof parentPath[0] === "string" ? parentPath[0] : "";

  switch (propertyKey) {
    case "outbound":
    case "outbounds":
    case "detour":
    case "download_detour":
      return "outbound";
    case "default":
      return topSection === "outbounds" ? "outbound" : null;
    case "final":
      if (topSection === "dns") return "dns_server";
      if (topSection === "route") return "outbound";
      return null;
    case "server":
      return topSection === "dns" ? "dns_server" : null;
    case "default_domain_resolver":
    case "domain_resolver":
      return "dns_server";
    case "rule_set":
      return topSection === "route" || topSection === "dns" ? "rule_set" : null;
    case "inbound":
      return topSection === "route" || topSection === "dns" ? "inbound" : null;
    case "endpoint":
      return topSection === "dns" ? "endpoint" : null;
    case "certificate_provider":
      return "certificate_provider";
    case "network_namespace":
      return "network_namespace";
    case "http_client":
      return "http_client";
    default:
      return null;
  }
}

@Injectable({
  providedIn: "root"
})
export class SingboxIntelligenceService {
  private readonly astService = inject(JsonAstService);
  private readonly i18n = inject(I18nService);

  private disposables: monaco.IDisposable[] = [];
  private registered = false;

  registerProviders(): void {
    if (this.registered) return;
    this.registered = true;

    const completionDisposable = monaco.languages.registerCompletionItemProvider("json", {
      triggerCharacters: ['"', ",", "["],
      provideCompletionItems: (model, position) => {
        const text = model.getValue();
        const offset = model.getOffsetAt(position);
        const ast = this.astService.parse(text);
        const ctx = this.astService.findCursorStringContext(ast, text, offset);
        if (!ctx) return { suggestions: [] };

        const kind = resolveRefKindForContext(ctx.propertyKey, ctx.parentPath);
        if (!kind) return { suggestions: [] };

        const index = this.astService.extractTagIndex(ast, model);
        const candidates = index.byKind[kind];
        if (!candidates || candidates.length === 0) return { suggestions: [] };

        const range = this.astService.offsetsToRange(model, ctx.valueStart, ctx.valueEnd);
        const seen = new Set<string>();
        const suggestions: monaco.languages.CompletionItem[] = [];

        for (const item of candidates) {
          if (seen.has(item.tag)) continue;
          seen.add(item.tag);
          suggestions.push({
            label: item.tag,
            kind: monaco.languages.CompletionItemKind.Reference,
            detail: item.itemType ? `${item.itemType} (${item.section})` : item.section,
            documentation: `Tag declared in \`${item.section}\` (line ${item.range.startLineNumber})`,
            insertText: item.tag,
            sortText: `0_${item.tag}`,
            range
          });
        }

        return { suggestions };
      }
    });

    const definitionDisposable = monaco.languages.registerDefinitionProvider("json", {
      provideDefinition: (model, position) => {
        const text = model.getValue();
        const offset = model.getOffsetAt(position);
        const ast = this.astService.parse(text);
        if (!ast) return null;

        const ctx = this.astService.findCursorStringContext(ast, text, offset);
        if (!ctx || !ctx.currentValue) return null;

        const kind = resolveRefKindForContext(ctx.propertyKey, ctx.parentPath);
        if (!kind) return null;

        const index = this.astService.extractTagIndex(ast, model);
        const declared = index.byKindMap[kind].get(ctx.currentValue);
        if (!declared) return null;

        return {
          uri: model.uri,
          range: declared.range
        };
      }
    });

    this.disposables.push(completionDisposable, definitionDisposable);
  }

  analyzeTagReferences(
    ast: JsonNode | null,
    model: monaco.editor.ITextModel
  ): TagReferenceDiagnostic[] {
    if (!ast || ast.type !== "object") return [];
    const index = this.astService.extractTagIndex(ast, model);
    const diagnostics: TagReferenceDiagnostic[] = [];

    const checkRef = (valNode: JsonNode, kind: TagRefKind) => {
      if (valNode.type === "string") {
        const tag = String(valNode.value ?? "").trim();
        if (!tag) return;
        if (!this.hasTag(index, kind, tag)) {
          diagnostics.push({
            range: this.astService.offsetsToRange(model, valNode.start, valNode.end),
            kind,
            missingTag: tag,
            message: this.formatMissingTagMessage(kind, tag)
          });
        }
      } else if (valNode.type === "array" && valNode.items) {
        for (const item of valNode.items) {
          if (item.type === "string") {
            checkRef(item, kind);
          }
        }
      }
    };

    // 1. Outbounds: selector/urltest outbounds[], default, and detour
    const outbounds = getProp(ast, "outbounds")?.value;
    if (outbounds?.type === "array" && outbounds.items) {
      for (const ob of outbounds.items) {
        if (ob.type !== "object") continue;
        const subOutbounds = getProp(ob, "outbounds")?.value;
        if (subOutbounds) checkRef(subOutbounds, "outbound");
        const defProp = getProp(ob, "default")?.value;
        if (defProp) checkRef(defProp, "outbound");
        const detourProp = getProp(ob, "detour")?.value;
        if (detourProp) checkRef(detourProp, "outbound");
        const resolverProp = getProp(ob, "domain_resolver")?.value;
        if (resolverProp?.type === "string") checkRef(resolverProp, "dns_server");
      }
    }

    // 2. Endpoints: detour & domain_resolver
    const endpoints = getProp(ast, "endpoints")?.value;
    if (endpoints?.type === "array" && endpoints.items) {
      for (const ep of endpoints.items) {
        if (ep.type !== "object") continue;
        const detourProp = getProp(ep, "detour")?.value;
        if (detourProp) checkRef(detourProp, "outbound");
        const resolverProp = getProp(ep, "domain_resolver")?.value;
        if (resolverProp?.type === "string") checkRef(resolverProp, "dns_server");
      }
    }

    // 3. Route: final, default_domain_resolver, rule_set[].download_detour, rules[]
    const route = getProp(ast, "route")?.value;
    if (route?.type === "object") {
      const finalProp = getProp(route, "final")?.value;
      if (finalProp) checkRef(finalProp, "outbound");

      const defResolver = getProp(route, "default_domain_resolver")?.value;
      if (defResolver?.type === "string") {
        checkRef(defResolver, "dns_server");
      } else if (defResolver?.type === "object") {
        const srv = getProp(defResolver, "server")?.value;
        if (srv) checkRef(srv, "dns_server");
      }

      const ruleSets = getProp(route, "rule_set")?.value;
      if (ruleSets?.type === "array" && ruleSets.items) {
        for (const rs of ruleSets.items) {
          if (rs.type !== "object") continue;
          const dlDetour = getProp(rs, "download_detour")?.value;
          if (dlDetour) checkRef(dlDetour, "outbound");
        }
      }

      const checkRouteRules = (rulesArr: JsonNode | undefined) => {
        if (!rulesArr || rulesArr.type !== "array" || !rulesArr.items) return;
        for (const rule of rulesArr.items) {
          if (rule.type !== "object") continue;
          const ob = getProp(rule, "outbound")?.value;
          if (ob) checkRef(ob, "outbound");
          const rs = getProp(rule, "rule_set")?.value;
          if (rs) checkRef(rs, "rule_set");
          const inb = getProp(rule, "inbound")?.value;
          if (inb) checkRef(inb, "inbound");
          const srv = getProp(rule, "server")?.value;
          if (srv) checkRef(srv, "dns_server");
          const sub = getProp(rule, "rules")?.value;
          if (sub) checkRouteRules(sub);
        }
      };
      checkRouteRules(getProp(route, "rules")?.value);
    }

    // 4. DNS: final, servers[].detour / endpoint, rules[].server / rule_set / inbound
    const dns = getProp(ast, "dns")?.value;
    if (dns?.type === "object") {
      const dnsFinal = getProp(dns, "final")?.value;
      if (dnsFinal) checkRef(dnsFinal, "dns_server");

      const servers = getProp(dns, "servers")?.value;
      if (servers?.type === "array" && servers.items) {
        for (const srv of servers.items) {
          if (srv.type !== "object") continue;
          const detour = getProp(srv, "detour")?.value;
          if (detour) checkRef(detour, "outbound");
          if (getStringProp(srv, "type") === "tailscale") {
            const ep = getProp(srv, "endpoint")?.value;
            if (ep) checkRef(ep, "endpoint");
          }
        }
      }

      const checkDnsRules = (rulesArr: JsonNode | undefined) => {
        if (!rulesArr || rulesArr.type !== "array" || !rulesArr.items) return;
        for (const rule of rulesArr.items) {
          if (rule.type !== "object") continue;
          const srv = getProp(rule, "server")?.value;
          if (srv) checkRef(srv, "dns_server");
          const rs = getProp(rule, "rule_set")?.value;
          if (rs) checkRef(rs, "rule_set");
          const inb = getProp(rule, "inbound")?.value;
          if (inb) checkRef(inb, "inbound");
          const sub = getProp(rule, "rules")?.value;
          if (sub) checkDnsRules(sub);
        }
      };
      checkDnsRules(getProp(dns, "rules")?.value);
    }

    return diagnostics;
  }

  private hasTag(index: DocumentTagIndex, kind: TagRefKind, tag: string): boolean {
    if (index.byKindMap[kind].has(tag)) return true;
    // Allow special built-in/implicit tags if referenced without explicit declaration.
    if (kind === "outbound" && tag === "GLOBAL") return true;
    return false;
  }

  private formatMissingTagMessage(kind: TagRefKind, tag: string): string {
    const locale = this.i18n.locale();
    const kindLabels: Record<TagRefKind, Record<Locale, string>> = {
      outbound: {
        en: "outbound or endpoint",
        "zh-CN": "出站或端点",
        "zh-TW": "出站或端點",
        hi: "आउटबाउंड या एंडपॉइंट",
        es: "salida o endpoint",
        ar: "مخرج أو نقطة نهاية"
      },
      inbound: {
        en: "inbound or endpoint",
        "zh-CN": "入站或端点",
        "zh-TW": "入站或端點",
        hi: "इनबाउंड या एंडपॉइंट",
        es: "entrada o endpoint",
        ar: "مدخل أو نقطة نهاية"
      },
      dns_server: {
        en: "DNS server",
        "zh-CN": "DNS 服务器",
        "zh-TW": "DNS 伺服器",
        hi: "DNS सर्वर",
        es: "servidor DNS",
        ar: "خادم DNS"
      },
      rule_set: {
        en: "rule-set",
        "zh-CN": "规则集",
        "zh-TW": "規則集",
        hi: "रूल-सेट",
        es: "conjunto de reglas",
        ar: "مجموعة قواعد"
      },
      endpoint: {
        en: "endpoint",
        "zh-CN": "端点",
        "zh-TW": "端點",
        hi: "एंडपॉइंट",
        es: "endpoint",
        ar: "نقطة نهاية"
      },
      certificate_provider: {
        en: "certificate provider",
        "zh-CN": "证书提供者",
        "zh-TW": "憑證提供者",
        hi: "प्रमाणपत्र प्रदाता",
        es: "proveedor de certificados",
        ar: "مزوّد الشهادات"
      },
      network_namespace: {
        en: "network namespace",
        "zh-CN": "网络命名空间",
        "zh-TW": "網路命名空間",
        hi: "नेटवर्क नेमस्पेस",
        es: "espacio de nombres de red",
        ar: "نطاق أسماء الشبكة"
      },
      http_client: {
        en: "HTTP client",
        "zh-CN": "HTTP 客户端",
        "zh-TW": "HTTP 用戶端",
        hi: "HTTP क्लाइंट",
        es: "cliente HTTP",
        ar: "عميل HTTP"
      }
    };
    const label = kindLabels[kind][locale];
    switch (locale) {
      case "zh-CN":
        return `未找到引用的${label}标签 "${tag}"`;
      case "zh-TW":
        return `找不到引用的${label}標籤 "${tag}"`;
      case "hi":
        return `संदर्भित ${label} टैग "${tag}" इस प्रोफ़ाइल में परिभाषित नहीं है`;
      case "es":
        return `La etiqueta de ${label} referenciada "${tag}" no está definida en este perfil`;
      case "ar":
        return `وسم ${label} المشار إليه "${tag}" غير معرّف في ملف التعريف هذا`;
      default:
        return `Referenced ${label} tag "${tag}" is not defined in this profile`;
    }
  }

  dispose(): void {
    for (const d of this.disposables) {
      d.dispose();
    }
    this.disposables = [];
    this.registered = false;
  }
}
