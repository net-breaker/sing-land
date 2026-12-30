import { Injectable } from "@angular/core";
import * as monaco from "monaco-editor/editor/editor.api";

export type JsonNodeType = "object" | "array" | "string" | "number" | "boolean" | "null";

export interface JsonPropertyNode {
  key: string;
  keyStart: number;
  keyEnd: number;
  value: JsonNode;
}

export interface JsonNode {
  type: JsonNodeType;
  start: number;
  end: number;
  value?: string | number | boolean | null;
  properties?: JsonPropertyNode[];
  items?: JsonNode[];
}

export type TagRefKind =
  | "outbound"
  | "inbound"
  | "dns_server"
  | "rule_set"
  | "endpoint"
  | "certificate_provider"
  | "network_namespace"
  | "http_client";

export interface DeclaredTag {
  tag: string;
  itemType: string;
  section: string;
  range: monaco.IRange;
}

export interface DocumentTagIndex {
  byKind: Record<TagRefKind, DeclaredTag[]>;
  byKindMap: Record<TagRefKind, Map<string, DeclaredTag>>;
}

export interface OutlineItem {
  id: string;
  label: string;
  detail: string;
  badge?: string;
  line: number;
  column: number;
  children?: OutlineItem[];
}

export interface CursorStringContext {
  propertyKey: string;
  parentPath: Array<string | number>;
  inArray: boolean;
  valueStart: number;
  valueEnd: number;
  currentValue: string;
}

class JsonOffsetParser {
  private pos = 0;
  private readonly len: number;

  constructor(private readonly text: string) {
    this.len = text.length;
  }

  parse(): JsonNode | null {
    this.skipWs();
    if (this.pos >= this.len) return null;
    try {
      return this.parseValue();
    } catch {
      return null;
    }
  }

  private skipWs(): void {
    while (this.pos < this.len) {
      const ch = this.text.charCodeAt(this.pos);
      if (ch === 32 || ch === 9 || ch === 10 || ch === 13) {
        this.pos++;
      } else {
        break;
      }
    }
  }

  private parseValue(): JsonNode {
    this.skipWs();
    if (this.pos >= this.len) throw new Error("Unexpected EOF");
    const ch = this.text[this.pos];
    if (ch === "{") return this.parseObject();
    if (ch === "[") return this.parseArray();
    if (ch === '"') return this.parseString();
    if (ch === "t" || ch === "f") return this.parseBoolean();
    if (ch === "n") return this.parseNull();
    if (ch === "-" || (ch >= "0" && ch <= "9")) return this.parseNumber();
    throw new Error(`Unexpected token '${ch}' at ${this.pos}`);
  }

  private parseObject(): JsonNode {
    const start = this.pos;
    this.pos++; // '{'
    const properties: JsonPropertyNode[] = [];
    this.skipWs();
    if (this.pos < this.len && this.text[this.pos] === "}") {
      this.pos++;
      return { type: "object", start, end: this.pos, properties };
    }
    while (this.pos < this.len) {
      this.skipWs();
      if (this.text[this.pos] !== '"') throw new Error("Expected string key");
      const keyNode = this.parseString();
      this.skipWs();
      if (this.text[this.pos] !== ":") throw new Error("Expected ':'");
      this.pos++;
      const value = this.parseValue();
      properties.push({
        key: String(keyNode.value ?? ""),
        keyStart: keyNode.start,
        keyEnd: keyNode.end,
        value
      });
      this.skipWs();
      if (this.text[this.pos] === ",") {
        this.pos++;
        continue;
      }
      if (this.text[this.pos] === "}") {
        this.pos++;
        return { type: "object", start, end: this.pos, properties };
      }
      throw new Error("Expected ',' or '}'");
    }
    throw new Error("Unterminated object");
  }

