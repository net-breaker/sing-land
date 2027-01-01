import {
  ChangeDetectionStrategy,
  Component,
  DestroyRef,
  ElementRef,
  HostListener,
  OnDestroy,
  OnInit,
  ViewChild,
  computed,
  effect,
  inject,
  signal
} from "@angular/core";
import { toSignal } from "@angular/core/rxjs-interop";
import { RouterLink } from "@angular/router";
import { UiTooltipDirective } from "@singland/shared";
import { I18nService } from "src/app/core/i18n/i18n.service";
import { TranslatePipe } from "src/app/core/i18n/translate.pipe";
import { SingboxStatus } from "src/app/core/infrastructure/singbox.infrastructure";
import { ConnectionsService } from "src/app/core/service/connections.service";
import {
  DeveloperToolsService,
  TERMINAL_SHELLS,
  TerminalShell,
  formatTerminalProxyCommandLocal,
  terminalShellHint,
  terminalShellLabel
} from "src/app/core/service/developer-tools.service";
import { NodesService, ProxyGroup } from "src/app/core/service/nodes.service";
import { ProfilesService } from "src/app/core/service/profiles.service";
import {
  DEFAULT_PROXY_SETTINGS,
  PROXY_MODES,
  ProxyMode,
  ProxySettings,
  ProxySettingsService
} from "src/app/core/service/proxy-settings.service";
import { SingboxService } from "src/app/core/service/singbox.service";
import { UiIconComponent } from "src/app/shared/ui/ui-icon.component";
import { formatTrafficBytes, formatTrafficSpeed } from "src/app/shared/utils/traffic-format.util";
import { HomeTrafficChartComponent } from "./home-traffic-chart/home-traffic-chart.component";
import { LanShareModalComponent } from "./lan-share-modal/lan-share-modal.component";

const TOGGLE_DEBOUNCE_MS = 350;
const INPUT_DEBOUNCE_MS = 650;

function parseStrictPort(raw: string): number | null {
  const trimmed = raw.trim();
  if (!/^\d+$/.test(trimmed)) {
    return null;
  }
  const parsed = Number.parseInt(trimmed, 10);
  if (!Number.isSafeInteger(parsed) || parsed < 1 || parsed > 65535) {
    return null;
  }
  return parsed;
}

interface ActiveNodeSummary {
  display: string;
  tooltip: string;
  testTarget: string;
  delay?: number;
  delayTone: "good" | "warn" | "bad" | "muted";
  testing: boolean;
}

@Component({
  selector: "app-home",
  imports: [
    RouterLink,
    TranslatePipe,
    UiIconComponent,
    UiTooltipDirective,
    HomeTrafficChartComponent,
    LanShareModalComponent
  ],
  templateUrl: "./home.component.html",
  styleUrls: ["./home.component.less"],
  changeDetection: ChangeDetectionStrategy.OnPush
})
export class HomeComponent implements OnInit, OnDestroy {
  private readonly destroyRef = inject(DestroyRef);
  private readonly i18n = inject(I18nService);
  private readonly profilesService = inject(ProfilesService);
  private readonly singboxService = inject(SingboxService);

  readonly connectionsService = inject(ConnectionsService);
  readonly nodesService = inject(NodesService);
  readonly proxySettingsService = inject(ProxySettingsService);
  readonly devTools = inject(DeveloperToolsService);

  @ViewChild("shellPickerRef") private shellPickerRef?: ElementRef<HTMLElement>;

  readonly proxyModes = PROXY_MODES;
  readonly terminalShells = TERMINAL_SHELLS;
  readonly shellLabel = terminalShellLabel;
  readonly shellHint = terminalShellHint;
  readonly formatBytes = formatTrafficBytes;
  readonly formatSpeed = formatTrafficSpeed;

  readonly shellMenuOpen = signal(false);
  readonly portInput = signal<string>(String(DEFAULT_PROXY_SETTINGS.port));
  readonly allowLan = signal<boolean>(DEFAULT_PROXY_SETTINGS.allowLan);
  readonly tunEnabled = signal<boolean>(DEFAULT_PROXY_SETTINGS.tun.enabled);
  readonly lanModalOpen = signal(false);
  readonly lanCopied = signal(false);

  private portFocused = false;
  private lanCopiedTimer?: ReturnType<typeof setTimeout>;

  readonly status = toSignal<SingboxStatus, SingboxStatus>(
    this.singboxService.singboxStatusChanged$,
    { initialValue: this.singboxService.currentStatus }
  );
  readonly profiles = toSignal(this.profilesService.profiles$, {
    initialValue: this.profilesService.getProfiles()
  });
  private readonly selectedProfileEvent = toSignal(this.profilesService.profileSelectedChanged$, {
    initialValue: this.profilesService.selectedProfile
  });

