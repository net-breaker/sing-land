import {
  ChangeDetectionStrategy,
  Component,
  ElementRef,
  OnDestroy,
  OnInit,
  ViewChild,
  computed,
  effect,
  inject,
  signal
} from "@angular/core";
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
  DEFAULT_DNS_SETTINGS,
  DIRECT_DNS_PRESETS,
  DnsSettings,
  DnsSettingsService,
  FAKEIP_MODES,
  FakeipMode,
  REMOTE_DNS_PRESETS,
  areDnsSettingsEqual,
  isDnsSettingsValid,
  isValidDnsUpstreamUrl
} from "src/app/core/service/dns-settings.service";
import {
  DEFAULT_PROXY_SETTINGS,
  ProxySettings,
  ProxySettingsService,
  TunStack,
  areProxySettingsEqual
} from "src/app/core/service/proxy-settings.service";
import { THEME_PREFERENCES, ThemePreference, ThemeService } from "src/app/core/service/theme.service";
import { UpdaterService } from "src/app/core/service/updater.service";
import { BookmarkScrollController } from "src/app/shared/ui/bookmark-scroll.controller";
import {
  BookmarkDockItem,
  UiBookmarkDockComponent
} from "src/app/shared/ui/ui-bookmark-dock.component";
import { UiIconComponent } from "src/app/shared/ui/ui-icon.component";
import { UiModalComponent } from "src/app/shared/ui/ui-modal.component";
import { SelectOption, UiSelectComponent } from "src/app/shared/ui/ui-select.component";
import { formatTrafficBytes } from "src/app/shared/utils/traffic-format.util";
import {
  formatAcceleratorTokens,
  formatBypassTextarea,
  keyboardEventToAccelerator,
  parseBypassTextarea
} from "./shortcut-input.util";

export type TrayMenuStyle = "panel" | "native";
const TRAY_MENU_STYLES: readonly TrayMenuStyle[] = ["panel", "native"];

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

@Component({
  selector: "app-setting",
  imports: [TranslatePipe, UiBookmarkDockComponent, UiIconComponent, UiModalComponent, UiSelectComponent],
  templateUrl: "./setting.component.html",
  styleUrls: ["./setting.component.less"],
  changeDetection: ChangeDetectionStrategy.OnPush
})
export class SettingComponent implements OnInit, OnDestroy {
  private readonly configManager = inject(ConfigManager);
  readonly i18n = inject(I18nService);
  readonly themeService = inject(ThemeService);
  readonly autostartService = inject(AutostartService);
  readonly proxySettingsService = inject(ProxySettingsService);
  readonly dnsSettingsService = inject(DnsSettingsService);
  readonly updaterService = inject(UpdaterService);
  readonly devTools = inject(DeveloperToolsService);

  @ViewChild("scrollPane") private scrollPaneRef?: ElementRef<HTMLElement>;

  private readonly bookmarkScroll = new BookmarkScrollController();
  readonly highlightedSection = this.bookmarkScroll.highlightedId;

  readonly version = this.configManager.version;
  readonly platform = this.configManager.platform;
  readonly shortcutActions = SHORTCUT_ACTION_KEYS;
  readonly fakeipModes = FAKEIP_MODES;
  readonly remoteDnsPresets = REMOTE_DNS_PRESETS;
  readonly directDnsPresets = DIRECT_DNS_PRESETS;

