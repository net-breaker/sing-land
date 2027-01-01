import {
  ChangeDetectionStrategy,
  Component,
  DestroyRef,
  ElementRef,
  OnDestroy,
  OnInit,
  ViewChild,
  computed,
  effect,
  inject,
  signal
} from "@angular/core";
import { takeUntilDestroyed } from "@angular/core/rxjs-interop";
import { ActivatedRoute } from "@angular/router";
import { invoke } from "@tauri-apps/api/core";
import { I18nService } from "src/app/core/i18n/i18n.service";
import { LanguagePreference } from "src/app/core/i18n/i18n.types";
import { TranslatePipe } from "src/app/core/i18n/translate.pipe";
import { ConfigManager } from "src/app/core/manager/config.manager";
import { AutostartService } from "src/app/core/service/autostart.service";
import {
  DeveloperToolsService,
  ShortcutSettings
} from "src/app/core/service/developer-tools.service";
import {
  DEFAULT_PROXY_SETTINGS,
  PROXY_MODES,
  ProxyMode,
  ProxySettings,
  ProxySettingsService,
  TunStack
} from "src/app/core/service/proxy-settings.service";
import { THEME_PREFERENCES, ThemePreference, ThemeService } from "src/app/core/service/theme.service";
import { UpdaterService } from "src/app/core/service/updater.service";
import { DurationTimePipe } from "src/app/pipe/duration-time.pipe";
import { BookmarkScrollController } from "src/app/shared/ui/bookmark-scroll.controller";
import {
  BookmarkDockItem,
  UiBookmarkDockComponent
} from "src/app/shared/ui/ui-bookmark-dock.component";
import { UiIconComponent } from "src/app/shared/ui/ui-icon.component";
import { UiModalComponent } from "src/app/shared/ui/ui-modal.component";
import { SelectOption, UiSelectComponent } from "src/app/shared/ui/ui-select.component";
import {
  formatAcceleratorTokens,
  formatBypassTextarea,
  keyboardEventToAccelerator,
  parseBypassTextarea
} from "./shortcut-input.util";

export type TrayMenuStyle = "panel" | "native";
const TRAY_MENU_STYLES: readonly TrayMenuStyle[] = ["panel", "native"];

type SettingsSectionId = "general" | "proxy" | "tun" | "tools" | "about";
type ResetScope = "proxy" | "tun";

interface TrayMenuStyleDto {
  style: TrayMenuStyle;
  supported: boolean;
}

interface TrayHoverCardDto {
  enabled: boolean;
  supported: boolean;
}

const TUN_STACKS: readonly TunStack[] = ["mixed", "system", "gvisor"];
const TOGGLE_DEBOUNCE_MS = 350;
const INPUT_DEBOUNCE_MS = 650;

export type ShortcutActionKey =
  | "toggleSystemProxy"
  | "toggleTun"
  | "toggleMode"
  | "toggleCore";

const SHORTCUT_ACTION_KEYS: readonly ShortcutActionKey[] = [
  "toggleSystemProxy",
  "toggleTun",
  "toggleMode",
  "toggleCore"
];

function parseStrictInt(raw: string, min: number, max: number): number | null {
  const trimmed = raw.trim();
  if (!/^\d+$/.test(trimmed)) {
    return null;
  }
  const parsed = Number.parseInt(trimmed, 10);
  if (!Number.isSafeInteger(parsed) || parsed < min || parsed > max) {
    return null;
  }
  return parsed;
}

function normalizeSectionId(raw: string | null): SettingsSectionId | null {
  if (!raw) return null;
  if (raw === "system-proxy") return "proxy";
  if (raw === "shortcuts") return "tools";
  if (raw === "updates") return "about";
  if (raw === "general" || raw === "proxy" || raw === "tun" || raw === "tools" || raw === "about") {
    return raw;
  }
  return null;
}

@Component({
  selector: "app-setting",
  imports: [
    DurationTimePipe,
    TranslatePipe,
    UiBookmarkDockComponent,
    UiIconComponent,
    UiModalComponent,
    UiSelectComponent
  ],
  templateUrl: "./setting.component.html",
  styleUrls: ["./setting.component.less"],
  changeDetection: ChangeDetectionStrategy.OnPush
})
export class SettingComponent implements OnInit, OnDestroy {
  private readonly destroyRef = inject(DestroyRef);
  private readonly route = inject(ActivatedRoute);
  private readonly configManager = inject(ConfigManager);
  readonly i18n = inject(I18nService);
  readonly themeService = inject(ThemeService);
  readonly autostartService = inject(AutostartService);
  readonly proxySettingsService = inject(ProxySettingsService);
  readonly updaterService = inject(UpdaterService);
  readonly devTools = inject(DeveloperToolsService);

