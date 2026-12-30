import { ChangeDetectionStrategy, Component, OnInit, computed, effect, inject, signal } from "@angular/core";
import { I18nService } from "src/app/core/i18n/i18n.service";
import { LanguagePreference } from "src/app/core/i18n/i18n.types";
import { TranslatePipe } from "src/app/core/i18n/translate.pipe";
import { ConfigManager } from "src/app/core/manager/config.manager";
import { AutostartService } from "src/app/core/service/autostart.service";
import {
  DEFAULT_PROXY_SETTINGS,
  ProxySettings,
  ProxySettingsService,
  TunStack,
  areProxySettingsEqual
} from "src/app/core/service/proxy-settings.service";
import { THEME_PREFERENCES, ThemePreference, ThemeService } from "src/app/core/service/theme.service";
import { UpdaterService } from "src/app/core/service/updater.service";
import { UiIconComponent } from "src/app/shared/ui/ui-icon.component";
import { SelectOption, UiSelectComponent } from "src/app/shared/ui/ui-select.component";

const TUN_STACKS: readonly TunStack[] = ["mixed", "system", "gvisor"];
const TOGGLE_DEBOUNCE_MS = 350;
const INPUT_DEBOUNCE_MS = 650;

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
  imports: [TranslatePipe, UiIconComponent, UiSelectComponent],
  templateUrl: "./setting.component.html",
  styleUrls: ["./setting.component.less"],
  changeDetection: ChangeDetectionStrategy.OnPush
})
export class SettingComponent implements OnInit {
  private readonly configManager = inject(ConfigManager);
  readonly i18n = inject(I18nService);
  readonly themeService = inject(ThemeService);
  readonly autostartService = inject(AutostartService);
  readonly proxySettingsService = inject(ProxySettingsService);
  readonly updaterService = inject(UpdaterService);

  readonly version = this.configManager.version;

  readonly applying = computed(
    () =>
      this.proxySettingsService.applying() ||
      this.proxySettingsService.togglingSystemProxy() ||
      this.autostartService.updating() ||
      this.updaterService.updatingSettings()
  );
  readonly savedFeedback = computed(
    () =>
      this.proxySettingsService.savedFeedback() ||
      this.autostartService.savedFeedback() ||
      this.updaterService.savedFeedback()
  );
  readonly errorMessage = computed(
    () =>
      this.autostartService.errorMessage() ??
      this.updaterService.settingsError() ??
      this.proxySettingsService.errorMessage()
  );

  readonly themes = THEME_PREFERENCES;
  readonly tunStacks = TUN_STACKS;

  readonly proxyMode = this.proxySettingsService.mode;
  readonly portInput = signal<string>(String(DEFAULT_PROXY_SETTINGS.port));
  readonly allowLan = signal<boolean>(DEFAULT_PROXY_SETTINGS.allowLan);
  readonly systemProxy = this.proxySettingsService.systemProxy;
  readonly tunEnabled = signal<boolean>(DEFAULT_PROXY_SETTINGS.tun.enabled);
  readonly tunStack = signal<TunStack>(DEFAULT_PROXY_SETTINGS.tun.stack);
  readonly tunStrictRoute = signal<boolean>(DEFAULT_PROXY_SETTINGS.tun.strictRoute);
  readonly mtuInput = signal<string>(String(DEFAULT_PROXY_SETTINGS.tun.mtu));

  private portFocused = false;
  private mtuFocused = false;

  constructor() {
    effect(() => {
      const current = this.proxySettingsService.settings();
      this.syncDraftFromSettings(current);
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

  readonly draftSettings = computed<ProxySettings | null>(() => {
    const port = this.parsedPort();
    const mtu = this.parsedMtu();
    if (port === null || mtu === null) {
      return null;
    }
    return {
      mode: this.proxyMode(),
      port,
      allowLan: this.allowLan(),
      systemProxy: this.systemProxy(),
      tun: {
        enabled: this.tunEnabled(),
        stack: this.tunStack(),
        strictRoute: this.tunStrictRoute(),
        mtu
      }
    };
  });

  readonly isDefault = computed(() => {
    const draft = this.draftSettings();
    if (!draft) {
      return false;
    }
    return areProxySettingsEqual(draft, DEFAULT_PROXY_SETTINGS);
  });

  ngOnInit(): void {
    void this.proxySettingsService.load();
    void this.autostartService.load();
    void this.updaterService.loadSettings();
  }

  onThemeSelect(theme: ThemePreference): void {
    this.themeService.setPreference(theme);
  }

  themeLabel(theme: ThemePreference): string {
    return this.i18n.t(`settings.general.themes.${theme}`);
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
    this.portFocused = false;
    this.mtuFocused = false;
    this.syncDraftFromSettings(DEFAULT_PROXY_SETTINGS);
    this.proxySettingsService.scheduleApply(DEFAULT_PROXY_SETTINGS, 0);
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
  }
}
