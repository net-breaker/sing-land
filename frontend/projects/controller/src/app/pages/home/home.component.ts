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
import { UnlistenFn } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { open } from "@tauri-apps/plugin-dialog";
import { I18nService } from "src/app/core/i18n/i18n.service";
import { TranslatePipe } from "src/app/core/i18n/translate.pipe";
import { SingboxStatus } from "src/app/core/infrastructure/singbox.infrastructure";
import { ConnectionsService } from "src/app/core/service/connections.service";
import { ProfilesService } from "src/app/core/service/profiles.service";
import {
  DEFAULT_PROXY_SETTINGS,
  PROXY_MODES,
  ProxyMode,
  ProxySettings,
  ProxySettingsService
} from "src/app/core/service/proxy-settings.service";
import { SingboxService } from "src/app/core/service/singbox.service";
import { BookmarkScrollController } from "src/app/shared/ui/bookmark-scroll.controller";
import {
  BookmarkDockItem,
  UiBookmarkDockComponent
} from "src/app/shared/ui/ui-bookmark-dock.component";
import { UiIconComponent } from "src/app/shared/ui/ui-icon.component";
import { UiTooltipDirective } from "@singland/shared";
import {
  DeveloperToolsService,
  TERMINAL_SHELLS,
  TerminalShell,
  formatTerminalProxyCommandLocal,
  terminalShellHint,
  terminalShellLabel
} from "src/app/core/service/developer-tools.service";
import { formatTrafficBytes, formatTrafficSpeed } from "src/app/shared/utils/traffic-format.util";
import { HomeProfilesCardComponent } from "./home-profiles-card/home-profiles-card.component";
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