  readonly selectedProfile = computed(() => {
    const selected = this.selectedProfileEvent();
    if (!selected) return undefined;
    return this.profiles().find((profile) => profile.id === selected.id) ?? selected;
  });

  readonly isRunning = computed<boolean>(() => this.status() === "running");
  readonly isRestarting = computed<boolean>(() => this.status() === "restarting");
  readonly showOverview = computed<boolean>(() => this.isRunning() || this.isRestarting());

  readonly statusTone = computed<"good" | "info" | "muted">(() => {
    const s = this.status();
    if (s === "running") return "good";
    if (s === "starting" || s === "installing" || s === "restarting" || s === "stopping") {
      return "info";
    }
    return "muted";
  });

  readonly statusLabel = computed<string>(() => {
    const s = this.status();
    if (s === "running") return this.i18n.t("home.status.running");
    if (s === "restarting") return this.i18n.t("home.status.restarting");
    if (s === "starting" || s === "installing") return this.i18n.t("home.status.starting");
    if (s === "stopping") return this.i18n.t("home.status.stopping");
    return this.i18n.t("home.status.stopped");
  });

  readonly primaryGroup = computed<ProxyGroup | null>(() => {
    const groups = this.nodesService.groups();
    if (groups.length === 0) return null;
    if (this.proxySettingsService.mode() === "global") {
      return groups.find((g) => g.name === "GLOBAL") ?? groups[0];
    }
    return groups.find((g) => g.selectable && g.name !== "GLOBAL") ?? groups[0];
  });

  readonly activeNodeSummary = computed<ActiveNodeSummary | null>(() => {
    const group = this.primaryGroup();
    if (!group || !group.now) return null;

    const display = group.resolvedNow ? `${group.now} → ${group.resolvedNow}` : group.now;
    const testTarget = group.resolvedNow ?? group.now;

    // Look up latency of active node (prefer leaf node delay if nested)
    let delay: number | undefined;
    const directChild = group.nodes.find((n) => n.name === group.now);
    delay = directChild?.delay;
    if (group.resolvedNow) {
      for (const g of this.nodesService.groups()) {
        const leaf = g.nodes.find((n) => n.name === group.resolvedNow);
        if (leaf?.delay !== undefined) {
          delay = leaf.delay;
          break;
        }
      }
    }

    let delayTone: "good" | "warn" | "bad" | "muted" = "muted";
    if (delay !== undefined) {
      if (delay <= 0) {
        delayTone = "bad";
      } else if (delay < 200) {
        delayTone = "good";
      } else if (delay < 500) {
        delayTone = "warn";
      } else {
        delayTone = "bad";
      }
    }

    const testing = this.nodesService.testingNodes().has(testTarget);

    return {
      display,
      tooltip: `${group.name} · ${display}`,
      testTarget,
      delay,
      delayTone,
      testing
    };
  });

  readonly parsedPort = computed(() => parseStrictPort(this.portInput()));
  readonly portInvalid = computed(() => this.parsedPort() === null);

  readonly applying = computed(
    () =>
      this.proxySettingsService.applying() ||
      this.proxySettingsService.togglingSystemProxy() ||
      this.proxySettingsService.switchingMode()
  );

  readonly memoryDisplay = computed<string>(() => {
    if (!this.isRunning()) return "--";
    const mem = this.connectionsService.memory();
    return mem > 0 ? formatTrafficBytes(mem) : "--";
  });

  readonly activeConnectionsDisplay = computed<string>(() => {
    if (!this.isRunning()) return "--";
    return String(this.connectionsService.activeConnections().length);
  });

  readonly effectivePort = computed<number>(
    () => this.parsedPort() ?? this.proxySettingsService.settings().port
  );

  readonly lanAddresses = computed(() => this.devTools.lanInfo()?.addresses ?? []);

  readonly primaryLanAddress = computed(() => this.lanAddresses()[0] ?? null);

  readonly primaryLanEndpoint = computed<string>(() => {
    const primary = this.primaryLanAddress();
    return primary ? `${primary.ip}:${this.effectivePort()}` : "";
  });

  constructor() {
    const releaseConnections = this.connectionsService.activate();
    this.destroyRef.onDestroy(releaseConnections);

    effect(() => {
      const current = this.proxySettingsService.settings();
      if (!this.portFocused) {
        this.portInput.set(String(current.port));
      }
      this.allowLan.set(current.allowLan);
      this.tunEnabled.set(current.tun.enabled);
    });

    effect(() => {
      if (this.allowLan()) {
        void this.devTools.refreshLanShareInfo();
      }
    });
  }

  ngOnInit(): void {
    void this.proxySettingsService.load();
  }

  ngOnDestroy(): void {
    if (this.lanCopiedTimer) {
      clearTimeout(this.lanCopiedTimer);
    }
  }