  @ViewChild("scrollPane") private scrollPaneRef?: ElementRef<HTMLElement>;

  private readonly bookmarkScroll = new BookmarkScrollController();
  readonly highlightedSection = this.bookmarkScroll.highlightedId;

  readonly version = this.configManager.version;
  readonly singboxVersion = this.configManager.singboxVersionInPackage;
  readonly platform = this.configManager.platform;
  readonly shortcutActions = SHORTCUT_ACTION_KEYS;
  readonly proxyModes = PROXY_MODES;

  readonly applying = computed(
    () =>
      this.proxySettingsService.applying() ||
      this.proxySettingsService.togglingSystemProxy() ||
      this.proxySettingsService.switchingMode() ||
      this.autostartService.updating() ||
      this.updaterService.updatingSettings() ||
      this.devTools.savingShortcuts() ||
      this.devTools.cliBusy()
  );
  readonly savedFeedback = computed(
    () =>
      this.proxySettingsService.savedFeedback() ||
      this.autostartService.savedFeedback() ||
      this.updaterService.savedFeedback() ||
      this.devTools.shortcutsSavedFeedback() ||
      this.devTools.cliSavedFeedback()
  );
  readonly errorMessage = computed(
    () =>
      this.autostartService.errorMessage() ??
      this.updaterService.settingsError() ??
      this.devTools.shortcutsError() ??
      this.devTools.cliError() ??
      this.proxySettingsService.errorMessage()
  );

  readonly themes = THEME_PREFERENCES;
  readonly trayStyles = TRAY_MENU_STYLES;
  readonly trayMenuStyle = signal<TrayMenuStyle>("panel");
  readonly trayStyleSupported = signal<boolean>(false);
  readonly trayStyleUpdating = signal<boolean>(false);
  readonly trayHoverCard = signal<boolean>(true);
  readonly trayHoverCardUpdating = signal<boolean>(false);
  readonly tunStacks = TUN_STACKS;

  readonly portInput = signal<string>(String(DEFAULT_PROXY_SETTINGS.port));
  readonly allowLan = signal<boolean>(DEFAULT_PROXY_SETTINGS.allowLan);
  readonly tunEnabled = signal<boolean>(DEFAULT_PROXY_SETTINGS.tun.enabled);
  readonly tunStack = signal<TunStack>(DEFAULT_PROXY_SETTINGS.tun.stack);
  readonly tunStrictRoute = signal<boolean>(DEFAULT_PROXY_SETTINGS.tun.strictRoute);
  readonly mtuInput = signal<string>(String(DEFAULT_PROXY_SETTINGS.tun.mtu));
  readonly bypassInput = signal<string>("");
  readonly showBuiltinBypass = signal<boolean>(false);
  readonly recordingShortcut = signal<ShortcutActionKey | null>(null);
  readonly resetModalScope = signal<ResetScope | null>(null);

  private portFocused = false;
  private mtuFocused = false;
  private bypassFocused = false;

  constructor() {
    effect(() => {
      const current = this.proxySettingsService.settings();
      this.syncDraftFromSettings(current);
    });

    this.route.queryParamMap.pipe(takeUntilDestroyed(this.destroyRef)).subscribe((params) => {
      const target = normalizeSectionId(params.get("section"));
      if (target) {
        setTimeout(() => {
          this.jumpToSection(target);
        }, 60);
      }
    });
  }

  readonly systemLanguageLabel = computed(() => {
    const detected = this.i18n.systemLocale();
    return this.i18n.t("settings.general.followSystem", {
      language: this.i18n.getLocaleLabel(detected)
    });
  });

  readonly languageOptions = computed<SelectOption<LanguagePreference>[]>(() => [
    { value: "system", label: this.systemLanguageLabel() },
    ...this.i18n.locales.map((item) => ({
      value: item.code as LanguagePreference,
      label: item.label
    }))
  ]);

  readonly parsedPort = computed(() => parseStrictInt(this.portInput(), 1, 65535));
  readonly portInvalid = computed(() => this.parsedPort() === null);
  readonly parsedMtu = computed(() => parseStrictInt(this.mtuInput(), 1280, 65535));
  readonly mtuInvalid = computed(() => this.parsedMtu() === null);
  readonly parsedBypass = computed(() => parseBypassTextarea(this.bypassInput()));

