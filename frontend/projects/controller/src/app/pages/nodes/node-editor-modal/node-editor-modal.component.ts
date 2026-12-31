import { ChangeDetectionStrategy, Component, computed, effect, inject, input, output, signal } from "@angular/core";
import { I18nService } from "src/app/core/i18n/i18n.service";
import { TranslatePipe } from "src/app/core/i18n/translate.pipe";
import { ProfileOutboundDto } from "src/app/core/service/nodes.service";
import { UiIconComponent } from "src/app/shared/ui/ui-icon.component";
import { UiModalComponent } from "src/app/shared/ui/ui-modal.component";
import { SelectOption, UiSelectComponent } from "src/app/shared/ui/ui-select.component";

export type NodeEditorMode = "form" | "json";

export interface NodeEditorSubmitPayload {
  originalTag: string | null;
  outbound: Record<string, unknown>;
  joinGroups?: string[];
}

const KNOWN_OUTBOUND_TYPES = [
  "vless",
  "vmess",
  "trojan",
  "shadowsocks",
  "hysteria2",
  "tuic",
  "anytls",
  "socks",
  "http",
  "selector",
  "urltest",
  "direct",
  "block"
] as const;

const GROUP_TYPES = new Set(["selector", "urltest", "fallback"]);
const BUILTIN_TYPES = new Set(["direct", "block", "dns", "reject"]);
const TLS_TYPES = new Set(["vless", "vmess", "trojan", "hysteria2", "hysteria", "tuic", "anytls", "http"]);
const TRANSPORT_TYPES = new Set(["vless", "vmess", "trojan"]);

const SS_METHODS = [
  "2022-blake3-aes-128-gcm",
  "2022-blake3-aes-256-gcm",
  "2022-blake3-chacha20-poly1305",
  "aes-256-gcm",
  "aes-128-gcm",
  "chacha20-ietf-poly1305",
  "none"
] as const;

const VMESS_SECURITIES = [
  "auto",
  "aes-128-gcm",
  "chacha20-poly1305",
  "zero",
  "none"
] as const;

const TUIC_CONGESTIONS = ["bbr", "cubic", "new_reno"] as const;

const TRANSPORT_OPTIONS = ["none", "ws", "grpc", "http", "httpupgrade"] as const;

function deepCloneRecord(val: Record<string, unknown> | undefined | null): Record<string, unknown> {
  if (!val || typeof val !== "object" || Array.isArray(val)) return {};
  try {
    return JSON.parse(JSON.stringify(val)) as Record<string, unknown>;
  } catch {
    return {};
  }
}

function asRecord(val: unknown): Record<string, unknown> | null {
  if (!val || typeof val !== "object" || Array.isArray(val)) return null;
  return val as Record<string, unknown>;
}

function asString(val: unknown): string {
  return typeof val === "string" ? val : "";
}

function asStringArray(val: unknown): string[] {
  if (!Array.isArray(val)) return [];
  return val.filter((v): v is string => typeof v === "string" && v.trim().length > 0);
}

