import { ChangeDetectionStrategy, Component, OnInit, computed, inject, signal } from "@angular/core";
import { RouterLink } from "@angular/router";
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { openUrl } from "@tauri-apps/plugin-opener";
import { I18nService } from "src/app/core/i18n/i18n.service";
import { TranslatePipe } from "src/app/core/i18n/translate.pipe";
import { NotificationProvider } from "src/app/core/provider/notification.provider";
import { CustomHostsService } from "src/app/core/service/custom-hosts.service";
import {
  DEFAULT_TAILSCALE_CONTROL_URL,
  EndpointRuntimeHint,
  EndpointType,
  EndpointsService,
  ManagedEndpoint,
  ProfileEndpointDto,
  WireGuardEndpointConfig
} from "src/app/core/service/endpoints.service";
import { ProfilesService } from "src/app/core/service/profiles.service";
import { ProxySettingsService } from "src/app/core/service/proxy-settings.service";
import { ContextMenuItem, UiContextMenuComponent } from "src/app/shared/ui/ui-context-menu.component";
import { UiIconComponent } from "src/app/shared/ui/ui-icon.component";
import { UiModalComponent } from "src/app/shared/ui/ui-modal.component";
import { UiTooltipDirective } from "@singland/shared";
import {
  EndpointEditorModalComponent,
  InitialWireGuardImport
} from "./endpoint-editor-modal/endpoint-editor-modal.component";
import { EndpointProbeModalComponent } from "./endpoint-probe-modal/endpoint-probe-modal.component";
import { isUserspaceManagedEndpoint, shouldShowTunGuide } from "./endpoint-tun-guide.util";
import { WgExportModalComponent } from "./wg-export-modal/wg-export-modal.component";

type TypeFilter = "all" | "tailscale" | "wireguard";

export interface EndpointCardView {
  key: string;
  source: "managed" | "profile";
  tag: string;
  endpointType: string;
  remark: string;
  enabled: boolean;
  overriddenByManaged: boolean;
  systemInterface: boolean;
  detour: string;
  autoRoute: boolean;
  routeCidrs: string[];
  // Tailscale details
  controlUrl: string;
  hostname: string;
  exitNode: string;
  // WireGuard details
  addresses: string[];
  peersCount: number;
  primaryPeer: string;
  mtu: number;
  // Live runtime hint
  runtimeHint?: EndpointRuntimeHint;
  // Original managed ref (if managed)
  managed?: ManagedEndpoint;
}

@Component({
  selector: "app-endpoints",
  standalone: true,
  imports: [
    RouterLink,
    UiContextMenuComponent,
    UiIconComponent,
    UiModalComponent,
    UiTooltipDirective,
    EndpointEditorModalComponent,
    EndpointProbeModalComponent,
    WgExportModalComponent,
    TranslatePipe
  ],
  templateUrl: "./endpoints.component.html",
  styleUrls: ["./endpoints.component.less"],
  changeDetection: ChangeDetectionStrategy.OnPush
})
export class EndpointsComponent implements OnInit {
  readonly endpointsService = inject(EndpointsService);
  readonly customHostsService = inject(CustomHostsService);
  readonly proxySettingsService = inject(ProxySettingsService);
  private readonly profilesService = inject(ProfilesService);
  private readonly notificationProvider = inject(NotificationProvider);
  private readonly i18n = inject(I18nService);

  readonly typeFilter = signal<TypeFilter>("all");
  readonly searchQuery = signal<string>("");

  // TUN mode guidance state
  readonly tunGuideDismissed = signal(false);
  readonly enablingTun = signal(false);

  // Editor modal state
  readonly editorOpen = signal(false);
  readonly editingEndpoint = signal<ManagedEndpoint | null>(null);
  readonly editorInitialType = signal<EndpointType>("tailscale");
  readonly editorInitialWgImport = signal<InitialWireGuardImport | null>(null);
  readonly importingConf = signal(false);

  // WireGuard export modal state
  readonly exportModalOpen = signal(false);
  readonly exportTag = signal("");
  readonly exportWgConfig = signal<WireGuardEndpointConfig | null>(null);

  // Diagnostics modal state
  readonly probeTargetCard = signal<EndpointCardView | null>(null);