  readonly applying = computed(
    () =>
      this.proxySettingsService.applying() ||
      this.proxySettingsService.togglingSystemProxy() ||
      this.dnsSettingsService.applying() ||
      this.dnsSettingsService.flushingFakeip() ||
      this.dnsSettingsService.clearingCache() ||
      this.autostartService.updating() ||
      this.updaterService.updatingSettings() ||
      this.devTools.savingShortcuts()
  );
  readonly actionFeedback = computed(() => this.dnsSettingsService.actionFeedback());
  readonly savedFeedback = computed(
    () =>
      this.proxySettingsService.savedFeedback() ||
      this.dnsSettingsService.savedFeedback() ||
      this.autostartService.savedFeedback() ||
      this.updaterService.savedFeedback() ||
      this.devTools.shortcutsSavedFeedback()
  );
  readonly errorMessage = computed(
    () =>
      this.autostartService.errorMessage() ??
      this.updaterService.settingsError() ??
      this.devTools.shortcutsError() ??
      this.dnsSettingsService.errorMessage() ??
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

  readonly tunEnabled = signal<boolean>(DEFAULT_PROXY_SETTINGS.tun.enabled);
  readonly tunStack = signal<TunStack>(DEFAULT_PROXY_SETTINGS.tun.stack);
  readonly tunStrictRoute = signal<boolean>(DEFAULT_PROXY_SETTINGS.tun.strictRoute);
  readonly mtuInput = signal<string>(String(DEFAULT_PROXY_SETTINGS.tun.mtu));
  readonly bypassInput = signal<string>("");
  readonly showBuiltinBypass = signal<boolean>(false);
  readonly recordingShortcut = signal<ShortcutActionKey | null>(null);

  readonly dnsDisableIpv6 = signal<boolean>(DEFAULT_DNS_SETTINGS.disableIpv6);
  readonly dnsDisableCache = signal<boolean>(DEFAULT_DNS_SETTINGS.disableCache);
  readonly dnsFakeipMode = signal<FakeipMode>(DEFAULT_DNS_SETTINGS.fakeipMode);
  readonly dnsCustomUpstreamEnabled = signal<boolean>(DEFAULT_DNS_SETTINGS.customUpstreamEnabled);
  readonly dnsRemoteServer = signal<string>(DEFAULT_DNS_SETTINGS.remoteServer);
  readonly dnsDirectServer = signal<string>(DEFAULT_DNS_SETTINGS.directServer);
  readonly clearCacheModalOpen = signal<boolean>(false);

  private mtuFocused = false;
  private bypassFocused = false;
  private dnsRemoteFocused = false;
  private dnsDirectFocused = false;

  constructor() {
    effect(() => {
      const current = this.proxySettingsService.settings();
      this.syncDraftFromSettings(current);
    });
    effect(() => {
      const currentDns = this.dnsSettingsService.settings();
      this.syncDraftFromDnsSettings(currentDns);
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

  readonly parsedMtu = computed(() => parseStrictInt(this.mtuInput(), 1280, 65535));
  readonly mtuInvalid = computed(() => this.parsedMtu() === null);
  readonly parsedBypass = computed(() => parseBypassTextarea(this.bypassInput()));

  readonly draftSettings = computed<ProxySettings | null>(() => {
    const mtu = this.parsedMtu();
    if (mtu === null) {
      return null;
    }
    const current = this.proxySettingsService.settings();
    return {
      mode: current.mode,
      port: current.port,
      allowLan: current.allowLan,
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

  readonly dnsRemoteInvalid = computed(() => {
    if (!this.dnsCustomUpstreamEnabled()) return false;
    const raw = this.dnsRemoteServer().trim();
    return raw.length > 0 && !isValidDnsUpstreamUrl(raw);
  });

  readonly dnsDirectInvalid = computed(() => {
    if (!this.dnsCustomUpstreamEnabled()) return false;
    const raw = this.dnsDirectServer().trim();
    return raw.length > 0 && !isValidDnsUpstreamUrl(raw);
  });

  readonly dnsUpstreamMissing = computed(() => {
    if (!this.dnsCustomUpstreamEnabled()) return false;
    return this.dnsRemoteServer().trim().length === 0 && this.dnsDirectServer().trim().length === 0;
  });

  readonly dnsDraftSettings = computed<DnsSettings | null>(() => {
    const candidate: DnsSettings = {
      disableIpv6: this.dnsDisableIpv6(),
      disableCache: this.dnsDisableCache(),
      fakeipMode: this.dnsFakeipMode(),
      customUpstreamEnabled: this.dnsCustomUpstreamEnabled(),
      remoteServer: this.dnsRemoteServer().trim(),
      directServer: this.dnsDirectServer().trim()
    };
    return isDnsSettingsValid(candidate) ? candidate : null;
  });

  readonly dnsOverview = this.dnsSettingsService.overview;

  readonly showFakeipTunHint = computed(
    () => this.dnsOverview().fakeip.enabled && !this.tunEnabled()
  );

  readonly bookmarkItems = computed<BookmarkDockItem[]>(() => {
    const shortcuts = this.devTools.shortcuts();
    const configuredShortcuts = this.shortcutActions.filter((key) => !!shortcuts[key]).length;
    const systemProxyOn = this.proxySettingsService.systemProxy();
    const bypassCount = this.parsedBypass().length;
    const tunOn = this.tunEnabled();

    return [
      {
        id: "general",
        label: this.i18n.t("settings.general.title"),
        subtitle: `${this.themeLabel(this.themeService.preference())} · ${this.i18n.getLocaleLabel(this.i18n.locale())}`
      },
      {
        id: "system-proxy",
        label: this.i18n.t("settings.systemProxy.title"),
        subtitle: this.i18n.t(
          systemProxyOn ? "settings.dns.status.enabled" : "settings.dns.status.disabled"
        ),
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
        id: "dns",
        label: this.i18n.t("settings.dns.title"),
        subtitle: this.dnsStrategyLabel(this.dnsOverview().effectiveStrategy)
      },
      {
        id: "shortcuts",
        label: this.i18n.t("settings.shortcuts.title"),
        subtitle: `${configuredShortcuts} / ${this.shortcutActions.length}`
      },
      {
        id: "updates",
        label: this.i18n.t("settings.updates.title"),
        subtitle: `v${this.version}`
      }
    ];
  });

  readonly bookmarkSectionIds = computed<string[]>(() =>
    this.bookmarkItems().map((item) => item.id)
  );

  readonly activeBookmarkId = computed<string | null>(() =>
    this.bookmarkScroll.resolveActive(this.bookmarkSectionIds())
  );

  readonly isDefault = computed(() => {
    const draft = this.draftSettings();
    const dnsDraft = this.dnsDraftSettings();
    if (!draft || !dnsDraft) {
      return false;
    }
    return (
      areProxySettingsEqual(draft, DEFAULT_PROXY_SETTINGS) &&
      areDnsSettingsEqual(dnsDraft, DEFAULT_DNS_SETTINGS)
    );
  });

  ngOnInit(): void {
    void this.proxySettingsService.load();
    void this.dnsSettingsService.load().then(() => this.dnsSettingsService.refreshOverview());
    void this.autostartService.load();
    void this.loadTrayMenuStyle();
    void this.loadTrayHoverCard();
    void this.updaterService.loadSettings();
    void this.devTools.loadShortcutSettings();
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

  onResetDefaults(): void {
    this.mtuFocused = false;
    this.bypassFocused = false;
    this.dnsRemoteFocused = false;
    this.dnsDirectFocused = false;
    this.syncDraftFromSettings(DEFAULT_PROXY_SETTINGS);
    this.syncDraftFromDnsSettings(DEFAULT_DNS_SETTINGS);
    this.proxySettingsService.scheduleApply(DEFAULT_PROXY_SETTINGS, 0);
    this.dnsSettingsService.scheduleApply(DEFAULT_DNS_SETTINGS, 0);
  }

  onDnsDisableIpv6Change(event: Event): void {
    const input = event.target as HTMLInputElement | null;
    if (!input) return;
    this.dnsDisableIpv6.set(input.checked);
    this.scheduleDnsAutoApply(TOGGLE_DEBOUNCE_MS);
  }

  onDnsDisableCacheChange(event: Event): void {
    const input = event.target as HTMLInputElement | null;
    if (!input) return;
    this.dnsDisableCache.set(input.checked);
    this.scheduleDnsAutoApply(TOGGLE_DEBOUNCE_MS);
  }

  onFakeipModeSelect(mode: FakeipMode): void {
    this.dnsFakeipMode.set(mode);
    this.scheduleDnsAutoApply(TOGGLE_DEBOUNCE_MS);
  }

  onDnsCustomUpstreamChange(event: Event): void {
    const input = event.target as HTMLInputElement | null;
    if (!input) return;
    this.dnsCustomUpstreamEnabled.set(input.checked);
    if (
      input.checked &&
      !this.dnsRemoteServer().trim() &&
      !this.dnsDirectServer().trim()
    ) {
      this.dnsRemoteServer.set(REMOTE_DNS_PRESETS[0].value);
    }
    this.scheduleDnsAutoApply(TOGGLE_DEBOUNCE_MS);
  }

  onDnsRemoteFocus(): void {
    this.dnsRemoteFocused = true;
  }

  onDnsRemoteInput(event: Event): void {
    const input = event.target as HTMLInputElement | null;
    if (!input) return;
    this.dnsRemoteServer.set(input.value);
    this.scheduleDnsAutoApply(INPUT_DEBOUNCE_MS);
  }

  onDnsRemoteBlur(): void {
    this.dnsRemoteFocused = false;
    this.onDnsCommit();
  }

  onDnsDirectFocus(): void {
    this.dnsDirectFocused = true;
  }

  onDnsDirectInput(event: Event): void {
    const input = event.target as HTMLInputElement | null;
    if (!input) return;
    this.dnsDirectServer.set(input.value);
    this.scheduleDnsAutoApply(INPUT_DEBOUNCE_MS);
  }

  onDnsDirectBlur(): void {
    this.dnsDirectFocused = false;
    this.onDnsCommit();
  }

  onSelectRemotePreset(url: string): void {
    this.dnsRemoteFocused = false;
    this.dnsRemoteServer.set(url);
    this.scheduleDnsAutoApply(0);
  }

  onSelectDirectPreset(url: string): void {
    this.dnsDirectFocused = false;
    this.dnsDirectServer.set(url);
    this.scheduleDnsAutoApply(0);
  }

  onClearDirectServer(): void {
    this.dnsDirectFocused = false;
    this.dnsDirectServer.set("");
    this.scheduleDnsAutoApply(0);
  }

  onDnsCommit(): void {
    const draft = this.dnsDraftSettings();
    if (!draft) return;
    this.dnsSettingsService.scheduleApply(draft, 0);
  }

  onRefreshDnsOverview(): void {
    void this.dnsSettingsService.refreshOverview();
  }

  async onFlushFakeipCache(): Promise<void> {
    await this.dnsSettingsService.flushFakeipCache();
  }

  openClearCacheModal(): void {
    this.clearCacheModalOpen.set(true);
  }

  closeClearCacheModal(): void {
    if (!this.dnsSettingsService.clearingCache()) {
      this.clearCacheModalOpen.set(false);
    }
  }

  async confirmClearCacheDb(): Promise<void> {
    const res = await this.dnsSettingsService.clearCacheDb();
    if (res !== null) {
      this.clearCacheModalOpen.set(false);
    }
  }

  fakeipModeLabel(mode: FakeipMode): string {
    return this.i18n.t(`settings.dns.fakeipModes.${mode}`);
  }

  dnsStrategyLabel(strategy: string): string {
    switch (strategy) {
      case "ipv4_only":
        return this.i18n.t("settings.dns.strategies.ipv4_only");
      case "prefer_ipv4":
        return this.i18n.t("settings.dns.strategies.prefer_ipv4");
      case "prefer_ipv6":
        return this.i18n.t("settings.dns.strategies.prefer_ipv6");
      case "ipv6_only":
        return this.i18n.t("settings.dns.strategies.ipv6_only");
      default:
        return this.i18n.t("settings.dns.strategies.default");
    }
  }

  dnsServerRoleLabel(role: string): string {
    switch (role) {
      case "remote":
      case "direct":
      case "fakeip":
      case "bootstrap":
      case "special":
        return this.i18n.t(`settings.dns.roles.${role}`);
      default:
        return this.i18n.t("settings.dns.roles.other");
    }
  }

  formatCacheSize(bytes: number): string {
    return formatTrafficBytes(bytes);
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

  private scheduleDnsAutoApply(debounceMs: number): void {
    const draft = this.dnsDraftSettings();
    if (!draft) {
      this.dnsSettingsService.cancelPending();
      this.dnsSettingsService.clearFeedback();
      return;
    }
    this.dnsSettingsService.scheduleApply(draft, debounceMs);
  }

  private syncDraftFromSettings(source: ProxySettings): void {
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

  private syncDraftFromDnsSettings(source: DnsSettings): void {
    this.dnsDisableIpv6.set(source.disableIpv6);
    this.dnsDisableCache.set(source.disableCache);
    this.dnsFakeipMode.set(source.fakeipMode);
    this.dnsCustomUpstreamEnabled.set(source.customUpstreamEnabled);
    if (!this.dnsRemoteFocused) {
      this.dnsRemoteServer.set(source.remoteServer);
    }
    if (!this.dnsDirectFocused) {
      this.dnsDirectServer.set(source.directServer);
    }
  }
}