function defaultTemplateForType(type: string, tag: string): Record<string, unknown> {
  const cleanTag = tag.trim();
  switch (type) {
    case "vless":
      return {
        type: "vless",
        tag: cleanTag,
        server: "",
        server_port: 443,
        uuid: "",
        tls: { enabled: true }
      };
    case "vmess":
      return {
        type: "vmess",
        tag: cleanTag,
        server: "",
        server_port: 443,
        uuid: "",
        security: "auto",
        alter_id: 0,
        tls: { enabled: true }
      };
    case "trojan":
      return {
        type: "trojan",
        tag: cleanTag,
        server: "",
        server_port: 443,
        password: "",
        tls: { enabled: true }
      };
    case "shadowsocks":
      return {
        type: "shadowsocks",
        tag: cleanTag,
        server: "",
        server_port: 8388,
        method: "aes-256-gcm",
        password: ""
      };
    case "hysteria2":
      return {
        type: "hysteria2",
        tag: cleanTag,
        server: "",
        server_port: 443,
        password: "",
        tls: { enabled: true }
      };
    case "tuic":
      return {
        type: "tuic",
        tag: cleanTag,
        server: "",
        server_port: 443,
        uuid: "",
        password: "",
        congestion_control: "bbr",
        tls: { enabled: true }
      };
    case "anytls":
      return {
        type: "anytls",
        tag: cleanTag,
        server: "",
        server_port: 443,
        password: "",
        tls: { enabled: true }
      };
    case "socks":
      return {
        type: "socks",
        tag: cleanTag,
        server: "127.0.0.1",
        server_port: 1080
      };
    case "http":
      return {
        type: "http",
        tag: cleanTag,
        server: "127.0.0.1",
        server_port: 8080
      };
    case "selector":
      return {
        type: "selector",
        tag: cleanTag,
        outbounds: []
      };
    case "urltest":
      return {
        type: "urltest",
        tag: cleanTag,
        outbounds: [],
        url: "https://www.gstatic.com/generate_204",
        interval: "3m",
        tolerance: 50
      };
    default:
      return {
        type,
        tag: cleanTag
      };
  }
}

@Component({
  selector: "app-node-editor-modal",
  standalone: true,
  imports: [UiModalComponent, UiIconComponent, UiSelectComponent, TranslatePipe],
  templateUrl: "./node-editor-modal.component.html",
  styleUrls: ["./node-editor-modal.component.less"],
  changeDetection: ChangeDetectionStrategy.OnPush
})
export class NodeEditorModalComponent {
  private readonly i18n = inject(I18nService);

  readonly open = input(false);
  /** Non-null when editing an existing outbound; null when creating or duplicating. */
  readonly editingOutbound = input<ProfileOutboundDto | null>(null);
  /** Optional initial JSON payload when duplicating an existing outbound. */
  readonly initialRawJson = input<Record<string, unknown> | null>(null);
  /** All outbounds currently in the active profile (for uniqueness, group membership, and detour choices). */
  readonly profileOutbounds = input<ProfileOutboundDto[]>([]);
  /** Endpoint tags in the active profile (valid detour / group member references). */
  readonly profileEndpoints = input<string[]>([]);
  readonly saving = input(false);
  readonly submitError = input<string | null>(null);

  readonly submitted = output<NodeEditorSubmitPayload>();
  readonly cancelled = output<void>();
  readonly openExternalEditor = output<string>();

  readonly editorMode = signal<NodeEditorMode>("form");
  readonly showPassword = signal(false);
  readonly localError = signal<string | null>(null);
  readonly memberSearch = signal("");

  // Underlying JSON object preserving all advanced / unknown fields
  private baseJson: Record<string, unknown> = {};

  // Form fields
  readonly outboundType = signal("vless");
  readonly tag = signal("");
  readonly server = signal("");
  readonly serverPort = signal("443");
  readonly uuid = signal("");
  readonly password = signal("");
  readonly username = signal("");
  readonly flow = signal("");
  readonly ssMethod = signal("aes-256-gcm");
  readonly vmessSecurity = signal("auto");
  readonly vmessAlterId = signal("0");
  readonly tuicCongestion = signal("bbr");
  readonly detour = signal("");

  // TLS
  readonly tlsEnabled = signal(true);
  readonly tlsServerName = signal("");
  readonly tlsInsecure = signal(false);

  // Transport
  readonly transportType = signal("none");
  readonly transportPath = signal("");
  readonly transportHost = signal("");
  readonly transportServiceName = signal("");

  // Group fields
  readonly groupMembers = signal<string[]>([]);
  readonly groupDefault = signal("");
  readonly groupUrl = signal("https://www.gstatic.com/generate_204");
  readonly groupInterval = signal("3m");
  readonly groupTolerance = signal("50");

