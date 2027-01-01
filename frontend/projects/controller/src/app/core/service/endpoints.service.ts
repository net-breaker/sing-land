import { Injectable, computed, inject, signal } from "@angular/core";
import { invoke } from "@tauri-apps/api/core";
import { listen, UnlistenFn } from "@tauri-apps/api/event";
import { distinctUntilChanged, map } from "rxjs";
import { I18nService } from "../i18n/i18n.service";
import { getLogger } from "../infrastructure/logger.infrastructure";
import { SingboxStatus } from "../infrastructure/singbox.infrastructure";
import { NotificationProvider } from "../provider/notification.provider";
import { Profile, ProfilesService } from "./profiles.service";
import { OutboundSummaryDto } from "./rules.service";
import { SingboxService } from "./singbox.service";

export type EndpointType = "tailscale" | "wireguard";

export interface TailscaleEndpointConfig {
  authKey: string;
  controlUrl: string;
  hostname: string;
  ephemeral: boolean;
  acceptRoutes: boolean;
  exitNode: string;
  exitNodeAllowLanAccess: boolean;
  advertiseRoutes: string[];
  advertiseExitNode: boolean;
  systemInterface: boolean;
  systemInterfaceName: string;
  systemInterfaceMtu: number;
  magicDnsEnabled: boolean;
  magicDnsDomains: string[];
  acceptDefaultResolvers: boolean;
  udpTimeout: string;
}

export interface WireGuardPeerConfig {
  address: string;
  port: number;
  publicKey: string;
  preSharedKey: string;
  allowedIps: string[];
  persistentKeepaliveInterval: number;
  reserved: number[];
}

export interface WireGuardEndpointConfig {
  system: boolean;
  name: string;
  mtu: number;
  address: string[];
  privateKey: string;
  listenPort: number;
  peers: WireGuardPeerConfig[];
  udpTimeout: string;
}

export interface ManagedEndpoint {
  id: string;
  enabled: boolean;
  tag: string;
  endpointType: EndpointType;
  remark: string;
  detour: string;
  autoRoute: boolean;
  routeCidrs: string[];
  tailscale?: TailscaleEndpointConfig;
  wireguard?: WireGuardEndpointConfig;
}

export interface ProfileEndpointDto {
  tag: string;
  endpointType: string;
  systemInterface: boolean;
  detour: string;
  addresses: string[];
  peersCount: number;
  primaryPeer: string;
  controlUrl: string;
  hostname: string;
  acceptRoutes: boolean;
  exitNode: string;
  overriddenByManaged: boolean;
}

export interface EndpointRuntimeHint {
  tag: string;
  state: "needs_auth" | "connected" | "error" | string;
  authUrl?: string | null;
  lastMessage: string;
  updatedAt: number;
}

export interface EndpointsOverviewDto {
  profileEndpoints: ProfileEndpointDto[];
  outbounds: OutboundSummaryDto[];
  runtimeHints: EndpointRuntimeHint[];
}

export interface WireGuardKeypairDto {
  privateKey: string;
  publicKey: string;
}

export interface ParsedWireGuardConfDto {
  mtu: number;
  address: string[];
  privateKey: string;
  listenPort: number;
  peers: WireGuardPeerConfig[];
  suggestedRouteCidrs: string[];
}

export type EndpointProbeMode = "auto" | "dns" | "tcp" | "http";

export interface EndpointProbeResultDto {
  endpointTag: string;
  target: string;
  mode: "dns" | "tcp" | "http";
  reachable: boolean;
  latencyMs: number | null;
  dnsLatencyMs: number | null;
  resolvedIps: string[];
  resolvedIsFakeip: boolean;
  httpStatus: number | null;
  error: string | null;
  testedAt: number;
}

export interface QrSvgPathDto {
  viewSize: number;
  pathData: string;
}

export const DEFAULT_TAILSCALE_CONTROL_URL = "https://controlplane.tailscale.com";
export const DEFAULT_TAILSCALE_ROUTE_CIDRS = ["100.64.0.0/10", "fd7a:115c:a1e0::/48"];
export const DEFAULT_WIREGUARD_MTU = 1408;