@Component({
  selector: "app-home",
  imports: [
    RouterLink,
    TranslatePipe,
    UiBookmarkDockComponent,
    UiIconComponent,
    UiTooltipDirective,
    HomeTrafficChartComponent,
    HomeProfilesCardComponent,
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
  readonly proxySettingsService = inject(ProxySettingsService);
  readonly devTools = inject(DeveloperToolsService);

  @ViewChild("scrollPane") private scrollPaneRef?: ElementRef<HTMLElement>;
  @ViewChild("shellPickerRef") private shellPickerRef?: ElementRef<HTMLElement>;

  private readonly bookmarkScroll = new BookmarkScrollController();
  readonly highlightedSection = this.bookmarkScroll.highlightedId;

  readonly proxyModes = PROXY_MODES;
  readonly terminalShells = TERMINAL_SHELLS;
  readonly shellLabel = terminalShellLabel;
  readonly shellHint = terminalShellHint;
  readonly formatBytes = formatTrafficBytes;
  readonly formatSpeed = formatTrafficSpeed;

  readonly dragging = signal(false);
  readonly shellMenuOpen = signal(false);
  readonly portInput = signal<string>(String(DEFAULT_PROXY_SETTINGS.port));
  readonly allowLan = signal<boolean>(DEFAULT_PROXY_SETTINGS.allowLan);
  readonly tunEnabled = signal<boolean>(DEFAULT_PROXY_SETTINGS.tun.enabled);
  readonly lanModalOpen = signal(false);
  readonly lanCopied = signal(false);

  private portFocused = false;
  private unlistenDragDrop?: UnlistenFn;
  private lanCopiedTimer?: ReturnType<typeof setTimeout>;
  private shellHoverOpenTimer?: ReturnType<typeof setTimeout>;
  private shellHoverCloseTimer?: ReturnType<typeof setTimeout>;

  readonly status = toSignal<SingboxStatus, SingboxStatus>(
    this.singboxService.singboxStatusChanged$,
    { initialValue: this.singboxService.currentStatus }
  );
  readonly profiles = toSignal(this.profilesService.profiles$, {
    initialValue: this.profilesService.getProfiles()
  });
  readonly selectedProfile = toSignal(this.profilesService.profileSelectedChanged$, {
    initialValue: this.profilesService.selectedProfile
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

  readonly bookmarkItems = computed<BookmarkDockItem[]>(() => {
    const items: BookmarkDockItem[] = [];
    if (this.showOverview()) {
      items.push({
        id: "overview",
        label: this.i18n.t("home.traffic.title"),
        subtitle: this.statusLabel(),
        dot: this.isRunning()
      });
    }
    items.push(
      {
        id: "settings",
        label: this.i18n.t("home.settings.title"),
        subtitle: `${this.modeLabel(this.proxySettingsService.mode())} · :${this.effectivePort()}`
      },
      {
        id: "profiles",
        label: this.i18n.t("home.profiles.title"),
        subtitle: this.selectedProfile()?.name ?? this.i18n.t("profiles.empty.title"),
        badge: this.profiles().length
      }
    );
    return items;
  });

  readonly bookmarkSectionIds = computed<string[]>(() =>
    this.bookmarkItems().map((item) => item.id)
  );

  readonly activeBookmarkId = computed<string | null>(() =>
    this.bookmarkScroll.resolveActive(this.bookmarkSectionIds())
  );

  readonly showBookmarkDock = computed<boolean>(() => this.bookmarkItems().length > 1);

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
    this.bindDragDropEvent();
  }

  ngOnDestroy(): void {
    this.unlistenDragDrop?.();
    this.bookmarkScroll.destroy();
    this.clearShellHoverTimers();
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

  jumpToSection(sectionId: string): void {
    this.bookmarkScroll.jumpTo(this.scrollPaneRef?.nativeElement, sectionId);
  }

  onBodyScroll(): void {
    this.bookmarkScroll.onScroll(this.scrollPaneRef?.nativeElement, this.bookmarkSectionIds());
    if (this.shellMenuOpen()) {
      this.closeShellMenu();
    }
  }

  onBodyManualInteract(): void {
    this.bookmarkScroll.onManualInteract();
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

  onShellPickerPointerEnter(event: PointerEvent): void {
    if (event.pointerType === "touch") return;
    if (this.shellHoverCloseTimer) {
      clearTimeout(this.shellHoverCloseTimer);
      this.shellHoverCloseTimer = undefined;
    }
    if (!this.shellMenuOpen() && !this.shellHoverOpenTimer) {
      this.shellHoverOpenTimer = setTimeout(() => {
        this.shellHoverOpenTimer = undefined;
        this.shellMenuOpen.set(true);
      }, 180);
    }
  }

  onShellPickerPointerLeave(event: PointerEvent): void {
    if (event.pointerType === "touch") return;
    if (this.shellHoverOpenTimer) {
      clearTimeout(this.shellHoverOpenTimer);
      this.shellHoverOpenTimer = undefined;
    }
    if (this.shellMenuOpen() && !this.shellHoverCloseTimer) {
      this.shellHoverCloseTimer = setTimeout(() => {
        this.shellHoverCloseTimer = undefined;
        this.shellMenuOpen.set(false);
      }, 200);
    }
  }

  onToggleShellMenu(event: Event): void {
    event.stopPropagation();
    this.clearShellHoverTimers();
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
    this.clearShellHoverTimers();
    this.shellMenuOpen.set(false);
  }

  private clearShellHoverTimers(): void {
    if (this.shellHoverOpenTimer) {
      clearTimeout(this.shellHoverOpenTimer);
      this.shellHoverOpenTimer = undefined;
    }
    if (this.shellHoverCloseTimer) {
      clearTimeout(this.shellHoverCloseTimer);
      this.shellHoverCloseTimer = undefined;
    }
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

  async selectProfileFiles(): Promise<void> {
    const selected = await open({
      multiple: true,
      filters: [
        { name: "sing-box / clash", extensions: ["json", "yaml", "yml"] },
        { name: "sing-box", extensions: ["json"] },
        { name: "clash", extensions: ["yaml", "yml"] }
      ]
    });
    if (!selected) return;
    const paths = Array.isArray(selected) ? selected : [selected];
    await this.profilesService.addProfileFiles(paths);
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

  private bindDragDropEvent(): void {
    getCurrentWebview()
      .onDragDropEvent((event) => {
        if (event.payload.type === "enter" || event.payload.type === "over") {
          this.dragging.set(true);
        } else if (event.payload.type === "drop") {
          this.dragging.set(false);
          const droppedPaths = [...event.payload.paths];
          if (droppedPaths.length > 0) {
            setTimeout(() => {
              void this.profilesService.addProfileFiles(droppedPaths);
            }, 0);
          }
        } else {
          this.dragging.set(false);
        }
      })
      .then((unlisten) => {
        this.unlistenDragDrop = unlisten;
      })
      .catch(() => {
        // ignore outside Tauri webview
      });
  }
}