  // Which groups in the profile this proxy node should belong to
  readonly joinedGroups = signal<string[]>([]);

  // Raw JSON mode text
  readonly rawJsonText = signal("");

  readonly isEditMode = computed(() => this.editingOutbound() !== null);
  readonly isGroupType = computed(() => GROUP_TYPES.has(this.outboundType().toLowerCase()));
  readonly isBuiltinType = computed(() => BUILTIN_TYPES.has(this.outboundType().toLowerCase()));
  readonly isProxyType = computed(() => !this.isGroupType() && !this.isBuiltinType());
  readonly supportsTls = computed(() => TLS_TYPES.has(this.outboundType().toLowerCase()));
  readonly supportsTransport = computed(() => TRANSPORT_TYPES.has(this.outboundType().toLowerCase()));

  readonly modalTitle = computed(() =>
    this.isEditMode()
      ? this.i18n.t("nodes.editor.editTitle")
      : this.i18n.t("nodes.editor.addTitle")
  );

  readonly modalSubtitle = computed(() =>
    this.isEditMode()
      ? this.editingOutbound()?.tag ?? ""
      : this.i18n.t("nodes.editor.addSubtitle")
  );

  readonly effectiveError = computed(() => this.localError() || this.submitError());

  readonly typeSelectOptions = computed<SelectOption<string>[]>(() => {
    const current = this.outboundType().trim().toLowerCase();
    const list: string[] = [...KNOWN_OUTBOUND_TYPES];
    if (current && !list.includes(current)) {
      list.unshift(current);
    }
    return list.map((t) => ({
      value: t,
      label: this.formatProtocolLabel(t)
    }));
  });

  readonly ssMethodOptions = computed<SelectOption<string>[]>(() => {
    const current = this.ssMethod().trim();
    const list: string[] = [...SS_METHODS];
    if (current && !list.includes(current)) list.unshift(current);
    return list.map((m) => ({ value: m, label: m }));
  });

  readonly vmessSecurityOptions = computed<SelectOption<string>[]>(() => {
    const current = this.vmessSecurity().trim();
    const list: string[] = [...VMESS_SECURITIES];
    if (current && !list.includes(current)) list.unshift(current);
    return list.map((m) => ({ value: m, label: m }));
  });

  readonly tuicCongestionOptions = computed<SelectOption<string>[]>(() =>
    TUIC_CONGESTIONS.map((c) => ({ value: c, label: c }))
  );

  readonly transportSelectOptions = computed<SelectOption<string>[]>(() => {
    const current = this.transportType().trim().toLowerCase();
    const list: string[] = [...TRANSPORT_OPTIONS];
    if (current && !list.includes(current)) list.push(current);
    return list.map((t) => ({
      value: t,
      label: t === "none" ? this.i18n.t("nodes.editor.transportNone") : t.toUpperCase()
    }));
  });

  readonly detourSelectOptions = computed<SelectOption<string>[]>(() => {
    const selfTag = this.tag().trim();
    const originalTag = this.editingOutbound()?.tag?.trim() ?? "";
    const options: SelectOption<string>[] = [
      { value: "", label: this.i18n.t("nodes.editor.detourNone") }
    ];
    const seen = new Set<string>();
    for (const ob of this.profileOutbounds()) {
      if (!ob.tag || ob.tag === selfTag || ob.tag === originalTag || seen.has(ob.tag)) continue;
      seen.add(ob.tag);
      options.push({ value: ob.tag, label: ob.tag, hint: ob.outboundType });
    }
    for (const epTag of this.profileEndpoints()) {
      if (!epTag || epTag === selfTag || seen.has(epTag)) continue;
      seen.add(epTag);
      options.push({ value: epTag, label: epTag, hint: "endpoint" });
    }
    const cur = this.detour().trim();
    if (cur && !seen.has(cur)) {
      options.push({ value: cur, label: cur });
    }
    return options;
  });