  @HostListener("document:pointerdown", ["$event"])
  onDocumentPointerDown(event: PointerEvent): void {
    if (!this.shellMenuOpen()) return;
    const host = this.shellPickerRef?.nativeElement;
    if (host && event.target instanceof Node && !host.contains(event.target)) {
      this.closeShellMenu();
    }
  }

  @HostListener("document:keydown.escape")
  onDocumentEscape(): void {
    if (this.shellMenuOpen()) {
      this.closeShellMenu();
    }
  }

  onBodyScroll(): void {
    if (this.shellMenuOpen()) {
      this.closeShellMenu();
    }
  }

  onTestActiveNodeDelay(event: MouseEvent, nodeName: string): void {
    event.preventDefault();
    event.stopPropagation();
    void this.nodesService.testNodeDelay(nodeName);
  }

  modeLabel(mode: ProxyMode): string {
    return this.i18n.t(`settings.proxy.modes.${mode}`);
  }

  onProxyModeSelect(mode: ProxyMode): void {
    void this.proxySettingsService.setMode(mode, { showFeedback: true });
  }

  async onSystemProxyChange(event: Event): Promise<void> {
    const input = event.target as HTMLInputElement | null;
    if (!input) return;
    const actual = await this.proxySettingsService.setSystemProxy(input.checked, {
      showFeedback: true
    });
    input.checked = actual;
  }

  onTunEnabledChange(event: Event): void {
    const input = event.target as HTMLInputElement | null;
    if (!input) return;
    this.tunEnabled.set(input.checked);
    this.scheduleQuickApply(TOGGLE_DEBOUNCE_MS);
  }

  onAllowLanChange(event: Event): void {
    const input = event.target as HTMLInputElement | null;
    if (!input) return;
    this.allowLan.set(input.checked);
    this.scheduleQuickApply(TOGGLE_DEBOUNCE_MS);
  }

  terminalCommandForShell(shell: TerminalShell): string {
    return formatTerminalProxyCommandLocal(shell, this.effectivePort());
  }

  onToggleShellMenu(event: Event): void {
    event.stopPropagation();
    this.shellMenuOpen.update((open) => !open);
  }

  onSelectAndCopyTerminalShell(shell: TerminalShell): void {
    this.closeShellMenu();
    void this.devTools.setTerminalShellPreference(shell);
    void this.devTools.copyTerminalProxyCommand(shell, this.effectivePort());
  }

  onCopyTerminalCommand(): void {
    this.closeShellMenu();
    void this.devTools.copyTerminalProxyCommand(
      this.devTools.preferredShell(),
      this.effectivePort()
    );
  }

  private closeShellMenu(): void {
    this.shellMenuOpen.set(false);
  }

  async onCopyPrimaryLanEndpoint(): Promise<void> {
    const value = this.primaryLanEndpoint();
    if (!value) return;
    try {
      await navigator.clipboard.writeText(value);
      this.lanCopied.set(true);
      if (this.lanCopiedTimer) clearTimeout(this.lanCopiedTimer);
      this.lanCopiedTimer = setTimeout(() => {
        this.lanCopied.set(false);
        this.lanCopiedTimer = undefined;
      }, 1600);
    } catch {
      // Clipboard may be unavailable when unfocused
    }
  }

  openLanShareModal(): void {
    this.lanModalOpen.set(true);
    void this.devTools.refreshLanShareInfo();
  }

  closeLanShareModal(): void {
    this.lanModalOpen.set(false);
  }

  refreshLanInfo(): void {
    void this.devTools.refreshLanShareInfo();
  }

  onPortFocus(): void {
    this.portFocused = true;
  }

  onPortInput(event: Event): void {
    const input = event.target as HTMLInputElement | null;
    if (!input) return;
    this.portInput.set(input.value);
    this.scheduleQuickApply(INPUT_DEBOUNCE_MS);
  }

  onPortCommit(): void {
    this.portFocused = false;
    const next = this.buildDraftSettings();
    if (!next) return;
    this.proxySettingsService.scheduleApply(next, 0);
  }

  private buildDraftSettings(): ProxySettings | null {
    const port = this.parsedPort();
    if (port === null) {
      return null;
    }
    const base = this.proxySettingsService.settings();
    return {
      mode: base.mode,
      port,
      allowLan: this.allowLan(),
      systemProxy: base.systemProxy,
      systemProxyBypass: base.systemProxyBypass,
      tun: {
        ...base.tun,
        enabled: this.tunEnabled()
      }
    };
  }

  private scheduleQuickApply(debounceMs: number): void {
    const draft = this.buildDraftSettings();
    if (!draft) {
      this.proxySettingsService.cancelPending();
      this.proxySettingsService.clearFeedback();
      return;
    }
    this.proxySettingsService.scheduleApply(draft, debounceMs);
  }
}