  readonly draftSettings = computed<ProxySettings | null>(() => {
    const port = this.parsedPort();
    const mtu = this.parsedMtu();
    if (port === null || mtu === null) {
      return null;
    }
    const current = this.proxySettingsService.settings();
    return {
      mode: current.mode,
      port,
      allowLan: this.allowLan(),
      systemProxy: current.systemProxy,
      systemProxyBypass: this.parsedBypass(),
      tun: {
        enabled: this.tunEnabled(),
        stack: this.tunStack(),
        strictRoute: this.tunStrictRoute(),
        mtu
      }
    };
  });

  readonly bookmarkItems = computed<BookmarkDockItem[]>(() => {
    const shortcuts = this.devTools.shortcuts();
    const configuredShortcuts = this.shortcutActions.filter((key) => !!shortcuts[key]).length;
    const systemProxyOn = this.proxySettingsService.systemProxy();
    const bypassCount = this.parsedBypass().length;
    const effectivePort = this.parsedPort() ?? this.proxySettingsService.settings().port;
    const tunOn = this.tunEnabled();

    return [
      {
        id: "general",
        label: this.i18n.t("settings.general.title"),
        subtitle: `${this.themeLabel(this.themeService.preference())} · ${this.i18n.getLocaleLabel(this.i18n.locale())}`
      },
      {
        id: "proxy",
        label: this.i18n.t("settings.proxySection.title"),
        subtitle: `${this.modeLabel(this.proxySettingsService.mode())} · :${effectivePort}`,
        badge: bypassCount > 0 ? bypassCount : null,
        dot: systemProxyOn
      },
      {
        id: "tun",
        label: this.i18n.t("settings.tun.title"),
        subtitle: tunOn
          ? this.stackLabel(this.tunStack())
          : this.i18n.t("settings.dns.status.disabled"),
        dot: tunOn
      },
      {
        id: "tools",
        label: this.i18n.t("settings.tools.title"),
        subtitle: `${configuredShortcuts} / ${this.shortcutActions.length}`
      },
      {
        id: "about",
        label: this.i18n.t("settings.about.title"),
        subtitle: `v${this.version}`,
        dot: this.updaterService.hasAvailableUpdate()
      }
    ];
  });

  readonly bookmarkSectionIds = computed<string[]>(() =>
    this.bookmarkItems().map((item) => item.id)
  );

  readonly activeBookmarkId = computed<string | null>(() =>
    this.bookmarkScroll.resolveActive(this.bookmarkSectionIds())
  );

  readonly isProxySectionDefault = computed(() => {
    const port = this.parsedPort();
    if (port === null) return false;
    const current = this.proxySettingsService.settings();
    return (
      current.mode === DEFAULT_PROXY_SETTINGS.mode &&
      port === DEFAULT_PROXY_SETTINGS.port &&
      this.allowLan() === DEFAULT_PROXY_SETTINGS.allowLan &&
      current.systemProxy === DEFAULT_PROXY_SETTINGS.systemProxy &&
      this.parsedBypass().length === 0
    );
  });

  readonly isTunSectionDefault = computed(() => {
    const mtu = this.parsedMtu();
    if (mtu === null) return false;
    return (
      this.tunEnabled() === DEFAULT_PROXY_SETTINGS.tun.enabled &&
      this.tunStack() === DEFAULT_PROXY_SETTINGS.tun.stack &&
      this.tunStrictRoute() === DEFAULT_PROXY_SETTINGS.tun.strictRoute &&
      mtu === DEFAULT_PROXY_SETTINGS.tun.mtu
    );
  });

  readonly updateStatusText = computed<string | null>(() => {
    const state = this.updaterService.state();
    switch (state.status) {
      case "upToDate":
        return this.i18n.t("updater.status.upToDate");
      case "ready":
        return this.i18n.t("updater.status.ready");
      case "available":
        return state.available
          ? this.i18n.t("updater.badgeTooltip", { version: state.available.version })
          : null;
      case "error":
        return state.error || this.i18n.t("updater.status.error");
      default:
        return null;
    }
  });

  readonly updateStatusClass = computed<string>(() => {
    const status = this.updaterService.state().status;
    if (status === "upToDate" || status === "ready") return "about-status-good";
    if (status === "available") return "about-status-info";
    if (status === "error") return "about-status-bad";
    return "";
  });

