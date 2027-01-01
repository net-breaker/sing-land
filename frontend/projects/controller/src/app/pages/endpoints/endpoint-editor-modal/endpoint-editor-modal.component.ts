import {
  ChangeDetectionStrategy,
  Component,
  computed,
  effect,
  inject,
  input,
  output,
  signal
} from "@angular/core";
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { I18nService } from "src/app/core/i18n/i18n.service";
import { TranslatePipe } from "src/app/core/i18n/translate.pipe";
import { NotificationProvider } from "src/app/core/provider/notification.provider";
import {
  DEFAULT_TAILSCALE_CONTROL_URL,
  DEFAULT_TAILSCALE_ROUTE_CIDRS,
  DEFAULT_WIREGUARD_MTU,
  EndpointType,
  EndpointsService,
  ManagedEndpoint,
  ParsedWireGuardConfDto,
  WireGuardPeerConfig,
  createDefaultTailscaleConfig,
  createDefaultWireGuardConfig
} from "src/app/core/service/endpoints.service";

export interface InitialWireGuardImport {
  parsed: ParsedWireGuardConfDto;
  filePath: string;
}
import { OutboundSummaryDto } from "src/app/core/service/rules.service";
import { UiIconComponent } from "src/app/shared/ui/ui-icon.component";
import { UiModalComponent } from "src/app/shared/ui/ui-modal.component";
import { SelectOption, UiSelectComponent } from "src/app/shared/ui/ui-select.component";
import { shouldShowEditorTunHint } from "../endpoint-tun-guide.util";

interface PeerDraft {
  uid: string;
  address: string;
  port: string;
  publicKey: string;
  preSharedKey: string;
  allowedIps: string;
  persistentKeepaliveInterval: string;
  reserved: string;
}

function splitList(raw: string): string[] {
  return raw
    .split(/[,，\n\r]+/)
    .map((s) => s.trim())
    .filter((s) => s.length > 0);
}

function parseReservedBytes(raw: string): number[] | null {
  const parts = splitList(raw);
  if (parts.length === 0) return [];
  if (parts.length !== 3) return null;
  const nums: number[] = [];
  for (const part of parts) {
    if (!/^\d+$/.test(part)) return null;
    const val = Number.parseInt(part, 10);
    if (val < 0 || val > 255) return null;
    nums.push(val);
  }
  return nums;
}

function extractConfBaseName(filePath: string): string {
  const fileName = filePath.split(/[\\/]/).pop() ?? "";
  return fileName.replace(/\.(conf|txt)$/i, "").trim();
}

function toSafeTagSlug(raw: string): string {
  return raw
    .trim()
    .toLowerCase()
    .replace(/[^a-z0-9_-]+/g, "-")
    .replace(/^-+|-+$/g, "")
    .slice(0, 32);
}

let peerSeq = 1;
function makePeerDraft(peer?: Partial<WireGuardPeerConfig>): PeerDraft {
  return {
    uid: `peer-${peerSeq++}`,
    address: peer?.address ?? "",
    port: String(peer?.port ?? 51820),
    publicKey: peer?.publicKey ?? "",
    preSharedKey: peer?.preSharedKey ?? "",
    allowedIps: (peer?.allowedIps ?? ["0.0.0.0/0", "::/0"]).join(", "),
    persistentKeepaliveInterval:
      peer?.persistentKeepaliveInterval && peer.persistentKeepaliveInterval > 0
        ? String(peer.persistentKeepaliveInterval)
        : "25",
    reserved: peer?.reserved && peer.reserved.length === 3 ? peer.reserved.join(", ") : ""
  };
}

@Component({
  selector: "app-endpoint-editor-modal",
  standalone: true,
  imports: [UiModalComponent, UiIconComponent, UiSelectComponent, TranslatePipe],
  templateUrl: "./endpoint-editor-modal.component.html",
  styleUrls: ["./endpoint-editor-modal.component.less"],
  changeDetection: ChangeDetectionStrategy.OnPush
})
export class EndpointEditorModalComponent {
  private readonly endpointsService = inject(EndpointsService);
  private readonly notificationProvider = inject(NotificationProvider);
  private readonly i18n = inject(I18nService);

