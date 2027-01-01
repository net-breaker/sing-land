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
import { RouterLink } from "@angular/router";
import { I18nService } from "src/app/core/i18n/i18n.service";
import { TranslatePipe } from "src/app/core/i18n/translate.pipe";
import { NotificationProvider } from "src/app/core/provider/notification.provider";
import {
  CustomHostEntry,
  CustomHostsService,
  formatCustomHostsAsText,
  normalizeHostDomainInput,
  splitIpListInput
} from "src/app/core/service/custom-hosts.service";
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
import { ProxySettingsService } from "src/app/core/service/proxy-settings.service";
import { BookmarkScrollController } from "src/app/shared/ui/bookmark-scroll.controller";
import {
  BookmarkDockItem,
  UiBookmarkDockComponent
} from "src/app/shared/ui/ui-bookmark-dock.component";
import { UiIconComponent } from "src/app/shared/ui/ui-icon.component";
import { UiModalComponent } from "src/app/shared/ui/ui-modal.component";
import { formatTrafficBytes } from "src/app/shared/utils/traffic-format.util";

type DnsPageTab = "settings" | "hosts";

const TOGGLE_DEBOUNCE_MS = 350;
const INPUT_DEBOUNCE_MS = 650;

@Component({
  selector: "app-dns",
  standalone: true,
  imports: [RouterLink, TranslatePipe, UiBookmarkDockComponent, UiIconComponent, UiModalComponent],
  templateUrl: "./dns.component.html",
  styleUrls: ["./dns.component.less"],
  changeDetection: ChangeDetectionStrategy.OnPush
})
export class DnsComponent implements OnInit, OnDestroy {
  @ViewChild("scrollPane") private scrollPaneRef?: ElementRef<HTMLElement>;

  readonly dnsSettingsService = inject(DnsSettingsService);
  readonly customHostsService = inject(CustomHostsService);
  readonly proxySettingsService = inject(ProxySettingsService);
  private readonly notificationProvider = inject(NotificationProvider);
  private readonly i18n = inject(I18nService);
  private readonly bookmarkScroll = new BookmarkScrollController();

  readonly activeTab = signal<DnsPageTab>("settings");
  readonly highlightedSection = this.bookmarkScroll.highlightedId;
  readonly hostsSearch = signal("");
  readonly enablingTun = signal(false);

  readonly fakeipModes = FAKEIP_MODES;
  readonly remoteDnsPresets = REMOTE_DNS_PRESETS;
  readonly directDnsPresets = DIRECT_DNS_PRESETS;

  // DNS Settings draft state
  readonly dnsDisableIpv6 = signal<boolean>(DEFAULT_DNS_SETTINGS.disableIpv6);
  readonly dnsDisableCache = signal<boolean>(DEFAULT_DNS_SETTINGS.disableCache);
  readonly dnsFakeipMode = signal<FakeipMode>(DEFAULT_DNS_SETTINGS.fakeipMode);
  readonly dnsCustomUpstreamEnabled = signal<boolean>(DEFAULT_DNS_SETTINGS.customUpstreamEnabled);
  readonly dnsRemoteServer = signal<string>(DEFAULT_DNS_SETTINGS.remoteServer);
  readonly dnsDirectServer = signal<string>(DEFAULT_DNS_SETTINGS.directServer);
  readonly clearCacheModalOpen = signal<boolean>(false);

  // Custom Hosts modals state
  readonly hostEditorOpen = signal(false);
  readonly editingHost = signal<CustomHostEntry | null>(null);
  readonly draftDomain = signal("");
  readonly draftIps = signal("");
  readonly draftRemark = signal("");
  readonly draftEnabled = signal(true);
  readonly hostEditorError = signal<string | null>(null);

  readonly hostImportOpen = signal(false);
  readonly hostImportText = signal("");
  readonly hostImportParsing = signal(false);
  readonly hostImportError = signal<string | null>(null);

  readonly hostDeleteTarget = signal<CustomHostEntry | null>(null);
  readonly copiedHosts = signal(false);

  private dnsRemoteFocused = false;
  private dnsDirectFocused = false;

  readonly dnsOverview = this.dnsSettingsService.overview;

  readonly applying = computed(
    () =>
      this.dnsSettingsService.applying() ||
      this.dnsSettingsService.flushingFakeip() ||
      this.dnsSettingsService.clearingCache() ||
      this.customHostsService.applying() ||
      this.proxySettingsService.applying()
  );

  readonly actionFeedback = computed(() => this.dnsSettingsService.actionFeedback());