  private parseArray(): JsonNode {
    const start = this.pos;
    this.pos++; // '['
    const items: JsonNode[] = [];
    this.skipWs();
    if (this.pos < this.len && this.text[this.pos] === "]") {
      this.pos++;
      return { type: "array", start, end: this.pos, items };
    }
    while (this.pos < this.len) {
      items.push(this.parseValue());
      this.skipWs();
      if (this.text[this.pos] === ",") {
        this.pos++;
        continue;
      }
      if (this.text[this.pos] === "]") {
        this.pos++;
        return { type: "array", start, end: this.pos, items };
      }
      throw new Error("Expected ',' or ']'");
    }
    throw new Error("Unterminated array");
  }

  private parseString(): JsonNode {
    const start = this.pos;
    this.pos++; // '"'
    while (this.pos < this.len) {
      const ch = this.text[this.pos];
      if (ch === "\\") {
        this.pos += 2;
        continue;
      }
      if (ch === '"') {
        this.pos++;
        const raw = this.text.slice(start, this.pos);
        let decoded: string;
        try {
          decoded = JSON.parse(raw);
        } catch {
          decoded = raw.slice(1, -1);
        }
        return { type: "string", start, end: this.pos, value: decoded };
      }
      this.pos++;
    }
    throw new Error("Unterminated string");
  }

  private parseNumber(): JsonNode {
    const start = this.pos;
    if (this.text[this.pos] === "-") this.pos++;
    while (this.pos < this.len && /[0-9.eE+-]/.test(this.text[this.pos])) {
      this.pos++;
    }
    const raw = this.text.slice(start, this.pos);
    const num = Number(raw);
    if (Number.isNaN(num)) throw new Error(`Invalid number '${raw}'`);
    return { type: "number", start, end: this.pos, value: num };
  }

  private parseBoolean(): JsonNode {
    const start = this.pos;
    if (this.text.startsWith("true", this.pos)) {
      this.pos += 4;
      return { type: "boolean", start, end: this.pos, value: true };
    }
    if (this.text.startsWith("false", this.pos)) {
      this.pos += 5;
      return { type: "boolean", start, end: this.pos, value: false };
    }
    throw new Error("Invalid boolean");
  }

  private parseNull(): JsonNode {
    const start = this.pos;
    if (this.text.startsWith("null", this.pos)) {
      this.pos += 4;
      return { type: "null", start, end: this.pos, value: null };
    }
    throw new Error("Invalid null");
  }
}

export function getProp(node: JsonNode | null | undefined, key: string): JsonPropertyNode | undefined {
  if (!node || node.type !== "object" || !node.properties) return undefined;
  return node.properties.find((p) => p.key === key);
}

export function getStringProp(node: JsonNode | null | undefined, key: string): string | undefined {
  const prop = getProp(node, key);
  if (!prop || prop.value.type !== "string") return undefined;
  return typeof prop.value.value === "string" ? prop.value.value : undefined;
}

export function parseJsonPathSegments(jsonPath: string): Array<string | number> {
  const segments: Array<string | number> = [];
  const re = /([a-zA-Z0-9_-]+)|\[(\d+)\]/g;
  let match: RegExpExecArray | null;
  while ((match = re.exec(jsonPath)) !== null) {
    if (match[1] !== undefined) {
      segments.push(match[1]);
    } else if (match[2] !== undefined) {
      segments.push(Number.parseInt(match[2], 10));
    }
  }
  return segments;
}

@Injectable({
  providedIn: "root"
})
export class JsonAstService {
  parse(text: string): JsonNode | null {
    return new JsonOffsetParser(text).parse();
  }

  findRangeByJsonPath(
    root: JsonNode | null,
    model: monaco.editor.ITextModel,
    jsonPath: string
  ): monaco.IRange | null {
    if (!root) return null;
    const segments = parseJsonPathSegments(jsonPath);
    if (segments.length === 0) return null;

    let current: JsonNode = root;
    let lastProp: JsonPropertyNode | null = null;

    for (const seg of segments) {
      if (typeof seg === "string") {
        if (current.type !== "object" || !current.properties) break;
        const prop = current.properties.find((p) => p.key === seg);
        if (!prop) break;
        lastProp = prop;
        current = prop.value;
      } else {
        if (current.type !== "array" || !current.items) break;
        const item = current.items[seg];
        if (!item) break;
        lastProp = null;
        current = item;
      }
    }

    // Highlight the property key if pointing directly to an object property (e.g. unknown field),
    // or the first line of the object/array block so squiggles stay concise and readable.
    if (lastProp && (current.type === "object" || current.type === "array")) {
      return this.offsetsToRange(model, lastProp.keyStart, lastProp.keyEnd);
    }
    if (lastProp) {
      return this.offsetsToRange(model, lastProp.keyStart, current.end);
    }
    return this.nodeHeadRange(model, current);
  }