  readonly resetModalTitle = computed<string>(() =>
    this.resetModalScope() === "tun"
      ? this.i18n.t("settings.resetModal.tunTitle")
      : this.i18n.t("settings.resetModal.proxyTitle")
  );

  readonly resetModalSubtitle = computed<string>(() =>
    this.resetModalScope() === "tun"
      ? this.i18n.t("settings.resetModal.tunSubtitle")
      : this.i18n.t("settings.resetModal.proxySubtitle")
  );

  readonly resetModalBody = computed<string>(() =>
    this.resetModalScope() === "tun"
      ? this.i18n.t("settings.resetModal.tunBody")
      : this.i18n.t("settings.resetModal.proxyBody")
  );

  ngOnInit(): void {
    void this.proxySettingsService.load();
    void this.autostartService.load();
    void this.loadTrayMenuStyle();
    void this.loadTrayHoverCard();
    void this.updaterService.loadSettings();
    void this.updaterService.loadState();
    void this.devTools.loadShortcutSettings();
    void this.devTools.loadCliInstallStatus();
  }

  ngOnDestroy(): void {
    this.bookmarkScroll.destroy();
    if (this.recordingShortcut() !== null) {
      void this.devTools.setShortcutsPaused(false);
    }
  }

  jumpToSection(sectionId: string): void {
    this.bookmarkScroll.jumpTo(this.scrollPaneRef?.nativeElement, sectionId);
  }

  onBodyScroll(): void {
    this.bookmarkScroll.onScroll(this.scrollPaneRef?.nativeElement, this.bookmarkSectionIds());
  }

  onBodyManualInteract(): void {
    this.bookmarkScroll.onManualInteract();
  }

  onThemeSelect(theme: ThemePreference): void {
    this.themeService.setPreference(theme);
  }

  themeLabel(theme: ThemePreference): string {
    return this.i18n.t(`settings.general.themes.${theme}`);
  }

  modeLabel(mode: ProxyMode): string {
    return this.i18n.t(`settings.proxy.modes.${mode}`);
  }

  trayStyleLabel(style: TrayMenuStyle): string {
    return this.i18n.t(`settings.general.trayStyles.${style}`);
  }

  private async loadTrayMenuStyle(): Promise<void> {
    try {
      const dto = await invoke<TrayMenuStyleDto>("get_tray_menu_style");
      this.trayStyleSupported.set(!!dto.supported);
      this.trayMenuStyle.set(dto.style === "native" ? "native" : "panel");
    } catch {
      this.trayStyleSupported.set(false);
    }
  }

  async onTrayStyleSelect(style: TrayMenuStyle): Promise<void> {
    if (this.trayStyleUpdating() || this.trayMenuStyle() === style) return;
    this.trayStyleUpdating.set(true);
    try {
      const dto = await invoke<TrayMenuStyleDto>("set_tray_menu_style", { style });
      this.trayMenuStyle.set(dto.style === "native" ? "native" : "panel");
      this.trayStyleSupported.set(!!dto.supported);
    } catch {
      // Keep current state on error
    } finally {
      this.trayStyleUpdating.set(false);
    }
  }

  private async loadTrayHoverCard(): Promise<void> {
    try {
      const dto = await invoke<TrayHoverCardDto>("get_tray_hover_card");
      this.trayHoverCard.set(!!dto.enabled);
    } catch {
      this.trayHoverCard.set(false);
    }
  }

  async onTrayHoverCardChange(event: Event): Promise<void> {
    const input = event.target as HTMLInputElement | null;
    if (!input) return;
    if (this.trayHoverCardUpdating()) {
      input.checked = this.trayHoverCard();
      return;
    }
    this.trayHoverCardUpdating.set(true);
    try {
      const dto = await invoke<TrayHoverCardDto>("set_tray_hover_card", {
        enabled: input.checked
      });
      this.trayHoverCard.set(!!dto.enabled);
      input.checked = !!dto.enabled;
    } catch {
      input.checked = this.trayHoverCard();
    } finally {
      this.trayHoverCardUpdating.set(false);
    }
  }

  onLanguageChange(value: string): void {
    this.i18n.setPreference(value as LanguagePreference);
  }

  async onAutostartChange(event: Event): Promise<void> {
    const input = event.target as HTMLInputElement | null;
    if (!input) return;
    const actual = await this.autostartService.setEnabled(input.checked);
    input.checked = actual;
  }