  // Card overflow context menu state
  readonly cardMenuOpen = signal(false);
  readonly cardMenuX = signal(0);
  readonly cardMenuY = signal(0);
  readonly cardMenuEndpoint = signal<ManagedEndpoint | null>(null);

  readonly cardMenuItems = computed<ContextMenuItem[]>(() => {
    const ep = this.cardMenuEndpoint();
    if (!ep) return [];
    const items: ContextMenuItem[] = [];
    if (ep.endpointType === "wireguard" && ep.wireguard) {
      items.push({
        key: "export",
        label: this.i18n.t("endpoints.actions.exportWg"),
        icon: "download"
      });
    }
    if (ep.endpointType === "tailscale") {
      items.push({
        key: "reset",
        label: this.i18n.t("endpoints.actions.resetState"),
        icon: "refresh",
        disabled: this.endpointsService.applying()
      });
    }
    items.push({
      key: "delete",
      label: this.i18n.t("endpoints.actions.delete"),
      icon: "trash",
      danger: true,
      dividerBefore: items.length > 0,
      disabled: this.endpointsService.applying()
    });
    return items;
  });

  // Confirm modals
  readonly deleteTarget = signal<ManagedEndpoint | null>(null);
  readonly resetTarget = signal<ManagedEndpoint | null>(null);

  // Copy feedback keyed by card key
  readonly copiedAuthKey = signal<string | null>(null);

  readonly headerApplying = computed(
    () => this.endpointsService.applying() || this.proxySettingsService.applying()
  );

  readonly headerSavedFeedback = computed(
    () => this.endpointsService.savedFeedback() || this.proxySettingsService.savedFeedback()
  );

  readonly pageErrorMessage = computed(
    () => this.endpointsService.errorMessage() ?? this.proxySettingsService.errorMessage()
  );

  readonly showTunGuide = computed(() =>
    shouldShowTunGuide({
      proxySettingsLoaded: this.proxySettingsService.loaded(),
      tunEnabled: this.proxySettingsService.tunEnabled(),
      hasActiveUserspaceEndpoint: this.endpointsService.hasActiveUserspaceEndpoint(),
      dismissed: this.tunGuideDismissed()
    })
  );

  readonly tunGuideDescriptionKey = computed(() =>
    this.proxySettingsService.systemProxy()
      ? "endpoints.tunGuide.descWithSystemProxy"
      : "endpoints.tunGuide.desc"
  );

  readonly existingManagedTags = computed(() =>
    this.endpointsService.managedEndpoints().map((ep) => ep.tag)
  );

  readonly allCards = computed<EndpointCardView[]>(() => {
    const managed = this.endpointsService.managedEndpoints();
    const profile = this.endpointsService.profileEndpoints();
    const cards: EndpointCardView[] = [];

    for (const ep of managed) {
      const ts = ep.tailscale;
      const wg = ep.wireguard;
      const controlUrl = ts?.controlUrl?.trim() || DEFAULT_TAILSCALE_CONTROL_URL;
      const primaryPeerObj = wg?.peers?.[0];
      const primaryPeer = primaryPeerObj
        ? `${primaryPeerObj.address}:${primaryPeerObj.port}`
        : "";

      cards.push({
        key: `managed:${ep.id}`,
        source: "managed",
        tag: ep.tag,
        endpointType: ep.endpointType,
        remark: ep.remark,
        enabled: ep.enabled,
        overriddenByManaged: false,
        systemInterface:
          ep.endpointType === "tailscale"
            ? Boolean(ts?.systemInterface)
            : Boolean(wg?.system),
        detour: ep.detour,
        autoRoute: ep.autoRoute,
        routeCidrs: ep.routeCidrs ?? [],
        controlUrl,
        hostname: ts?.hostname ?? "",
        exitNode: ts?.exitNode ?? "",
        addresses: wg?.address ?? [],
        peersCount: wg?.peers?.length ?? 0,
        primaryPeer,
        mtu: wg?.mtu ?? 0,
        runtimeHint: ep.enabled
          ? this.endpointsService.getRuntimeHintForTag(ep.tag, ep.endpointType)
          : undefined,
        managed: ep
      });
    }

    for (const ep of profile) {
      cards.push(this.mapProfileEndpoint(ep));
    }

    return cards;
  });