  nodeHeadRange(model: monaco.editor.ITextModel, node: JsonNode): monaco.IRange {
    const startPos = model.getPositionAt(node.start);
    const endPos = model.getPositionAt(node.end);
    if (endPos.lineNumber - startPos.lineNumber > 2) {
      const lineLen = model.getLineMaxColumn(startPos.lineNumber);
      return {
        startLineNumber: startPos.lineNumber,
        startColumn: startPos.column,
        endLineNumber: startPos.lineNumber,
        endColumn: lineLen
      };
    }
    return {
      startLineNumber: startPos.lineNumber,
      startColumn: startPos.column,
      endLineNumber: endPos.lineNumber,
      endColumn: endPos.column
    };
  }

  offsetsToRange(model: monaco.editor.ITextModel, startOffset: number, endOffset: number): monaco.IRange {
    const startPos = model.getPositionAt(startOffset);
    const endPos = model.getPositionAt(endOffset);
    return {
      startLineNumber: startPos.lineNumber,
      startColumn: startPos.column,
      endLineNumber: endPos.lineNumber,
      endColumn: endPos.column
    };
  }

  extractTagIndex(root: JsonNode | null, model: monaco.editor.ITextModel): DocumentTagIndex {
    const byKind: Record<TagRefKind, DeclaredTag[]> = {
      outbound: [],
      inbound: [],
      dns_server: [],
      rule_set: [],
      endpoint: [],
      certificate_provider: [],
      network_namespace: [],
      http_client: []
    };

    const pushFromArray = (
      arrNode: JsonNode | undefined,
      section: string,
      kinds: TagRefKind[]
    ) => {
      if (!arrNode || arrNode.type !== "array" || !arrNode.items) return;
      for (const item of arrNode.items) {
        if (item.type !== "object") continue;
        const tagProp = getProp(item, "tag");
        if (!tagProp || tagProp.value.type !== "string") continue;
        const tag = String(tagProp.value.value ?? "").trim();
        if (!tag) continue;
        const itemType = getStringProp(item, "type") ?? "";
        const range = this.offsetsToRange(model, tagProp.value.start, tagProp.value.end);
        const entry: DeclaredTag = { tag, itemType, section, range };
        for (const kind of kinds) {
          byKind[kind].push(entry);
        }
      }
    };

    if (root && root.type === "object") {
      pushFromArray(getProp(root, "outbounds")?.value, "outbounds", ["outbound"]);
      pushFromArray(getProp(root, "inbounds")?.value, "inbounds", ["inbound"]);
      pushFromArray(getProp(root, "endpoints")?.value, "endpoints", [
        "endpoint",
        "outbound",
        "inbound"
      ]);
      pushFromArray(getProp(getProp(root, "dns")?.value, "servers")?.value, "dns.servers", [
        "dns_server"
      ]);
      pushFromArray(getProp(getProp(root, "route")?.value, "rule_set")?.value, "route.rule_set", [
        "rule_set"
      ]);
      pushFromArray(getProp(root, "certificate_providers")?.value, "certificate_providers", [
        "certificate_provider"
      ]);
      pushFromArray(getProp(root, "network_namespaces")?.value, "network_namespaces", [
        "network_namespace"
      ]);
      pushFromArray(getProp(root, "http_clients")?.value, "http_clients", ["http_client"]);
    }

    const byKindMap = {} as Record<TagRefKind, Map<string, DeclaredTag>>;
    for (const kind of Object.keys(byKind) as TagRefKind[]) {
      const map = new Map<string, DeclaredTag>();
      for (const item of byKind[kind]) {
        if (!map.has(item.tag)) {
          map.set(item.tag, item);
        }
      }
      byKindMap[kind] = map;
    }

    return { byKind, byKindMap };
  }