  readonly open = input<boolean>(false);
  readonly editingEndpoint = input<ManagedEndpoint | null>(null);
  readonly initialType = input<EndpointType>("tailscale");
  readonly initialWgImport = input<InitialWireGuardImport | null>(null);
  readonly existingTags = input<string[]>([]);
  readonly outbounds = input<OutboundSummaryDto[]>([]);
  readonly saving = input<boolean>(false);
  readonly tunEnabled = input<boolean>(true);
  readonly proxySettingsLoaded = input<boolean>(false);

  readonly submitted = output<ManagedEndpoint>();
  readonly cancelled = output<void>();

  readonly isEdit = computed(() => this.editingEndpoint() !== null);
  readonly modalTitle = computed(() =>
    this.isEdit() ? this.i18n.t("endpoints.form.editTitle") : this.i18n.t("endpoints.form.addTitle")
  );
  readonly showUserspaceTunHint = computed(() =>
    shouldShowEditorTunHint({
      proxySettingsLoaded: this.proxySettingsLoaded(),
      tunEnabled: this.tunEnabled(),
      endpointEnabled: this.enabled(),
      systemInterface:
        this.endpointType() === "tailscale" ? this.tsSystemInterface() : this.wgSystem()
    })
  );

  // Common state
  readonly endpointType = signal<EndpointType>("tailscale");
  readonly tag = signal("");
  readonly tagManuallyEdited = signal(false);
  readonly lastAutoRemark = signal<string | null>(null);
  readonly advancedOpen = signal(false);
  readonly remark = signal("");
  readonly enabled = signal(true);
  readonly detourMode = signal<string>("");
  readonly customDetour = signal("");
  readonly autoRoute = signal(true);
  readonly routeCidrs = signal("");

  // Tailscale state
  readonly tsControlUrl = signal(DEFAULT_TAILSCALE_CONTROL_URL);
  readonly tsAuthKey = signal("");
  readonly tsAuthKeyVisible = signal(false);
  readonly tsHostname = signal("");
  readonly tsMagicDnsEnabled = signal(true);
  readonly tsMagicDnsDomains = signal(".ts.net");
  readonly tsAcceptRoutes = signal(true);
  readonly tsExitNode = signal("");
  readonly tsExitNodeAllowLan = signal(false);
  readonly tsAdvertiseRoutes = signal("");
  readonly tsAdvertiseExitNode = signal(false);
  readonly tsEphemeral = signal(false);
  readonly tsSystemInterface = signal(false);
  readonly tsSystemInterfaceName = signal("");
  readonly tsSystemInterfaceMtu = signal("0");
  readonly tsAcceptDefaultResolvers = signal(false);
  readonly tsUdpTimeout = signal("");

  // WireGuard state
  readonly wgAddress = signal("10.0.0.2/32");
  readonly wgPrivateKey = signal("");
  readonly wgPrivateKeyVisible = signal(false);
  readonly wgGeneratedPublicKey = signal<string | null>(null);
  readonly wgGeneratingKeypair = signal(false);
  readonly wgCopiedPublicKey = signal(false);
  readonly wgMtu = signal(String(DEFAULT_WIREGUARD_MTU));
  readonly wgListenPort = signal("0");
  readonly wgSystem = signal(false);
  readonly wgName = signal("");
  readonly wgUdpTimeout = signal("");
  readonly wgPeers = signal<PeerDraft[]>([makePeerDraft()]);

  // WireGuard .conf import state
  readonly importingConf = signal(false);

  // Validation error
  readonly validationError = signal<string | null>(null);

  readonly isOfficialTailscale = computed(
    () =>
      this.tsControlUrl().trim() === "" ||
      this.tsControlUrl().trim().replace(/\/+$/, "") === DEFAULT_TAILSCALE_CONTROL_URL
  );

  readonly detourSelectOptions = computed<SelectOption[]>(() => [
    { value: "", label: this.i18n.t("endpoints.form.detourNone") },
    ...this.outbounds().map((ob) => ({
      value: ob.tag,
      label: ob.tag,
      hint: ob.outboundType
    })),
    { value: "__custom__", label: this.i18n.t("endpoints.form.detourCustom") }
  ]);