  async onInstallCliTool(): Promise<void> {
    await this.devTools.installCliTool();
  }

  async onUninstallCliTool(): Promise<void> {
    await this.devTools.uninstallCliTool();
  }

  async onCheckForUpdates(): Promise<void> {
    await this.updaterService.checkForUpdates(true);
  }

  async onAutoCheckUpdatesChange(event: Event): Promise<void> {
    const input = event.target as HTMLInputElement | null;
    if (!input) return;
    const saved = await this.updaterService.saveSettings({ autoCheck: input.checked });
    input.checked = saved.autoCheck;
  }

  async onAutoDownloadUpdatesChange(event: Event): Promise<void> {
    const input = event.target as HTMLInputElement | null;
    if (!input) return;
    const saved = await this.updaterService.saveSettings({ autoDownload: input.checked });
    input.checked = saved.autoDownload;
  }

  async onIncludePrereleaseChange(event: Event): Promise<void> {
    const input = event.target as HTMLInputElement | null;
    if (!input) return;
    const saved = await this.updaterService.saveSettings({ includePrerelease: input.checked });
    input.checked = saved.includePrerelease;
  }

  onProxyModeSelect(mode: ProxyMode): void {
    void this.proxySettingsService.setMode(mode, { showFeedback: true });
  }

  onPortFocus(): void {
    this.portFocused = true;
  }

  onPortBlur(): void {
    this.portFocused = false;
    this.onNumberCommit();
  }

  onPortInput(event: Event): void {
    const input = event.target as HTMLInputElement | null;
    if (!input) return;
    this.portInput.set(input.value);
    this.scheduleAutoApply(INPUT_DEBOUNCE_MS);
  }

  onAllowLanChange(event: Event): void {
    const input = event.target as HTMLInputElement | null;
    if (!input) return;
    this.allowLan.set(input.checked);
    this.scheduleAutoApply(TOGGLE_DEBOUNCE_MS);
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
    if (!input.checked && this.parsedMtu() === null) {
      this.mtuInput.set(String(this.proxySettingsService.settings().tun.mtu));
    }
    this.scheduleAutoApply(TOGGLE_DEBOUNCE_MS);
  }

  onTunStackSelect(stack: TunStack): void {
    if (!this.tunEnabled()) return;
    this.tunStack.set(stack);
    this.scheduleAutoApply(TOGGLE_DEBOUNCE_MS);
  }

  onTunStrictRouteChange(event: Event): void {
    const input = event.target as HTMLInputElement | null;
    if (!input) return;
    this.tunStrictRoute.set(input.checked);
    this.scheduleAutoApply(TOGGLE_DEBOUNCE_MS);
  }

  onMtuFocus(): void {
    this.mtuFocused = true;
  }

  onMtuBlur(): void {
    this.mtuFocused = false;
    this.onNumberCommit();
  }

  onMtuInput(event: Event): void {
    const input = event.target as HTMLInputElement | null;
    if (!input) return;
    this.mtuInput.set(input.value);
    this.scheduleAutoApply(INPUT_DEBOUNCE_MS);
  }

  onNumberCommit(): void {
    const draft = this.draftSettings();
    if (!draft) return;
    this.proxySettingsService.scheduleApply(draft, 0);
  }

  openResetModal(scope: ResetScope): void {
    this.resetModalScope.set(scope);
  }

  closeResetModal(): void {
    this.resetModalScope.set(null);
  }

  confirmScopedReset(): void {
    const scope = this.resetModalScope();
    if (!scope) return;
    this.resetModalScope.set(null);

    const current = this.proxySettingsService.settings();
    if (scope === "proxy") {
      this.portFocused = false;
      this.bypassFocused = false;
      const next: ProxySettings = {
        ...current,
        mode: DEFAULT_PROXY_SETTINGS.mode,
        port: DEFAULT_PROXY_SETTINGS.port,
        allowLan: DEFAULT_PROXY_SETTINGS.allowLan,
        systemProxy: DEFAULT_PROXY_SETTINGS.systemProxy,
        systemProxyBypass: []
      };
      this.syncDraftFromSettings(next);
      this.proxySettingsService.scheduleApply(next, 0);
    } else if (scope === "tun") {
      this.mtuFocused = false;
      const next: ProxySettings = {
        ...current,
        tun: { ...DEFAULT_PROXY_SETTINGS.tun }
      };
      this.syncDraftFromSettings(next);
      this.proxySettingsService.scheduleApply(next, 0);
    }
  }