  readonly savedFeedback = computed(
    () =>
      this.dnsSettingsService.savedFeedback() ||
      this.customHostsService.savedFeedback() ||
      this.proxySettingsService.savedFeedback()
  );

  readonly errorMessage = computed(
    () =>
      this.dnsSettingsService.errorMessage() ??
      this.customHostsService.errorMessage() ??
      this.proxySettingsService.errorMessage()
  );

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

  readonly isDnsDefault = computed(() => {
    const draft = this.dnsDraftSettings();
    return draft !== null && areDnsSettingsEqual(draft, DEFAULT_DNS_SETTINGS);
  });

  readonly showFakeipTunHint = computed(
    () => this.dnsOverview().fakeip.enabled && !this.proxySettingsService.tunEnabled()
  );

  readonly showEffectiveSection = computed(
    () =>
      this.dnsOverview().servers.length > 0 ||
      !this.dnsOverview().hasProfile ||
      this.showFakeipTunHint()
  );

  readonly bookmarkItems = computed<BookmarkDockItem[]>(() => {
    const overview = this.dnsOverview();
    const items: BookmarkDockItem[] = [];

    if (this.showEffectiveSection()) {
      items.push({
        id: "effective",
        label: this.i18n.t("dns.sections.effective"),
        subtitle:
          overview.servers.length > 0
            ? overview.effectiveStrategy || this.fakeipModeLabel(this.dnsFakeipMode())
            : this.i18n.t("settings.dns.status.noProfile")
      });
    }

    items.push(
      {
        id: "overrides",
        label: this.i18n.t("dns.sections.overrides"),
        subtitle: `${this.i18n.t("settings.dns.status.fakeip")}: ${this.fakeipModeLabel(this.dnsFakeipMode())}`
      },
      {
        id: "maintenance",
        label: this.i18n.t("dns.sections.maintenance"),
        subtitle: overview.cacheFile.exists
          ? this.formatCacheSize(overview.cacheFile.sizeBytes)
          : this.i18n.t("settings.dns.status.cacheEmpty")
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

  readonly showBookmarkDock = computed(
    () => this.activeTab() === "settings" && this.bookmarkItems().length > 1
  );

  readonly isEditingHost = computed(() => this.editingHost() !== null);

  readonly filteredHosts = computed(() => {
    const q = this.hostsSearch().trim().toLowerCase();
    const list = this.customHostsService.entries();
    if (!q) return list;
    return list.filter(
      (item) =>
        item.domain.toLowerCase().includes(q) ||
        item.remark.toLowerCase().includes(q) ||
        item.ips.some((ip) => ip.toLowerCase().includes(q))
    );
  });

  constructor() {
    effect(() => {
      this.syncDraftFromDnsSettings(this.dnsSettingsService.settings());
    });
  }

  ngOnInit(): void {
    void this.proxySettingsService.load();
    void this.dnsSettingsService.load().then(() => this.dnsSettingsService.refreshOverview());
    void this.customHostsService.load();
  }

  ngOnDestroy(): void {
    this.bookmarkScroll.destroy();
  }

  setTab(tab: DnsPageTab): void {
    this.activeTab.set(tab);
    if (tab === "settings") {
      requestAnimationFrame(() => {
        this.bookmarkScroll.syncFromScroll(
          this.scrollPaneRef?.nativeElement,
          this.bookmarkSectionIds()
        );
      });
    }
  }

  jumpToSection(sectionId: string): void {
    this.bookmarkScroll.jumpTo(this.scrollPaneRef?.nativeElement, sectionId);
  }

  onBodyScroll(): void {
    if (this.activeTab() !== "settings") return;
    this.bookmarkScroll.onScroll(this.scrollPaneRef?.nativeElement, this.bookmarkSectionIds());
  }

  onBodyManualInteract(): void {
    this.bookmarkScroll.onManualInteract();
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

  // --- DNS Settings handlers ---

  onResetDnsDefaults(): void {
    this.dnsRemoteFocused = false;
    this.dnsDirectFocused = false;
    this.syncDraftFromDnsSettings(DEFAULT_DNS_SETTINGS);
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
    if (input.checked && !this.dnsRemoteServer().trim() && !this.dnsDirectServer().trim()) {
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

  // --- Custom Hosts handlers ---

  onHostsSearchInput(event: Event): void {
    this.hostsSearch.set((event.target as HTMLInputElement).value);
  }

  clearHostsSearch(): void {
    this.hostsSearch.set("");
  }

  openAddHostModal(): void {
    this.editingHost.set(null);
    this.draftDomain.set("");
    this.draftIps.set("");
    this.draftRemark.set("");
    this.draftEnabled.set(true);
    this.hostEditorError.set(null);
    this.hostEditorOpen.set(true);
  }

  openEditHostModal(entry: CustomHostEntry): void {
    this.editingHost.set(entry);
    this.draftDomain.set(entry.domain);
    this.draftIps.set(entry.ips.join(", "));
    this.draftRemark.set(entry.remark);
    this.draftEnabled.set(entry.enabled);
    this.hostEditorError.set(null);
    this.hostEditorOpen.set(true);
  }

  closeHostEditorModal(): void {
    this.hostEditorOpen.set(false);
  }

  async confirmHostEditorModal(): Promise<void> {
    const domain = normalizeHostDomainInput(this.draftDomain());
    if (!domain || /\s/.test(domain) || domain.includes("*") || domain.includes("://")) {
      this.hostEditorError.set(this.i18n.t("dns.hosts.errors.domainInvalid"));
      return;
    }

    const ips = splitIpListInput(this.draftIps());
    if (ips.length === 0) {
      this.hostEditorError.set(this.i18n.t("dns.hosts.errors.ipsRequired"));
      return;
    }

    const editing = this.editingHost();
    const editingDomainLower = editing?.domain.toLowerCase();
    const dup = this.customHostsService
      .entries()
      .some(
        (item) =>
          item.domain.toLowerCase() === domain && item.domain.toLowerCase() !== editingDomainLower
      );
    if (dup) {
      this.hostEditorError.set(this.i18n.t("dns.hosts.errors.domainDuplicate"));
      return;
    }

    this.hostEditorError.set(null);
    const nextEntry: CustomHostEntry = {
      id: editing?.id ?? `host-${Date.now()}`,
      enabled: this.draftEnabled(),
      domain,
      ips,
      remark: this.draftRemark().trim()
    };

    const ok = editing
      ? await this.customHostsService.updateEntry(nextEntry)
      : await this.customHostsService.addEntry(nextEntry);
    if (ok) {
      this.hostEditorOpen.set(false);
    } else if (this.customHostsService.errorMessage()) {
      this.hostEditorError.set(this.customHostsService.errorMessage());
    }
  }

  async onToggleHostEnabled(entry: CustomHostEntry, event: Event): Promise<void> {
    const checked = (event.target as HTMLInputElement).checked;
    await this.customHostsService.toggleEntry(entry.id, checked);
  }

  requestDeleteHost(entry: CustomHostEntry): void {
    this.hostDeleteTarget.set(entry);
  }

  cancelDeleteHost(): void {
    this.hostDeleteTarget.set(null);
  }

  async confirmDeleteHost(): Promise<void> {
    const target = this.hostDeleteTarget();
    if (!target) return;
    const ok = await this.customHostsService.deleteEntry(target.id);
    if (ok) {
      this.hostDeleteTarget.set(null);
    }
  }

  openBatchImportModal(): void {
    this.hostImportText.set("");
    this.hostImportError.set(null);
    this.hostImportOpen.set(true);
  }

  closeBatchImportModal(): void {
    this.hostImportOpen.set(false);
  }

  async confirmBatchImport(): Promise<void> {
    const raw = this.hostImportText().trim();
    if (!raw || this.hostImportParsing()) return;

    this.hostImportParsing.set(true);
    this.hostImportError.set(null);
    try {
      const parsed = await this.customHostsService.parseHostsText(raw);
      const ok = await this.customHostsService.importEntries(parsed);
      if (ok) {
        this.hostImportOpen.set(false);
        this.notificationProvider.notification(
          this.i18n.t("dns.hosts.notify.importSuccessTitle"),
          this.i18n.t("dns.hosts.notify.importSuccessBody", { count: parsed.length })
        );
      } else if (this.customHostsService.errorMessage()) {
        this.hostImportError.set(this.customHostsService.errorMessage());
      }
    } catch (err) {
      this.hostImportError.set(err instanceof Error ? err.message : String(err));
    } finally {
      this.hostImportParsing.set(false);
    }
  }

  async copyAsHostsText(): Promise<void> {
    const text = formatCustomHostsAsText(this.customHostsService.entries());
    if (!text) return;
    try {
      await navigator.clipboard.writeText(text);
      this.copiedHosts.set(true);
      setTimeout(() => this.copiedHosts.set(false), 1800);
    } catch {
      // ignore clipboard errors
    }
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