  readonly availableGroups = computed<ProfileOutboundDto[]>(() => {
    const selfTag = this.tag().trim();
    const originalTag = this.editingOutbound()?.tag?.trim() ?? "";
    return this.profileOutbounds().filter(
      (ob) => ob.category === "group" && ob.tag && ob.tag !== selfTag && ob.tag !== originalTag
    );
  });

  readonly availableGroupMemberCandidates = computed<Array<{ tag: string; type: string }>>(() => {
    const selfTag = this.tag().trim();
    const originalTag = this.editingOutbound()?.tag?.trim() ?? "";
    const query = this.memberSearch().trim().toLowerCase();
    const list: Array<{ tag: string; type: string }> = [];
    const seen = new Set<string>();

    for (const ob of this.profileOutbounds()) {
      if (!ob.tag || ob.tag === selfTag || ob.tag === originalTag || seen.has(ob.tag)) continue;
      seen.add(ob.tag);
      list.push({ tag: ob.tag, type: ob.outboundType });
    }
    for (const ep of this.profileEndpoints()) {
      if (!ep || ep === selfTag || seen.has(ep)) continue;
      seen.add(ep);
      list.push({ tag: ep, type: "endpoint" });
    }
    // Preserve any manually configured member tags even if not yet declared
    for (const m of this.groupMembers()) {
      if (m && m !== selfTag && !seen.has(m)) {
        seen.add(m);
        list.push({ tag: m, type: "custom" });
      }
    }

    if (!query) return list;
    return list.filter(
      (item) => item.tag.toLowerCase().includes(query) || item.type.toLowerCase().includes(query)
    );
  });

  readonly groupDefaultSelectOptions = computed<SelectOption<string>[]>(() => {
    const options: SelectOption<string>[] = [
      { value: "", label: this.i18n.t("nodes.editor.defaultAuto") }
    ];
    for (const m of this.groupMembers()) {
      options.push({ value: m, label: m });
    }
    return options;
  });

  constructor() {
    effect(() => {
      if (this.open()) {
        this.resetFromInputs();
      }
    });
  }

  private resetFromInputs(): void {
    this.editorMode.set("form");
    this.showPassword.set(false);
    this.localError.set(null);
    this.memberSearch.set("");

    const editing = this.editingOutbound();
    const initialRaw = editing?.rawJson ?? this.initialRawJson();

    if (initialRaw) {
      this.baseJson = deepCloneRecord(initialRaw);
    } else {
      this.baseJson = defaultTemplateForType("vless", "");
    }

    this.hydrateFormFromObject(this.baseJson);
    this.rawJsonText.set(JSON.stringify(this.baseJson, null, 2));

    // Compute initial group memberships for this node
    if (editing && editing.category !== "group") {
      const memberOf = this.profileOutbounds()
        .filter((ob) => ob.category === "group" && ob.members.includes(editing.tag))
        .map((ob) => ob.tag);
      this.joinedGroups.set(memberOf);
    } else if (!editing && !GROUP_TYPES.has(this.outboundType().toLowerCase())) {
      // When adding a new node, pre-select the first selector group (if any) for convenience
      const firstSelector = this.profileOutbounds().find(
        (ob) => ob.outboundType.toLowerCase() === "selector" && ob.tag !== "GLOBAL"
      );
      this.joinedGroups.set(firstSelector ? [firstSelector.tag] : []);
    } else {
      this.joinedGroups.set([]);
    }
  }