  onBypassFocus(): void {
    this.bypassFocused = true;
  }

  onBypassInput(event: Event): void {
    const textarea = event.target as HTMLTextAreaElement | null;
    if (!textarea) return;
    this.bypassInput.set(textarea.value);
    this.scheduleAutoApply(INPUT_DEBOUNCE_MS);
  }

  onBypassBlur(): void {
    this.bypassFocused = false;
    this.bypassInput.set(formatBypassTextarea(this.parsedBypass()));
    const draft = this.draftSettings();
    if (!draft) return;
    this.proxySettingsService.scheduleApply(draft, 0);
  }

  onClearBypass(): void {
    this.bypassFocused = false;
    this.bypassInput.set("");
    const draft = this.draftSettings();
    if (!draft) return;
    this.proxySettingsService.scheduleApply(draft, 0);
  }

  toggleBuiltinBypass(): void {
    this.showBuiltinBypass.update((v) => !v);
  }

  shortcutActionLabel(action: ShortcutActionKey): string {
    return this.i18n.t(`settings.shortcuts.actions.${action}`);
  }

  shortcutDescLabel(action: ShortcutActionKey): string {
    return this.i18n.t(`settings.shortcuts.descriptions.${action}`);
  }

  shortcutValue(action: ShortcutActionKey): string | null {
    return this.devTools.shortcuts()[action];
  }

  shortcutTokens(action: ShortcutActionKey): string[] {
    return formatAcceleratorTokens(this.shortcutValue(action), this.platform);
  }

  startRecordingShortcut(action: ShortcutActionKey): void {
    this.devTools.clearShortcutsError();
    if (this.recordingShortcut() === action) {
      this.stopRecordingShortcut();
      return;
    }
    this.recordingShortcut.set(action);
    void this.devTools.setShortcutsPaused(true);
  }

  stopRecordingShortcut(): void {
    if (this.recordingShortcut() === null) return;
    this.recordingShortcut.set(null);
    void this.devTools.setShortcutsPaused(false);
  }

  async onShortcutKeyDown(action: ShortcutActionKey, event: KeyboardEvent): Promise<void> {
    if (this.recordingShortcut() !== action) return;
    event.preventDefault();
    event.stopPropagation();

    if (event.code === "Escape") {
      this.stopRecordingShortcut();
      return;
    }

    if (
      (event.code === "Backspace" || event.code === "Delete") &&
      !event.ctrlKey &&
      !event.altKey &&
      !event.shiftKey &&
      !event.metaKey
    ) {
      this.stopRecordingShortcut();
      await this.updateShortcutBinding(action, null);
      return;
    }

    const captured = keyboardEventToAccelerator(event, this.platform);
    if (!captured) return;

    this.stopRecordingShortcut();
    await this.updateShortcutBinding(action, captured.accelerator);
  }

  async clearShortcut(action: ShortcutActionKey, event: Event): Promise<void> {
    event.stopPropagation();
    if (this.recordingShortcut() === action) {
      this.stopRecordingShortcut();
    }
    await this.updateShortcutBinding(action, null);
  }

  private async updateShortcutBinding(
    action: ShortcutActionKey,
    accelerator: string | null
  ): Promise<void> {
    const next: ShortcutSettings = {
      ...this.devTools.shortcuts(),
      [action]: accelerator
    };
    await this.devTools.saveShortcutSettings(next);
  }

  stackLabel(stack: TunStack): string {
    return this.i18n.t(`settings.tun.stacks.${stack}`);
  }

  private scheduleAutoApply(debounceMs: number): void {
    const draft = this.draftSettings();
    if (!draft) {
      this.proxySettingsService.cancelPending();
      this.proxySettingsService.clearFeedback();
      return;
    }
    this.proxySettingsService.scheduleApply(draft, debounceMs);
  }

  private syncDraftFromSettings(source: ProxySettings): void {
    if (!this.portFocused) {
      this.portInput.set(String(source.port));
    }
    this.allowLan.set(source.allowLan);
    this.tunEnabled.set(source.tun.enabled);
    this.tunStack.set(source.tun.stack);
    this.tunStrictRoute.set(source.tun.strictRoute);
    if (!this.mtuFocused) {
      this.mtuInput.set(String(source.tun.mtu));
    }
    if (!this.bypassFocused) {
      this.bypassInput.set(formatBypassTextarea(source.systemProxyBypass ?? []));
    }
  }
}