export function createDefaultTailscaleConfig(): TailscaleEndpointConfig {
  return {
    authKey: "",
    controlUrl: DEFAULT_TAILSCALE_CONTROL_URL,
    hostname: "",
    ephemeral: false,
    acceptRoutes: true,
    exitNode: "",
    exitNodeAllowLanAccess: false,
    advertiseRoutes: [],
    advertiseExitNode: false,
    systemInterface: false,
    systemInterfaceName: "",
    systemInterfaceMtu: 0,
    magicDnsEnabled: true,
    magicDnsDomains: [".ts.net"],
    acceptDefaultResolvers: false,
    udpTimeout: ""
  };
}

export function createDefaultWireGuardPeer(): WireGuardPeerConfig {
  return {
    address: "",
    port: 51820,
    publicKey: "",
    preSharedKey: "",
    allowedIps: ["0.0.0.0/0", "::/0"],
    persistentKeepaliveInterval: 25,
    reserved: []
  };
}

export function createDefaultWireGuardConfig(): WireGuardEndpointConfig {
  return {
    system: false,
    name: "",
    mtu: DEFAULT_WIREGUARD_MTU,
    address: ["10.0.0.2/32"],
    privateKey: "",
    listenPort: 0,
    peers: [createDefaultWireGuardPeer()],
    udpTimeout: ""
  };
}

@Injectable({
  providedIn: "root"
})
export class EndpointsService {
  private readonly logger = getLogger("EndpointsService");
  private readonly singboxService = inject(SingboxService);
  private readonly profilesService = inject(ProfilesService);
  private readonly notificationProvider = inject(NotificationProvider);
  private readonly i18n = inject(I18nService);

  private readonly _managedEndpoints = signal<ManagedEndpoint[]>([]);
  private readonly _profileEndpoints = signal<ProfileEndpointDto[]>([]);
  private readonly _outbounds = signal<OutboundSummaryDto[]>([]);
  private readonly _runtimeHints = signal<EndpointRuntimeHint[]>([]);
  private readonly _loading = signal<boolean>(false);
  private readonly _applying = signal<boolean>(false);
  private readonly _savedFeedback = signal<boolean>(false);
  private readonly _errorMessage = signal<string | null>(null);
  private readonly _singboxStatus = signal<SingboxStatus>(this.singboxService.currentStatus);

  readonly managedEndpoints = this._managedEndpoints.asReadonly();
  readonly profileEndpoints = this._profileEndpoints.asReadonly();
  readonly outbounds = this._outbounds.asReadonly();
  readonly runtimeHints = this._runtimeHints.asReadonly();
  readonly loading = this._loading.asReadonly();
  readonly applying = this._applying.asReadonly();
  readonly savedFeedback = this._savedFeedback.asReadonly();
  readonly errorMessage = this._errorMessage.asReadonly();
  readonly singboxStatus = this._singboxStatus.asReadonly();

  readonly isCoreRunning = computed(() => this._singboxStatus() === "running");

  readonly enabledManagedCount = computed(
    () => this._managedEndpoints().filter((ep) => ep.enabled).length
  );

  readonly tailscaleCount = computed(() => {
    const managed = this._managedEndpoints().filter((e) => e.endpointType === "tailscale").length;
    const profile = this._profileEndpoints().filter(
      (e) => e.endpointType === "tailscale" && !e.overriddenByManaged
    ).length;
    return managed + profile;
  });

  readonly wireguardCount = computed(() => {
    const managed = this._managedEndpoints().filter((e) => e.endpointType === "wireguard").length;
    const profile = this._profileEndpoints().filter(
      (e) => e.endpointType === "wireguard" && !e.overriddenByManaged
    ).length;
    return managed + profile;
  });

  readonly totalActiveCount = computed(() => {
    const managedEnabled = this._managedEndpoints().filter((e) => e.enabled).length;
    const profileOnly = this._profileEndpoints().filter((e) => !e.overriddenByManaged).length;
    return managedEnabled + profileOnly;
  });