  private hydrateFormFromObject(obj: Record<string, unknown>): void {
    const kind = asString(obj["type"]).trim() || "vless";
    this.outboundType.set(kind);
    this.tag.set(asString(obj["tag"]));
    this.server.set(asString(obj["server"]));
    const portVal = obj["server_port"];
    this.serverPort.set(typeof portVal === "number" ? String(portVal) : "");
    this.uuid.set(asString(obj["uuid"]));
    this.password.set(asString(obj["password"]));
    this.username.set(asString(obj["username"]));
    this.flow.set(asString(obj["flow"]));
    this.ssMethod.set(asString(obj["method"]) || "aes-256-gcm");
    this.vmessSecurity.set(asString(obj["security"]) || "auto");
    const alterVal = obj["alter_id"];
    this.vmessAlterId.set(typeof alterVal === "number" ? String(alterVal) : "0");
    this.tuicCongestion.set(asString(obj["congestion_control"]) || "bbr");
    this.detour.set(asString(obj["detour"]));

    const tlsObj = asRecord(obj["tls"]);
    this.tlsEnabled.set(Boolean(tlsObj?.["enabled"]));
    this.tlsServerName.set(asString(tlsObj?.["server_name"]));
    this.tlsInsecure.set(Boolean(tlsObj?.["insecure"]));

    const transportObj = asRecord(obj["transport"]);
    const trType = asString(transportObj?.["type"]).trim().toLowerCase();
    this.transportType.set(trType || "none");
    this.transportPath.set(asString(transportObj?.["path"]));
    const headersObj = asRecord(transportObj?.["headers"]);
    const hostVal = transportObj?.["host"];
    if (typeof hostVal === "string") {
      this.transportHost.set(hostVal);
    } else if (Array.isArray(hostVal) && typeof hostVal[0] === "string") {
      this.transportHost.set(hostVal[0]);
    } else if (typeof headersObj?.["Host"] === "string") {
      this.transportHost.set(headersObj["Host"]);
    } else {
      this.transportHost.set("");
    }
    this.transportServiceName.set(asString(transportObj?.["service_name"]));

    this.groupMembers.set(asStringArray(obj["outbounds"]));
    this.groupDefault.set(asString(obj["default"]));
    this.groupUrl.set(asString(obj["url"]) || "https://www.gstatic.com/generate_204");
    this.groupInterval.set(asString(obj["interval"]) || "3m");
    const tolVal = obj["tolerance"];
    this.groupTolerance.set(typeof tolVal === "number" ? String(tolVal) : "50");
  }

