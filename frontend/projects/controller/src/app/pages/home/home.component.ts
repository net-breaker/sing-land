import {
  ChangeDetectionStrategy,
  Component,
  DestroyRef,
  OnDestroy,
  OnInit,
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
import { UiIconComponent } from "src/app/shared/ui/ui-icon.component";
import { formatTrafficBytes, formatTrafficSpeed } from "src/app/shared/utils/traffic-format.util";
import { HomeProfilesCardComponent } from "./home-profiles-card/home-profiles-card.component";
import { HomeTrafficChartComponent } from "./home-traffic-chart/home-traffic-chart.component";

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
    UiIconComponent,
    HomeTrafficChartComponent,
    HomeProfilesCardComponent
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

  readonly proxyModes = PROXY_MODES;
  readonly formatBytes = formatTrafficBytes;
  readonly formatSpeed = formatTrafficSpeed;

  readonly dragging = signal(false);
  readonly portInput = signal<string>(String(DEFAULT_PROXY_SETTINGS.port));
  readonly allowLan = signal<boolean>(DEFAULT_PROXY_SETTINGS.allowLan);
  readonly tunEnabled = signal<boolean>(DEFAULT_PROXY_SETTINGS.tun.enabled);

  private portFocused = false;
  private unlistenDragDrop?: UnlistenFn;

  readonly status = toSignal<SingboxStatus, SingboxStatus>(
    this.singboxService.singboxStatusChanged$,
    { initialValue: this.singboxService.currentStatus }
  );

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
  }

  ngOnInit(): void {
    void this.proxySettingsService.load();
    this.bindDragDropEvent();
  }

  ngOnDestroy(): void {
    this.unlistenDragDrop?.();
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