  readonly hasSystemInterfaceEndpoint = computed(() => {
    const managedSystem = this._managedEndpoints().some(
      (e) =>
        e.enabled &&
        ((e.endpointType === "tailscale" && e.tailscale?.systemInterface) ||
          (e.endpointType === "wireguard" && e.wireguard?.system))
    );
    const profileSystem = this._profileEndpoints().some(
      (e) => !e.overriddenByManaged && e.systemInterface
    );
    return managedSystem || profileSystem;
  });

  readonly hasActiveUserspaceEndpoint = computed(() => {
    const managedUserspace = this._managedEndpoints().some(
      (e) =>
        e.enabled &&
        ((e.endpointType === "tailscale" && !e.tailscale?.systemInterface) ||
          (e.endpointType === "wireguard" && !e.wireguard?.system))
    );
    const profileUserspace = this._profileEndpoints().some(
      (e) => !e.overriddenByManaged && !e.systemInterface
    );
    return managedUserspace || profileUserspace;
  });

  readonly runtimeHintByTag = computed(() => {
    const map = new Map<string, EndpointRuntimeHint>();
    for (const hint of this._runtimeHints()) {
      map.set(hint.tag.toLowerCase(), hint);
    }
    return map;
  });

  private unlistenUpdated?: UnlistenFn;
  private unlistenRuntime?: UnlistenFn;
  private savedTimer?: ReturnType<typeof setTimeout>;
  private activeProfilePath: string | null = this.profilesService.selectedProfile?.path ?? null;

  constructor() {
    void this.loadAll();

    this.singboxService.singboxStatusChanged$.subscribe((status) => {
      this._singboxStatus.set(status);
      if (status === "running") {
        void this.refreshOverview();
      } else if (status === "stopped") {
        this._runtimeHints.set([]);
      }
    });

    this.profilesService.profileSelectedChanged$
      .pipe(
        map((profile: Profile | undefined) => profile?.path ?? null),
        distinctUntilChanged()
      )
      .subscribe((path) => {
        this.activeProfilePath = path;
        void this.refreshOverview();
      });

    this.profilesService.profileHotReloaded$.subscribe((profile) => {
      if (profile.path === this.activeProfilePath) {
        void this.refreshOverview();
      }
    });

    void listen<ManagedEndpoint[]>("endpoints://updated", (event) => {
      this._managedEndpoints.set(event.payload ?? []);
      void this.refreshOverview();
    }).then((unlisten) => {
      this.unlistenUpdated = unlisten;
    });

    void listen<EndpointRuntimeHint[]>("endpoints://runtime-event", (event) => {
      this._runtimeHints.set(event.payload ?? []);
    }).then((unlisten) => {
      this.unlistenRuntime = unlisten;
    });
  }

  getRuntimeHintForTag(tag: string, endpointType: string): EndpointRuntimeHint | undefined {
    const hints = this.runtimeHintByTag();
    const exact = hints.get(tag.toLowerCase());
    if (exact) {
      return exact;
    }
    // Wildcard fallback if a Tailscale auth URL appeared without an endpoint tag prefix.
    if (endpointType === "tailscale") {
      return hints.get("*");
    }
    return undefined;
  }

  async loadAll(): Promise<void> {
    this._loading.set(true);
    this._errorMessage.set(null);
    try {
      const [managed, overview] = await Promise.all([
        invoke<ManagedEndpoint[]>("get_managed_endpoints"),
        invoke<EndpointsOverviewDto>("get_endpoints_overview", {
          profilePath: this.activeProfilePath
        })
      ]);
      this._managedEndpoints.set(managed ?? []);
      this._profileEndpoints.set(overview.profileEndpoints ?? []);
      this._outbounds.set(overview.outbounds ?? []);
      this._runtimeHints.set(overview.runtimeHints ?? []);
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      this.logger.error("Failed to load endpoints:", err);
      this._errorMessage.set(msg);
    } finally {
      this._loading.set(false);
    }
  }