  private buildObjectFromForm(): Record<string, unknown> {
    const out = deepCloneRecord(this.baseJson);
    const kind = this.outboundType().trim();
    out["type"] = kind;
    out["tag"] = this.tag().trim();

    if (GROUP_TYPES.has(kind.toLowerCase())) {
      out["outbounds"] = [...this.groupMembers()];
      if (kind.toLowerCase() === "selector") {
        const def = this.groupDefault().trim();
        if (def && this.groupMembers().includes(def)) {
          out["default"] = def;
        } else {
          delete out["default"];
        }
      } else if (kind.toLowerCase() === "urltest") {
        const url = this.groupUrl().trim();
        if (url) out["url"] = url;
        else delete out["url"];

        const interval = this.groupInterval().trim();
        if (interval) out["interval"] = interval;
        else delete out["interval"];

        const tol = Number(this.groupTolerance().trim());
        if (Number.isFinite(tol) && tol >= 0 && this.groupTolerance().trim() !== "") {
          out["tolerance"] = Math.round(tol);
        } else {
          delete out["tolerance"];
        }
      }
      return out;
    }

    if (BUILTIN_TYPES.has(kind.toLowerCase())) {
      const detourVal = this.detour().trim();
      if (detourVal) out["detour"] = detourVal;
      else delete out["detour"];
      return out;
    }

    // Proxy outbound common fields
    const serverVal = this.server().trim();
    if (serverVal) out["server"] = serverVal;
    else delete out["server"];

    const portRaw = this.serverPort().trim();
    if (portRaw !== "") {
      const portNum = Number(portRaw);
      if (Number.isInteger(portNum)) {
        out["server_port"] = portNum;
      }
    } else {
      delete out["server_port"];
    }

    const lower = kind.toLowerCase();
    if (lower === "vless") {
      out["uuid"] = this.uuid().trim();
      const flowVal = this.flow().trim();
      if (flowVal) out["flow"] = flowVal;
      else delete out["flow"];
    } else if (lower === "vmess") {
      out["uuid"] = this.uuid().trim();
      out["security"] = this.vmessSecurity().trim() || "auto";
      const alterNum = Number(this.vmessAlterId().trim());
      out["alter_id"] = Number.isInteger(alterNum) && alterNum >= 0 ? alterNum : 0;
    } else if (lower === "trojan" || lower === "hysteria2" || lower === "anytls") {
      out["password"] = this.password();
    } else if (lower === "shadowsocks") {
      out["method"] = this.ssMethod().trim();
      out["password"] = this.password();
    } else if (lower === "tuic") {
      out["uuid"] = this.uuid().trim();
      const pw = this.password();
      if (pw) out["password"] = pw;
      else delete out["password"];
      const cc = this.tuicCongestion().trim();
      if (cc) out["congestion_control"] = cc;
      else delete out["congestion_control"];
    } else if (lower === "socks" || lower === "http") {
      const user = this.username().trim();
      const pw = this.password();
      if (user) out["username"] = user;
      else delete out["username"];
      if (pw) out["password"] = pw;
      else delete out["password"];
    }

    // TLS
    if (TLS_TYPES.has(lower)) {
      const existingTls = asRecord(out["tls"]);
      if (this.tlsEnabled()) {
        const nextTls: Record<string, unknown> = existingTls ? deepCloneRecord(existingTls) : {};
        nextTls["enabled"] = true;
        const sni = this.tlsServerName().trim();
        if (sni) nextTls["server_name"] = sni;
        else delete nextTls["server_name"];
        if (this.tlsInsecure()) nextTls["insecure"] = true;
        else delete nextTls["insecure"];
        out["tls"] = nextTls;
      } else if (existingTls) {
        delete out["tls"];
      }
    }

    // Transport
    if (TRANSPORT_TYPES.has(lower)) {
      const trType = this.transportType().trim().toLowerCase();
      if (trType && trType !== "none") {
        const existingTr = asRecord(out["transport"]);
        const nextTr: Record<string, unknown> =
          existingTr && asString(existingTr["type"]).toLowerCase() === trType
            ? deepCloneRecord(existingTr)
            : { type: trType };
        nextTr["type"] = trType;

        if (trType === "grpc") {
          const svc = this.transportServiceName().trim();
          if (svc) nextTr["service_name"] = svc;
          else delete nextTr["service_name"];
        } else {
          const path = this.transportPath().trim();
          if (path) nextTr["path"] = path;
          else delete nextTr["path"];

          const host = this.transportHost().trim();
          if (trType === "ws") {
            const headers = asRecord(nextTr["headers"])
              ? deepCloneRecord(asRecord(nextTr["headers"]))
              : {};
            if (host) {
              headers["Host"] = host;
              nextTr["headers"] = headers;
            } else {
              delete headers["Host"];
              if (Object.keys(headers).length === 0) delete nextTr["headers"];
              else nextTr["headers"] = headers;
            }
          } else if (trType === "http") {
            if (host) nextTr["host"] = [host];
            else delete nextTr["host"];
          } else if (trType === "httpupgrade") {
            if (host) nextTr["host"] = host;
            else delete nextTr["host"];
          }
        }
        out["transport"] = nextTr;
      } else {
        delete out["transport"];
      }
    }

    const detourVal = this.detour().trim();
    if (detourVal) out["detour"] = detourVal;
    else delete out["detour"];

    return out;
  }

  setMode(mode: NodeEditorMode): void {
    if (this.editorMode() === mode) return;
    this.localError.set(null);

    if (mode === "json") {
      const obj = this.buildObjectFromForm();
      this.baseJson = obj;
      this.rawJsonText.set(JSON.stringify(obj, null, 2));
      this.editorMode.set("json");
      return;
    }

    // Switching json -> form
    const parsed = this.parseRawJson();
    if (!parsed) return;
    this.baseJson = parsed;
    this.hydrateFormFromObject(parsed);
    this.editorMode.set("form");
  }