  constructor() {
    effect(() => {
      const isOpen = this.open();
      if (!isOpen) return;

      const editing = this.editingEndpoint();
      this.validationError.set(null);
      this.advancedOpen.set(false);
      this.tagManuallyEdited.set(false);
      this.lastAutoRemark.set(null);
      this.wgGeneratedPublicKey.set(null);
      this.wgCopiedPublicKey.set(false);
      this.tsAuthKeyVisible.set(false);
      this.wgPrivateKeyVisible.set(false);

      if (editing) {
        this.loadFromEndpoint(editing);
      } else {
        const wgImport = this.initialWgImport();
        if (wgImport) {
          this.resetForType("wireguard");
          this.applyParsedWireGuardConf(wgImport.parsed, wgImport.filePath);
        } else {
          this.resetForType(this.initialType());
        }
      }
    });
  }

  onTypeSwitch(nextType: EndpointType): void {
    if (this.isEdit() || this.endpointType() === nextType) return;
    this.resetForType(nextType);
    this.validationError.set(null);
  }

  onTagInput(value: string): void {
    this.tag.set(value);
    this.tagManuallyEdited.set(true);
  }

  onAdvancedToggle(event: Event): void {
    const el = event.target as HTMLDetailsElement | null;
    if (el) {
      this.advancedOpen.set(el.open);
    }
  }

  setOfficialTailscaleUrl(): void {
    this.tsControlUrl.set(DEFAULT_TAILSCALE_CONTROL_URL);
  }

  async onPickWgConfFile(): Promise<void> {
    if (this.importingConf()) return;
    try {
      const selected = await open({
        multiple: false,
        filters: [{ name: "WireGuard Config", extensions: ["conf", "txt"] }]
      });
      if (!selected || Array.isArray(selected)) return;

      this.importingConf.set(true);
      this.validationError.set(null);
      const raw = await invoke<string>("read_wireguard_conf_file", { path: selected });
      const parsed = await this.endpointsService.parseWireGuardConf(raw);
      this.applyParsedWireGuardConf(parsed, selected);
      this.notificationProvider.notification(
        this.i18n.t("endpoints.notify.importSuccessTitle"),
        this.i18n.t("endpoints.notify.importSuccessBody")
      );
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      this.validationError.set(msg);
      this.notificationProvider.notification(
        this.i18n.t("endpoints.notify.importFailedTitle"),
        msg
      );
    } finally {
      this.importingConf.set(false);
    }
  }

  private applyParsedWireGuardConf(parsed: ParsedWireGuardConfDto, filePath: string): void {
    this.wgAddress.set(parsed.address.join(", "));
    this.wgPrivateKey.set(parsed.privateKey);
    this.wgMtu.set(String(parsed.mtu || DEFAULT_WIREGUARD_MTU));
    this.wgListenPort.set(String(parsed.listenPort || 0));
    this.wgPeers.set(parsed.peers.map((p) => makePeerDraft(p)));
    if (parsed.suggestedRouteCidrs.length > 0) {
      this.routeCidrs.set(parsed.suggestedRouteCidrs.join(", "));
      this.autoRoute.set(true);
    }
    const baseName = extractConfBaseName(filePath);
    if (baseName) {
      const currentRemark = this.remark().trim();
      if (!currentRemark || currentRemark === this.lastAutoRemark()) {
        this.remark.set(baseName);
        this.lastAutoRemark.set(baseName);
      }
      if (!this.isEdit() && !this.tagManuallyEdited()) {
        const slug = toSafeTagSlug(baseName);
        if (slug) {
          const preferred = slug.startsWith("wg") ? slug : `wg-${slug}`;
          this.tag.set(this.suggestUniqueTagFromBase(preferred));
        }
      }
    }
    if (!this.tag().trim()) {
      this.tag.set(this.suggestUniqueTag("wg"));
    }
  }

  async onGenerateKeypair(): Promise<void> {
    this.wgGeneratingKeypair.set(true);
    try {
      const kp = await this.endpointsService.generateWireGuardKeypair();
      this.wgPrivateKey.set(kp.privateKey);
      this.wgGeneratedPublicKey.set(kp.publicKey);
      this.wgCopiedPublicKey.set(false);
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      this.notificationProvider.notification(
        this.i18n.t("endpoints.notify.keypairFailedTitle"),
        msg
      );
    } finally {
      this.wgGeneratingKeypair.set(false);
    }
  }