  /**
   * Finds the enclosing string value and property context at the cursor offset.
   * Uses the AST when valid, and falls back to a lightweight backward scan when
   * the JSON document is temporarily incomplete mid-typing.
   */
  findCursorStringContext(
    root: JsonNode | null,
    text: string,
    offset: number
  ): CursorStringContext | null {
    if (root) {
      const found = this.findInAst(root, offset, []);
      if (found) return found;
    }
    return this.scanCursorStringContextFallback(text, offset);
  }

  private findInAst(
    node: JsonNode,
    offset: number,
    path: Array<string | number>
  ): CursorStringContext | null {
    if (offset < node.start || offset > node.end) return null;

    if (node.type === "object" && node.properties) {
      for (const prop of node.properties) {
        const val = prop.value;
        if (offset >= val.start && offset <= val.end) {
          if (val.type === "string" && offset > val.start && offset < val.end) {
            return {
              propertyKey: prop.key,
              parentPath: path,
              inArray: false,
              valueStart: val.start + 1,
              valueEnd: val.end - 1,
              currentValue: String(val.value ?? "")
            };
          }
          if (val.type === "array" && val.items) {
            for (let i = 0; i < val.items.length; i++) {
              const item = val.items[i];
              if (item.type === "string" && offset > item.start && offset < item.end) {
                return {
                  propertyKey: prop.key,
                  parentPath: path,
                  inArray: true,
                  valueStart: item.start + 1,
                  valueEnd: item.end - 1,
                  currentValue: String(item.value ?? "")
                };
              }
              const nested = this.findInAst(item, offset, [...path, prop.key, i]);
              if (nested) return nested;
            }
          }
          return this.findInAst(val, offset, [...path, prop.key]);
        }
      }
    } else if (node.type === "array" && node.items) {
      for (let i = 0; i < node.items.length; i++) {
        const nested = this.findInAst(node.items[i], offset, [...path, i]);
        if (nested) return nested;
      }
    }

    return null;
  }

  private scanCursorStringContextFallback(text: string, offset: number): CursorStringContext | null {
    // Check if cursor is inside a double-quoted string on the current line.
    const lineStart = text.lastIndexOf("\n", Math.max(0, offset - 1)) + 1;
    let lineEnd = text.indexOf("\n", offset);
    if (lineEnd === -1) lineEnd = text.length;

    let openQuote = -1;
    let inString = false;
    for (let i = lineStart; i < offset; i++) {
      if (text[i] === "\\" && inString) {
        i++;
        continue;
      }
      if (text[i] === '"') {
        inString = !inString;
        if (inString) openQuote = i;
      }
    }
    if (!inString || openQuote === -1) return null;

    let closeQuote = offset;
    while (closeQuote < lineEnd) {
      if (text[closeQuote] === "\\") {
        closeQuote += 2;
        continue;
      }
      if (text[closeQuote] === '"') break;
      closeQuote++;
    }

    // Look backward before openQuote for either `"key": ` or `"key": [ ..., `
    const before = text.slice(Math.max(0, openQuote - 300), openQuote);
    const directMatch = /"([a-zA-Z0-9_-]+)"\s*:\s*$/.exec(before);
    if (directMatch) {
      return {
        propertyKey: directMatch[1],
        parentPath: this.guessParentSection(text, openQuote),
        inArray: false,
        valueStart: openQuote + 1,
        valueEnd: closeQuote,
        currentValue: text.slice(openQuote + 1, closeQuote)
      };
    }

    const arrayMatch = /"([a-zA-Z0-9_-]+)"\s*:\s*\[[^\]]*$/.exec(before);
    if (arrayMatch) {
      return {
        propertyKey: arrayMatch[1],
        parentPath: this.guessParentSection(text, openQuote),
        inArray: true,
        valueStart: openQuote + 1,
        valueEnd: closeQuote,
        currentValue: text.slice(openQuote + 1, closeQuote)
      };
    }

    return null;
  }