  readonly filteredCards = computed(() => {
    const filter = this.typeFilter();
    const q = this.searchQuery().trim().toLowerCase();

    return this.allCards().filter((card) => {
      if (filter !== "all" && card.endpointType !== filter) {
        return false;
      }
      if (!q) return true;
      return (
        card.tag.toLowerCase().includes(q) ||
        card.remark.toLowerCase().includes(q) ||
        card.endpointType.toLowerCase().includes(q) ||
        card.controlUrl.toLowerCase().includes(q) ||
        card.hostname.toLowerCase().includes(q) ||
        card.primaryPeer.toLowerCase().includes(q) ||
        card.addresses.some((a) => a.toLowerCase().includes(q)) ||
        card.routeCidrs.some((c) => c.toLowerCase().includes(q))
      );
    });
  });

  readonly hasAnyEndpoints = computed(() => this.allCards().length > 0);
  readonly totalCount = computed(() => this.allCards().length);

  ngOnInit(): void {
    void this.proxySettingsService.load();
  }

  openProbeModal(card: EndpointCardView): void {
    this.probeTargetCard.set(card);
  }

  closeProbeModal(): void {
    this.probeTargetCard.set(null);
  }

  openCardMenu(ep: ManagedEndpoint, event: MouseEvent): void {
    event.stopPropagation();
    const target = event.currentTarget as HTMLElement | null;
    const rect = target?.getBoundingClientRect();
    this.cardMenuEndpoint.set(ep);
    this.cardMenuX.set(rect ? rect.right - 188 : event.clientX);
    this.cardMenuY.set(rect ? rect.bottom + 6 : event.clientY);
    this.cardMenuOpen.set(true);
  }

  closeCardMenu(): void {
    this.cardMenuOpen.set(false);
  }

  onCardMenuSelect(key: string): void {
    const ep = this.cardMenuEndpoint();
    if (!ep) return;
    if (key === "export" && ep.wireguard) {
      this.openExportWgModal(ep.tag, ep.wireguard);
    } else if (key === "reset") {
      this.requestResetState(ep);
    } else if (key === "delete") {
      this.requestDelete(ep);
    }
  }

  openExportWgModal(tag: string, config: WireGuardEndpointConfig): void {
    this.exportTag.set(tag);
    this.exportWgConfig.set(config);
    this.exportModalOpen.set(true);
  }

  closeExportWgModal(): void {
    this.exportModalOpen.set(false);
  }

  async enableTunMode(): Promise<void> {
    if (this.enablingTun() || this.proxySettingsService.applying()) {
      return;
    }
    this.enablingTun.set(true);
    try {
      await this.proxySettingsService.setTunEnabled(true);
    } finally {
      this.enablingTun.set(false);
    }
  }

  dismissTunGuide(): void {
    this.tunGuideDismissed.set(true);
  }

  setTypeFilter(filter: TypeFilter): void {
    this.typeFilter.set(filter);
  }

  onSearchInput(event: Event): void {
    this.searchQuery.set((event.target as HTMLInputElement).value);
  }

  clearSearch(): void {
    this.searchQuery.set("");
  }

  clearFilters(): void {
    this.searchQuery.set("");
    this.typeFilter.set("all");
  }

  openAddModal(type: EndpointType): void {
    this.editingEndpoint.set(null);
    this.editorInitialWgImport.set(null);
    this.editorInitialType.set(type);
    this.editorOpen.set(true);
  }

  openEditModal(ep: ManagedEndpoint): void {
    this.editingEndpoint.set(ep);
    this.editorInitialWgImport.set(null);
    this.editorInitialType.set(ep.endpointType);
    this.editorOpen.set(true);
  }

  async onQuickImportWgConf(): Promise<void> {
    if (this.importingConf()) return;
    try {
      const selected = await open({
        multiple: false,
        filters: [{ name: "WireGuard Config", extensions: ["conf", "txt"] }]
      });
      if (!selected || Array.isArray(selected)) return;

      this.importingConf.set(true);
      const raw = await invoke<string>("read_wireguard_conf_file", { path: selected });
      const parsed = await this.endpointsService.parseWireGuardConf(raw);
      this.editingEndpoint.set(null);
      this.editorInitialType.set("wireguard");
      this.editorInitialWgImport.set({ parsed, filePath: selected });
      this.editorOpen.set(true);
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      this.notificationProvider.notification(
        this.i18n.t("endpoints.notify.importFailedTitle"),
        msg
      );
    } finally {
      this.importingConf.set(false);
    }
  }