  async copyGeneratedPublicKey(): Promise<void> {
    const pub = this.wgGeneratedPublicKey();
    if (!pub) return;
    try {
      await navigator.clipboard.writeText(pub);
      this.wgCopiedPublicKey.set(true);
      setTimeout(() => this.wgCopiedPublicKey.set(false), 1800);
    } catch {
      // ignore clipboard errors
    }
  }

  addPeer(): void {
    this.wgPeers.update((list) => [...list, makePeerDraft()]);
  }

  removePeer(uid: string): void {
    this.wgPeers.update((list) => (list.length > 1 ? list.filter((p) => p.uid !== uid) : list));
  }

  updatePeerField(uid: string, field: keyof Omit<PeerDraft, "uid">, value: string): void {
    this.wgPeers.update((list) =>
      list.map((p) => (p.uid === uid ? { ...p, [field]: value } : p))
    );
  }

  onDetourSelectChange(value: string): void {
    this.detourMode.set(value);
    if (value !== "__custom__") {
      this.customDetour.set("");
    }
  }

  onCancel(): void {
    this.cancelled.emit();
  }

  onConfirm(): void {
    const built = this.buildAndValidate();
    if (!built) return;
    this.submitted.emit(built);
  }

  private buildAndValidate(): ManagedEndpoint | null {
    const editing = this.editingEndpoint();
    let tag = this.tag().trim();
    if (!tag) {
      tag =
        editing?.tag ??
        this.suggestUniqueTag(this.endpointType() === "tailscale" ? "ts" : "wg");
      this.tag.set(tag);
    }
    if (/\s/.test(tag)) {
      this.advancedOpen.set(true);
      this.validationError.set(this.i18n.t("endpoints.form.errors.tagRequired"));
      return null;
    }

    const editingTagLower = editing?.tag.toLowerCase();
    const isDup = this.existingTags().some(
      (existing) =>
        existing.toLowerCase() === tag.toLowerCase() && existing.toLowerCase() !== editingTagLower
    );
    if (isDup) {
      this.advancedOpen.set(true);
      this.validationError.set(this.i18n.t("endpoints.form.errors.tagDuplicate"));
      return null;
    }

    const resolvedDetour =
      this.detourMode() === "__custom__" ? this.customDetour().trim() : this.detourMode().trim();

    const id = editing?.id ?? `ep-${this.endpointType()}-${Date.now()}`;
    const routeCidrs = splitList(this.routeCidrs());

    if (this.endpointType() === "tailscale") {
      const controlUrl = this.tsControlUrl().trim() || DEFAULT_TAILSCALE_CONTROL_URL;
      if (!/^https?:\/\/\S+/i.test(controlUrl)) {
        this.validationError.set(this.i18n.t("endpoints.form.errors.controlUrlInvalid"));
        return null;
      }

      const sysMtu = Number.parseInt(this.tsSystemInterfaceMtu().trim() || "0", 10);
      if (Number.isNaN(sysMtu) || (sysMtu !== 0 && (sysMtu < 1280 || sysMtu > 65535))) {
        this.advancedOpen.set(true);
        this.validationError.set(this.i18n.t("endpoints.form.errors.wgMtuInvalid"));
        return null;
      }

      this.validationError.set(null);
      return {
        id,
        enabled: this.enabled(),
        tag,
        endpointType: "tailscale",
        remark: this.remark().trim(),
        detour: resolvedDetour,
        autoRoute: this.autoRoute(),
        routeCidrs,
        tailscale: {
          authKey: this.tsAuthKey().trim(),
          controlUrl,
          hostname: this.tsHostname().trim(),
          ephemeral: this.tsEphemeral(),
          acceptRoutes: this.tsAcceptRoutes(),
          exitNode: this.tsExitNode().trim(),
          exitNodeAllowLanAccess: this.tsExitNodeAllowLan(),
          advertiseRoutes: splitList(this.tsAdvertiseRoutes()),
          advertiseExitNode: this.tsAdvertiseExitNode(),
          systemInterface: this.tsSystemInterface(),
          systemInterfaceName: this.tsSystemInterfaceName().trim(),
          systemInterfaceMtu: sysMtu,
          magicDnsEnabled: this.tsMagicDnsEnabled(),
          magicDnsDomains: splitList(this.tsMagicDnsDomains()),
          acceptDefaultResolvers: this.tsAcceptDefaultResolvers(),
          udpTimeout: this.tsUdpTimeout().trim()
        }
      };
    }

    // WireGuard validation
    const addresses = splitList(this.wgAddress());
    if (addresses.length === 0) {
      this.validationError.set(this.i18n.t("endpoints.form.errors.wgAddressRequired"));
      return null;
    }

    const privateKey = this.wgPrivateKey().trim();
    if (!privateKey) {
      this.validationError.set(this.i18n.t("endpoints.form.errors.wgPrivateKeyRequired"));
      return null;
    }

    const mtu = Number.parseInt(this.wgMtu().trim() || String(DEFAULT_WIREGUARD_MTU), 10);
    if (Number.isNaN(mtu) || mtu < 1280 || mtu > 65535) {
      this.validationError.set(this.i18n.t("endpoints.form.errors.wgMtuInvalid"));
      return null;
    }

    const listenPort = Number.parseInt(this.wgListenPort().trim() || "0", 10);
    const safeListenPort =
      Number.isNaN(listenPort) || listenPort < 0 || listenPort > 65535 ? 0 : listenPort;

    const peerDrafts = this.wgPeers();
    if (peerDrafts.length === 0) {
      this.validationError.set(this.i18n.t("endpoints.form.errors.wgPeerRequired"));
      return null;
    }

    const peers: WireGuardPeerConfig[] = [];
    for (const draft of peerDrafts) {
      const addr = draft.address.trim();
      const port = Number.parseInt(draft.port.trim(), 10);
      const pub = draft.publicKey.trim();
      if (!addr || Number.isNaN(port) || port < 1 || port > 65535 || !pub) {
        this.validationError.set(this.i18n.t("endpoints.form.errors.wgPeerInvalid"));
        return null;
      }
      const reserved = parseReservedBytes(draft.reserved);
      if (reserved === null) {
        this.validationError.set(this.i18n.t("endpoints.form.errors.wgReservedInvalid"));
        return null;
      }
      const keepalive = Number.parseInt(draft.persistentKeepaliveInterval.trim() || "0", 10);
      peers.push({
        address: addr,
        port,
        publicKey: pub,
        preSharedKey: draft.preSharedKey.trim(),
        allowedIps: splitList(draft.allowedIps),
        persistentKeepaliveInterval: Number.isNaN(keepalive) || keepalive < 0 ? 0 : keepalive,
        reserved
      });
    }

    this.validationError.set(null);
    return {
      id,
      enabled: this.enabled(),
      tag,
      endpointType: "wireguard",
      remark: this.remark().trim(),
      detour: resolvedDetour,
      autoRoute: this.autoRoute(),
      routeCidrs,
      wireguard: {
        system: this.wgSystem(),
        name: this.wgName().trim(),
        mtu,
        address: addresses,
        privateKey,
        listenPort: safeListenPort,
        peers,
        udpTimeout: this.wgUdpTimeout().trim()
      }
    };
  }