  private guessParentSection(text: string, offset: number): Array<string | number> {
    const prefix = text.slice(0, offset);
    const sections = ["route", "dns", "endpoints", "inbounds", "outbounds", "services", "experimental"];
    let best: { section: string; idx: number } | null = null;
    for (const sec of sections) {
      const idx = prefix.lastIndexOf(`"${sec}"`);
      if (idx !== -1 && (!best || idx > best.idx)) {
        best = { section: sec, idx };
      }
    }
    return best ? [best.section] : [];
  }

  extractOutline(root: JsonNode | null, model: monaco.editor.ITextModel): OutlineItem[] {
    if (!root || root.type !== "object" || !root.properties) return [];
    const items: OutlineItem[] = [];

    for (const prop of root.properties) {
      if (prop.key === "$schema") continue;
      const pos = model.getPositionAt(prop.keyStart);
      const val = prop.value;

      if (val.type === "array" && val.items) {
        const children = val.items.map((child, idx) => {
          const childPos = model.getPositionAt(child.start);
          const tag = getStringProp(child, "tag");
          const kind = getStringProp(child, "type");
          return {
            id: `${prop.key}-${idx}`,
            label: tag || `#${idx}`,
            detail: kind || child.type,
            line: childPos.lineNumber,
            column: childPos.column
          };
        });
        items.push({
          id: prop.key,
          label: prop.key,
          detail: `${val.items.length}`,
          badge: String(val.items.length),
          line: pos.lineNumber,
          column: pos.column,
          children
        });
      } else if (val.type === "object" && val.properties) {
        const children: OutlineItem[] = [];
        for (const sub of val.properties) {
          const subPos = model.getPositionAt(sub.keyStart);
          if (sub.value.type === "array" && sub.value.items) {
            const grandChildren = sub.value.items.map((entry, idx) => {
              const ep = model.getPositionAt(entry.start);
              const tag = getStringProp(entry, "tag");
              const kind = getStringProp(entry, "type");
              const action = getStringProp(entry, "action");
              const outbound = getStringProp(entry, "outbound") ?? getStringProp(entry, "server");
              let label = tag || `#${idx}`;
              let detail = kind || "";
              if (!tag && (action || outbound)) {
                label = action ? `${action}${outbound ? ` → ${outbound}` : ""}` : `→ ${outbound}`;
                detail = this.summarizeRuleMatcher(entry);
              }
              return {
                id: `${prop.key}.${sub.key}-${idx}`,
                label,
                detail,
                line: ep.lineNumber,
                column: ep.column
              };
            });
            children.push({
              id: `${prop.key}.${sub.key}`,
              label: sub.key,
              detail: `${sub.value.items.length}`,
              badge: String(sub.value.items.length),
              line: subPos.lineNumber,
              column: subPos.column,
              children: grandChildren
            });
          } else {
            children.push({
              id: `${prop.key}.${sub.key}`,
              label: sub.key,
              detail:
                sub.value.type === "string" ||
                sub.value.type === "number" ||
                sub.value.type === "boolean"
                  ? String(sub.value.value)
                  : sub.value.type,
              line: subPos.lineNumber,
              column: subPos.column
            });
          }
        }
        items.push({
          id: prop.key,
          label: prop.key,
          detail: `${val.properties.length}`,
          line: pos.lineNumber,
          column: pos.column,
          children
        });
      } else {
        items.push({
          id: prop.key,
          label: prop.key,
          detail: String(val.value ?? ""),
          line: pos.lineNumber,
          column: pos.column
        });
      }
    }

    return items;
  }

  private summarizeRuleMatcher(ruleNode: JsonNode): string {
    if (ruleNode.type !== "object" || !ruleNode.properties) return "";
    const matcherKeys = [
      "clash_mode",
      "protocol",
      "rule_set",
      "domain_suffix",
      "domain",
      "domain_keyword",
      "ip_cidr",
      "ip_is_private",
      "inbound",
      "port",
      "process_name"
    ];
    for (const key of matcherKeys) {
      const p = ruleNode.properties.find((prop) => prop.key === key);
      if (p) return key;
    }
    return "";
  }
}
