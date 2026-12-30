import { ChangeDetectionStrategy, Component, computed, inject, signal } from "@angular/core";
import { invoke } from "@tauri-apps/api/core";
import { openUrl } from "@tauri-apps/plugin-opener";
import { I18nService } from "src/app/core/i18n/i18n.service";
import { TranslatePipe } from "src/app/core/i18n/translate.pipe";
import { NotificationProvider } from "src/app/core/provider/notification.provider";
import {
  DEFAULT_TAILSCALE_CONTROL_URL,
  EndpointRuntimeHint,
  EndpointType,
  EndpointsService,
  ManagedEndpoint,
  ProfileEndpointDto
} from "src/app/core/service/endpoints.service";
import { ProfilesService } from "src/app/core/service/profiles.service";
import { UiIconComponent } from "src/app/shared/ui/ui-icon.component";
import { UiModalComponent } from "src/app/shared/ui/ui-modal.component";
import { EndpointEditorModalComponent } from "./endpoint-editor-modal/endpoint-editor-modal.component";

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
  isCustomControlUrl: boolean;
  hostname: string;
  magicDnsEnabled: boolean;
  acceptRoutes: boolean;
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
  imports: [UiIconComponent, UiModalComponent, EndpointEditorModalComponent, TranslatePipe],
  templateUrl: "./endpoints.component.html",
  styleUrls: ["./endpoints.component.less"],
  changeDetection: ChangeDetectionStrategy.OnPush
})
export class EndpointsComponent {
  readonly endpointsService = inject(EndpointsService);
  private readonly profilesService = inject(ProfilesService);
  private readonly notificationProvider = inject(NotificationProvider);
  private readonly i18n = inject(I18nService);

  readonly typeFilter = signal<TypeFilter>("all");
  readonly searchQuery = signal<string>("");

  // Editor modal state
  readonly editorOpen = signal(false);
  readonly editingEndpoint = signal<ManagedEndpoint | null>(null);
  readonly editorInitialType = signal<EndpointType>("tailscale");
  readonly editorOpenImport = signal(false);

  // Confirm modals
  readonly deleteTarget = signal<ManagedEndpoint | null>(null);
  readonly resetTarget = signal<ManagedEndpoint | null>(null);

  // Copy feedback keyed by card key
  readonly copiedAuthKey = signal<string | null>(null);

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
        isCustomControlUrl:
          controlUrl.replace(/\/+$/, "") !== DEFAULT_TAILSCALE_CONTROL_URL,
        hostname: ts?.hostname ?? "",
        magicDnsEnabled: Boolean(ts?.magicDnsEnabled),
        acceptRoutes: Boolean(ts?.acceptRoutes),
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

  setTypeFilter(filter: TypeFilter): void {
    this.typeFilter.set(filter);
  }

  onSearchInput(event: Event): void {
    this.searchQuery.set((event.target as HTMLInputElement).value);
  }

  clearSearch(): void {
    this.searchQuery.set("");
  }

  openAddModal(type: EndpointType, openImport = false): void {
    this.editingEndpoint.set(null);
    this.editorInitialType.set(type);
    this.editorOpenImport.set(openImport);
    this.editorOpen.set(true);
  }

  openEditModal(ep: ManagedEndpoint): void {
    this.editingEndpoint.set(ep);
    this.editorInitialType.set(ep.endpointType);
    this.editorOpenImport.set(false);
    this.editorOpen.set(true);
  }

  closeEditorModal(): void {
    this.editorOpen.set(false);
  }

  async onEditorSubmit(endpoint: ManagedEndpoint): Promise<void> {
    const ok = this.editingEndpoint()
      ? await this.endpointsService.updateEndpoint(endpoint)
      : await this.endpointsService.addEndpoint(endpoint);
    if (ok) {
      this.editorOpen.set(false);
    }
  }

  async onToggleEnabled(ep: ManagedEndpoint, event: Event): Promise<void> {
    const checked = (event.target as HTMLInputElement).checked;
    await this.endpointsService.toggleEndpoint(ep.id, checked);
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
      isCustomControlUrl:
        Boolean(ep.controlUrl?.trim()) &&
        controlUrl.replace(/\/+$/, "") !== DEFAULT_TAILSCALE_CONTROL_URL,
      hostname: ep.hostname,
      magicDnsEnabled: false,
      acceptRoutes: ep.acceptRoutes,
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