  onTypeChange(nextType: string): void {
    this.localError.set(null);
    const prevType = this.outboundType();
    if (nextType === prevType) return;

    const currentTag = this.tag();
    if (!this.isEditMode()) {
      // Fresh template when creating a new outbound
      this.baseJson = defaultTemplateForType(nextType, currentTag);
      this.hydrateFormFromObject(this.baseJson);
    } else {
      this.outboundType.set(nextType);
    }
  }

  onInputSignal(setter: (v: string) => void, event: Event): void {
    this.localError.set(null);
    setter((event.target as HTMLInputElement | HTMLTextAreaElement).value);
  }

  onCheckboxSignal(setter: (v: boolean) => void, event: Event): void {
    this.localError.set(null);
    setter((event.target as HTMLInputElement).checked);
  }

  toggleShowPassword(): void {
    this.showPassword.update((v) => !v);
  }

  toggleJoinedGroup(groupTag: string): void {
    this.localError.set(null);
    this.joinedGroups.update((prev) =>
      prev.includes(groupTag) ? prev.filter((g) => g !== groupTag) : [...prev, groupTag]
    );
  }

  isJoinedGroup(groupTag: string): boolean {
    return this.joinedGroups().includes(groupTag);
  }

  toggleGroupMember(memberTag: string): void {
    this.localError.set(null);
    this.groupMembers.update((prev) => {
      if (prev.includes(memberTag)) {
        const next = prev.filter((m) => m !== memberTag);
        if (this.groupDefault() === memberTag) {
          this.groupDefault.set("");
        }
        return next;
      }
      return [...prev, memberTag];
    });
  }

  isGroupMemberSelected(memberTag: string): boolean {
    return this.groupMembers().includes(memberTag);
  }

  selectAllProxyMembers(): void {
    this.localError.set(null);
    const selfTag = this.tag().trim();
    const originalTag = this.editingOutbound()?.tag?.trim() ?? "";
    const proxies = this.profileOutbounds()
      .filter((ob) => ob.category === "proxy" && ob.tag && ob.tag !== selfTag && ob.tag !== originalTag)
      .map((ob) => ob.tag);
    if (proxies.length > 0) {
      this.groupMembers.set(proxies);
    }
  }

  clearGroupMembers(): void {
    this.localError.set(null);
    this.groupMembers.set([]);
    this.groupDefault.set("");
  }

  formatRawJson(): void {
    const parsed = this.parseRawJson();
    if (!parsed) return;
    this.rawJsonText.set(JSON.stringify(parsed, null, 2));
    this.localError.set(null);
  }

  onOpenInExternalEditor(): void {
    const tag = this.editingOutbound()?.tag;
    if (tag) {
      this.openExternalEditor.emit(tag);
    }
  }

  onCancel(): void {
    this.cancelled.emit();
  }