  private resetForType(type: EndpointType): void {
    this.endpointType.set(type);
    this.tag.set(this.suggestUniqueTag(type === "tailscale" ? "ts" : "wg"));
    this.tagManuallyEdited.set(false);
    this.lastAutoRemark.set(null);
    this.remark.set("");
    this.enabled.set(true);
    this.detourMode.set("");
    this.customDetour.set("");

    if (type === "tailscale") {
      const ts = createDefaultTailscaleConfig();
      this.autoRoute.set(true);
      this.routeCidrs.set(DEFAULT_TAILSCALE_ROUTE_CIDRS.join(", "));
      this.tsControlUrl.set(ts.controlUrl);
      this.tsAuthKey.set(ts.authKey);
      this.tsHostname.set(ts.hostname);
      this.tsMagicDnsEnabled.set(ts.magicDnsEnabled);
      this.tsMagicDnsDomains.set(ts.magicDnsDomains.join(", "));
      this.tsAcceptRoutes.set(ts.acceptRoutes);
      this.tsExitNode.set(ts.exitNode);
      this.tsExitNodeAllowLan.set(ts.exitNodeAllowLanAccess);
      this.tsAdvertiseRoutes.set("");
      this.tsAdvertiseExitNode.set(false);
      this.tsEphemeral.set(false);
      this.tsSystemInterface.set(false);
      this.tsSystemInterfaceName.set("");
      this.tsSystemInterfaceMtu.set("0");
      this.tsAcceptDefaultResolvers.set(false);
      this.tsUdpTimeout.set("");
    } else {
      const wg = createDefaultWireGuardConfig();
      this.autoRoute.set(false);
      this.routeCidrs.set("");
      this.wgAddress.set(wg.address.join(", "));
      this.wgPrivateKey.set("");
      this.wgMtu.set(String(wg.mtu));
      this.wgListenPort.set("0");
      this.wgSystem.set(false);
      this.wgName.set("");
      this.wgUdpTimeout.set("");
      this.wgPeers.set([makePeerDraft()]);
    }
  }