  async refreshOverview(): Promise<void> {
    try {
      const overview = await invoke<EndpointsOverviewDto>("get_endpoints_overview", {
        profilePath: this.activeProfilePath
      });
      this._profileEndpoints.set(overview.profileEndpoints ?? []);
      this._outbounds.set(overview.outbounds ?? []);
      this._runtimeHints.set(overview.runtimeHints ?? []);
    } catch (err) {
      this.logger.warn("Failed to refresh endpoints overview:", err);
    }
  }

  async saveEndpoints(next: ManagedEndpoint[]): Promise<boolean> {
    this._applying.set(true);
    this._errorMessage.set(null);
    try {
      const saved = await invoke<ManagedEndpoint[]>("save_managed_endpoints", {
        endpoints: next
      });
      this._managedEndpoints.set(saved);
      await this.refreshOverview();
      this.flashSaved();
      return true;
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      this.logger.error("Failed to save endpoints:", err);
      this._errorMessage.set(msg);
      this.notificationProvider.notification(this.i18n.t("endpoints.notify.saveFailedTitle"), msg);
      return false;
    } finally {
      this._applying.set(false);
    }
  }

  async addEndpoint(endpoint: ManagedEndpoint): Promise<boolean> {
    return this.saveEndpoints([...this._managedEndpoints(), endpoint]);
  }

  async updateEndpoint(endpoint: ManagedEndpoint): Promise<boolean> {
    const next = this._managedEndpoints().map((item) =>
      item.id === endpoint.id ? endpoint : item
    );
    return this.saveEndpoints(next);
  }

  async toggleEndpoint(id: string, enabled: boolean): Promise<boolean> {
    const next = this._managedEndpoints().map((item) =>
      item.id === id ? { ...item, enabled } : item
    );
    return this.saveEndpoints(next);
  }

  async deleteEndpoint(id: string): Promise<boolean> {
    const next = this._managedEndpoints().filter((item) => item.id !== id);
    return this.saveEndpoints(next);
  }

  async generateWireGuardKeypair(): Promise<WireGuardKeypairDto> {
    return invoke<WireGuardKeypairDto>("generate_wireguard_keypair");
  }

  async parseWireGuardConf(content: string): Promise<ParsedWireGuardConfDto> {
    return invoke<ParsedWireGuardConfDto>("parse_wireguard_conf", { content });
  }

  async formatWireGuardConf(tag: string, config: WireGuardEndpointConfig): Promise<string> {
    return invoke<string>("format_wireguard_conf", { tag, config });
  }

  async exportWireGuardConf(path: string, content: string): Promise<void> {
    return invoke<void>("export_wireguard_conf", { path, content });
  }

  async generateQrSvgPath(content: string): Promise<QrSvgPathDto> {
    return invoke<QrSvgPathDto>("generate_qr_svg_path", { content });
  }

  async probeEndpointTarget(
    tag: string,
    target: string,
    mode: EndpointProbeMode = "auto",
    timeoutMs?: number
  ): Promise<EndpointProbeResultDto> {
    return invoke<EndpointProbeResultDto>("probe_endpoint_target", {
      tag,
      target,
      mode,
      timeoutMs: timeoutMs ?? null
    });
  }

  async clearTailscaleState(endpointId: string): Promise<boolean> {
    this._applying.set(true);
    try {
      await invoke<void>("clear_tailscale_state", { endpointId });
      this.notificationProvider.notification(
        this.i18n.t("endpoints.notify.resetStateSuccessTitle"),
        this.i18n.t("endpoints.notify.resetStateSuccessBody")
      );
      await this.refreshOverview();
      return true;
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      this.logger.error("Failed to clear Tailscale state:", err);
      this.notificationProvider.notification(
        this.i18n.t("endpoints.notify.resetStateFailedTitle"),
        msg
      );
      return false;
    } finally {
      this._applying.set(false);
    }
  }

  private flashSaved(): void {
    this._savedFeedback.set(true);
    if (this.savedTimer) {
      clearTimeout(this.savedTimer);
    }
    this.savedTimer = setTimeout(() => {
      this._savedFeedback.set(false);
    }, 2200);
  }

  destroy(): void {
    this.unlistenUpdated?.();
    this.unlistenRuntime?.();
    if (this.savedTimer) {
      clearTimeout(this.savedTimer);
    }
  }
}