  onConfirm(): void {
    this.localError.set(null);
    let payloadObj: Record<string, unknown>;

    if (this.editorMode() === "json") {
      const parsed = this.parseRawJson();
      if (!parsed) return;
      payloadObj = parsed;
    } else {
      const err = this.validateForm();
      if (err) {
        this.localError.set(err);
        return;
      }
      payloadObj = this.buildObjectFromForm();
    }

    const finalTag = asString(payloadObj["tag"]).trim();
    const finalType = asString(payloadObj["type"]).trim();
    if (!finalTag) {
      this.localError.set(this.i18n.t("nodes.editor.errors.tagRequired"));
      return;
    }
    if (!finalType) {
      this.localError.set(this.i18n.t("nodes.editor.errors.typeRequired"));
      return;
    }

    const originalTag = this.editingOutbound()?.tag?.trim() ?? null;
    const dup = this.profileOutbounds().some(
      (ob) => ob.tag.trim() === finalTag && ob.tag.trim() !== originalTag
    );
    if (dup) {
      this.localError.set(this.i18n.t("nodes.editor.errors.tagExists"));
      return;
    }

    if (GROUP_TYPES.has(finalType.toLowerCase())) {
      const members = asStringArray(payloadObj["outbounds"]);
      if (members.length === 0) {
        this.localError.set(this.i18n.t("nodes.editor.errors.groupMembersRequired"));
        return;
      }
      if (members.includes(finalTag)) {
        this.localError.set(this.i18n.t("nodes.editor.errors.groupSelfRef"));
        return;
      }
    }

    const shouldSyncGroups =
      !GROUP_TYPES.has(finalType.toLowerCase()) && this.availableGroups().length > 0;

    this.submitted.emit({
      originalTag,
      outbound: payloadObj,
      joinGroups: shouldSyncGroups ? this.joinedGroups() : undefined
    });
  }

  private validateForm(): string | null {
    const tagVal = this.tag().trim();
    if (!tagVal) {
      return this.i18n.t("nodes.editor.errors.tagRequired");
    }

    const kind = this.outboundType().trim().toLowerCase();
    if (!kind) {
      return this.i18n.t("nodes.editor.errors.typeRequired");
    }

    if (GROUP_TYPES.has(kind)) {
      if (this.groupMembers().length === 0) {
        return this.i18n.t("nodes.editor.errors.groupMembersRequired");
      }
      if (this.groupMembers().includes(tagVal)) {
        return this.i18n.t("nodes.editor.errors.groupSelfRef");
      }
      return null;
    }

    if (BUILTIN_TYPES.has(kind)) {
      return null;
    }

    if (!this.server().trim()) {
      return this.i18n.t("nodes.editor.errors.serverRequired");
    }
    const portRaw = this.serverPort().trim();
    const portNum = Number(portRaw);
    if (!portRaw || !Number.isInteger(portNum) || portNum < 1 || portNum > 65535) {
      return this.i18n.t("nodes.editor.errors.invalidPort");
    }

    if ((kind === "vless" || kind === "vmess" || kind === "tuic") && !this.uuid().trim()) {
      return this.i18n.t("nodes.editor.errors.uuidRequired");
    }
    if ((kind === "trojan" || kind === "hysteria2" || kind === "anytls" || kind === "shadowsocks") && !this.password().trim()) {
      return this.i18n.t("nodes.editor.errors.passwordRequired");
    }

    return null;
  }

  private parseRawJson(): Record<string, unknown> | null {
    try {
      const parsed: unknown = JSON.parse(this.rawJsonText());
      if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) {
        this.localError.set(this.i18n.t("nodes.editor.errors.jsonMustBeObject"));
        return null;
      }
      return parsed as Record<string, unknown>;
    } catch (err: any) {
      const msg = err?.message ?? String(err);
      this.localError.set(this.i18n.t("nodes.editor.errors.invalidJson", { message: msg }));
      return null;
    }
  }

  private formatProtocolLabel(type: string): string {
    const map: Record<string, string> = {
      vless: "VLESS",
      vmess: "VMess",
      trojan: "Trojan",
      shadowsocks: "Shadowsocks",
      hysteria2: "Hysteria2",
      tuic: "TUIC",
      anytls: "AnyTLS",
      socks: "SOCKS5",
      http: "HTTP",
      selector: `Selector (${this.i18n.t("nodes.editor.typeGroupSelector")})`,
      urltest: `URLTest (${this.i18n.t("nodes.editor.typeGroupUrltest")})`,
      direct: `Direct (${this.i18n.t("nodes.editor.typeBuiltinDirect")})`,
      block: `Block (${this.i18n.t("nodes.editor.typeBuiltinBlock")})`
    };
    return map[type.toLowerCase()] ?? type;
  }
}