  private loadFromEndpoint(ep: ManagedEndpoint): void {
    this.endpointType.set(ep.endpointType);
    this.tag.set(ep.tag);
    this.remark.set(ep.remark ?? "");
    this.enabled.set(ep.enabled);
    this.autoRoute.set(ep.autoRoute);
    this.routeCidrs.set((ep.routeCidrs ?? []).join(", "));

    const detour = ep.detour?.trim() ?? "";
    const hasOutboundOption = this.outbounds().some((o) => o.tag === detour);
    if (!detour) {
      this.detourMode.set("");
      this.customDetour.set("");
    } else if (hasOutboundOption) {
      this.detourMode.set(detour);
      this.customDetour.set("");
    } else {
      this.detourMode.set("__custom__");
      this.customDetour.set(detour);
    }

    if (ep.endpointType === "tailscale") {
      const ts = ep.tailscale ?? createDefaultTailscaleConfig();
      this.tsControlUrl.set(ts.controlUrl || DEFAULT_TAILSCALE_CONTROL_URL);
      this.tsAuthKey.set(ts.authKey ?? "");
      this.tsHostname.set(ts.hostname ?? "");
      this.tsMagicDnsEnabled.set(ts.magicDnsEnabled);
      this.tsMagicDnsDomains.set((ts.magicDnsDomains ?? []).join(", "));
      this.tsAcceptRoutes.set(ts.acceptRoutes);
      this.tsExitNode.set(ts.exitNode ?? "");
      this.tsExitNodeAllowLan.set(ts.exitNodeAllowLanAccess);
      this.tsAdvertiseRoutes.set((ts.advertiseRoutes ?? []).join(", "));
      this.tsAdvertiseExitNode.set(ts.advertiseExitNode);
      this.tsEphemeral.set(ts.ephemeral);
      this.tsSystemInterface.set(ts.systemInterface);
      this.tsSystemInterfaceName.set(ts.systemInterfaceName ?? "");
      this.tsSystemInterfaceMtu.set(String(ts.systemInterfaceMtu ?? 0));
      this.tsAcceptDefaultResolvers.set(ts.acceptDefaultResolvers);
      this.tsUdpTimeout.set(ts.udpTimeout ?? "");
    } else {
      const wg = ep.wireguard ?? createDefaultWireGuardConfig();
      this.wgAddress.set((wg.address ?? []).join(", "));
      this.wgPrivateKey.set(wg.privateKey ?? "");
      this.wgMtu.set(String(wg.mtu || DEFAULT_WIREGUARD_MTU));
      this.wgListenPort.set(String(wg.listenPort ?? 0));
      this.wgSystem.set(wg.system);
      this.wgName.set(wg.name ?? "");
      this.wgUdpTimeout.set(wg.udpTimeout ?? "");
      this.wgPeers.set(
        wg.peers && wg.peers.length > 0 ? wg.peers.map((p) => makePeerDraft(p)) : [makePeerDraft()]
      );
    }
  }

  private suggestUniqueTag(prefix: string): string {
    return this.suggestUniqueTagFromBase(`${prefix}-ep`);
  }

  private suggestUniqueTagFromBase(base: string): string {
    const existingLower = new Set(this.existingTags().map((t) => t.toLowerCase()));
    if (!existingLower.has(base.toLowerCase())) return base;
    for (let i = 2; i < 100; i++) {
      const candidate = `${base}-${i}`;
      if (!existingLower.has(candidate.toLowerCase())) return candidate;
    }
    return `${base}-${Date.now() % 10000}`;
  }
}