  closeEditorModal(): void {
    this.editorOpen.set(false);
    this.editorInitialWgImport.set(null);
  }

  async onEditorSubmit(endpoint: ManagedEndpoint): Promise<void> {
    const ok = this.editingEndpoint()
      ? await this.endpointsService.updateEndpoint(endpoint)
      : await this.endpointsService.addEndpoint(endpoint);
    if (ok) {
      this.editorOpen.set(false);
      if (
        endpoint.enabled &&
        isUserspaceManagedEndpoint(endpoint) &&
        !this.proxySettingsService.tunEnabled()
      ) {
        this.tunGuideDismissed.set(false);
      }
    }
  }

  async onToggleEnabled(ep: ManagedEndpoint, event: Event): Promise<void> {
    const checked = (event.target as HTMLInputElement).checked;
    const ok = await this.endpointsService.toggleEndpoint(ep.id, checked);
    if (
      ok &&
      checked &&
      isUserspaceManagedEndpoint(ep) &&
      !this.proxySettingsService.tunEnabled()
    ) {
      this.tunGuideDismissed.set(false);
    }
  }

  requestDelete(ep: ManagedEndpoint): void {
    this.deleteTarget.set(ep);
  }

  cancelDelete(): void {
    this.deleteTarget.set(null);
  }

  async confirmDelete(): Promise<void> {
    const target = this.deleteTarget();
    if (!target) return;
    const ok = await this.endpointsService.deleteEndpoint(target.id);
    if (ok) {
      this.deleteTarget.set(null);
    }
  }

  requestResetState(ep: ManagedEndpoint): void {
    this.resetTarget.set(ep);
  }

  cancelResetState(): void {
    this.resetTarget.set(null);
  }

  async confirmResetState(): Promise<void> {
    const target = this.resetTarget();
    if (!target) return;
    const ok = await this.endpointsService.clearTailscaleState(target.id);
    if (ok) {
      this.resetTarget.set(null);
    }
  }

  openAuthUrl(url: string): void {
    openUrl(url).catch(() => {
      window.open(url, "_blank", "noopener,noreferrer");
    });
  }

  async copyAuthUrl(cardKey: string, url: string): Promise<void> {
    try {
      await navigator.clipboard.writeText(url);
      this.copiedAuthKey.set(cardKey);
      setTimeout(() => {
        if (this.copiedAuthKey() === cardKey) {
          this.copiedAuthKey.set(null);
        }
      }, 1800);
    } catch {
      // ignore clipboard errors
    }
  }

  async openActiveProfileInEditor(): Promise<void> {
    const selected = this.profilesService.selectedProfile;
    if (!selected) return;
    try {
      await invoke<void>("open_editor", { filePath: selected.path });
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      this.notificationProvider.notification(this.i18n.t("profiles.notify.openEditorFailed"), msg);
    }
  }

  formatControlHost(url: string): string {
    try {
      const parsed = new URL(url);
      return parsed.host || url;
    } catch {
      return url;
    }
  }

  peerCountLabel(count: number): string {
    return count === 1
      ? this.i18n.t("endpoints.card.peerCountOne")
      : this.i18n.t("endpoints.card.peerCountOther", { count });
  }

  private mapProfileEndpoint(ep: ProfileEndpointDto): EndpointCardView {
    const controlUrl = ep.controlUrl?.trim() || DEFAULT_TAILSCALE_CONTROL_URL;
    return {
      key: `profile:${ep.endpointType}:${ep.tag}`,
      source: "profile",
      tag: ep.tag,
      endpointType: ep.endpointType,
      remark: "",
      enabled: !ep.overriddenByManaged,
      overriddenByManaged: ep.overriddenByManaged,
      systemInterface: ep.systemInterface,
      detour: ep.detour,
      autoRoute: false,
      routeCidrs: [],
      controlUrl,
      hostname: ep.hostname,
      exitNode: ep.exitNode,
      addresses: ep.addresses,
      peersCount: ep.peersCount,
      primaryPeer: ep.primaryPeer,
      mtu: 0,
      runtimeHint: !ep.overriddenByManaged
        ? this.endpointsService.getRuntimeHintForTag(ep.tag, ep.endpointType)
        : undefined
    };
  }
}
