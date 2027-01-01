import {
  ChangeDetectionStrategy,
  Component,
  DestroyRef,
  computed,
  effect,
  inject,
  signal
} from "@angular/core";
import { toSignal } from "@angular/core/rxjs-interop";
import { RouterLink } from "@angular/router";
import { I18nService } from "src/app/core/i18n/i18n.service";
import { TranslatePipe } from "src/app/core/i18n/translate.pipe";
import { NotificationProvider } from "src/app/core/provider/notification.provider";
import {
  AppMetadataDto,
  AppMetadataService,
  resolveAppDisplayName
} from "src/app/core/service/app-metadata.service";
import { ConnectionRecord, ConnectionsService } from "src/app/core/service/connections.service";
import { ProfilesService } from "src/app/core/service/profiles.service";
import { ProxySettingsService } from "src/app/core/service/proxy-settings.service";
import { RulesService } from "src/app/core/service/rules.service";
import { SingboxService } from "src/app/core/service/singbox.service";
import { formatError, isPrivilegeRequiredError } from "src/app/core/utils/error.util";
import {
  ContextMenuItem,
  UiContextMenuComponent
} from "src/app/shared/ui/ui-context-menu.component";
import { UiIconComponent } from "src/app/shared/ui/ui-icon.component";
import { UiModalComponent } from "src/app/shared/ui/ui-modal.component";
import { SelectOption, UiSelectComponent } from "src/app/shared/ui/ui-select.component";
import {
  ConnectionDetailModalComponent,
  DetailQuickRuleRequest
} from "./connection-detail-modal/connection-detail-modal.component";
import { formatTrafficBytes, formatTrafficSpeed } from "./connection-format.util";
import {
  ConnectionGroupItemComponent,
  GroupQuickRuleEvent
} from "./connection-group-item/connection-group-item.component";
import {
  ConnectionGroupSortMode,
  ConnectionGroupSummary,
  ConnectionViewMode,
  buildConnectionGroups,
  mergeActiveAndClosedConnections
} from "./connection-group.util";
import {
  ConnectionItemComponent,
  ConnectionQuickMenuEvent
} from "./connection-item/connection-item.component";
import {
  QuickRulePreset,
  QuickRuleTarget,
  extractConnectionQuickTargets,
  findMatchingQuickRule
} from "./connection-quick-rule.util";

export type ConnectionsTab = "active" | "closed" | "all";
export type NetworkFilter = "ALL" | "TCP" | "UDP";
export type ConnectionSortMode = "latest" | "download" | "upload" | "speed" | "host";

interface QuickMenuState {
  open: boolean;
  x: number;
  y: number;
  connection: ConnectionRecord | null;
}

interface QuickRuleFeedback {
  message: string;
  nonRuleMode: boolean;
}

function matchesSearch(
  conn: ConnectionRecord,
  query: string,
  appMetadata: ReadonlyMap<string, AppMetadataDto>
): boolean {
  const appName = conn.processName
    ? resolveAppDisplayName(conn.metadata.processPath, conn.processName, appMetadata)
    : "";
  const haystack = [
    conn.hostDisplay,
    conn.destinationDisplay,
    conn.sourceDisplay,
    conn.metadata.host,
    conn.metadata.destinationIP,
    conn.metadata.sourceIP,
    conn.metadata.processPath,
    conn.processName,
    appName,
    conn.chainText,
    conn.ruleText,
    conn.network,
    conn.inboundType
  ];
  return haystack.some((field) => field && field.toLowerCase().includes(query));
}

function compareConnections(
  a: ConnectionRecord,
  b: ConnectionRecord,
  sortMode: ConnectionSortMode
): number {
  switch (sortMode) {
    case "download":
      return b.download - a.download || b.startMs - a.startMs;
    case "upload":
      return b.upload - a.upload || b.startMs - a.startMs;
    case "speed": {
      const aSpeed = a.downloadSpeed + a.uploadSpeed;
      const bSpeed = b.downloadSpeed + b.uploadSpeed;
      return bSpeed - aSpeed || b.download - a.download;
    }
    case "host":
      return a.hostDisplay.localeCompare(b.hostDisplay) || b.startMs - a.startMs;
    case "latest":
    default: {
      const aTime = a.closedAtMs ?? a.startMs;
      const bTime = b.closedAtMs ?? b.startMs;
      return bTime - aTime;
    }
  }
}

@Component({
  selector: "app-connections",
  imports: [
    RouterLink,
    UiIconComponent,
    UiModalComponent,
    UiSelectComponent,
    UiContextMenuComponent,
    ConnectionItemComponent,
    ConnectionGroupItemComponent,
    ConnectionDetailModalComponent,
    TranslatePipe
  ],
  templateUrl: "./connections.component.html",
  styleUrls: ["./connections.component.less"],
  changeDetection: ChangeDetectionStrategy.OnPush
})
export class ConnectionsComponent {
  private readonly destroyRef = inject(DestroyRef);
  private readonly i18n = inject(I18nService);
  private readonly profilesService = inject(ProfilesService);
  private readonly singboxService = inject(SingboxService);
  private readonly notificationProvider = inject(NotificationProvider);

  readonly connectionsService = inject(ConnectionsService);
  readonly rulesService = inject(RulesService);
  readonly proxySettingsService = inject(ProxySettingsService);
  readonly appMetadataService = inject(AppMetadataService);

  readonly networkFilters: readonly NetworkFilter[] = ["ALL", "TCP", "UDP"];
  readonly viewModes: readonly ConnectionViewMode[] = ["list", "app", "domain"];
  readonly sortOptions: readonly ConnectionSortMode[] = ["latest", "download", "upload", "speed", "host"];
  readonly groupSortOptions: readonly ConnectionGroupSortMode[] = [
    "total",
    "speed",
    "download",
    "upload",
    "count",
    "name"
  ];

  readonly viewMode = signal<ConnectionViewMode>("list");
  /** Null means follow smart default per view (list -> active, grouped -> all). */
  readonly statusOverride = signal<ConnectionsTab | null>(null);
  readonly networkFilter = signal<NetworkFilter>("ALL");
  readonly sortMode = signal<ConnectionSortMode>("latest");
  readonly groupSortMode = signal<ConnectionGroupSortMode>("total");
  readonly searchQuery = signal("");
  readonly closeAllModalOpen = signal(false);
  readonly startingCore = signal(false);

  private readonly selectedProfile = toSignal(this.profilesService.profileSelectedChanged$, {
    initialValue: this.profilesService.selectedProfile
  });
  readonly hasSelectedProfile = computed(() => Boolean(this.selectedProfile()));

  readonly selectedConnectionId = signal<string | null>(null);
  private readonly selectedConnectionFallback = signal<ConnectionRecord | null>(null);
  readonly expandedGroupKeys = signal<ReadonlySet<string>>(new Set());
  readonly closingGroupKeys = signal<ReadonlySet<string>>(new Set());
  readonly quickRuleFeedback = signal<QuickRuleFeedback | null>(null);
  readonly quickMenu = signal<QuickMenuState>({
    open: false,
    x: 0,
    y: 0,
    connection: null
  });

  private feedbackTimer: ReturnType<typeof setTimeout> | null = null;

  readonly formatBytes = formatTrafficBytes;
  readonly formatSpeed = formatTrafficSpeed;

  readonly defaultTabForView = computed<ConnectionsTab>(() =>
    this.viewMode() === "list" ? "active" : "all"
  );

  readonly activeTab = computed<ConnectionsTab>(
    () => this.statusOverride() ?? this.defaultTabForView()
  );

  readonly allConnectionsCount = computed<number>(
    () =>
      mergeActiveAndClosedConnections(
        this.connectionsService.activeConnections(),
        this.connectionsService.closedConnections()
      ).length
  );

  readonly sourceConnections = computed<ConnectionRecord[]>(() => {
    switch (this.activeTab()) {
      case "closed":
        return this.connectionsService.closedConnections();
      case "all":
        return mergeActiveAndClosedConnections(
          this.connectionsService.activeConnections(),
          this.connectionsService.closedConnections()
        );
      case "active":
      default:
        return this.connectionsService.activeConnections();
    }
  });

  readonly filteredBaseConnections = computed<ConnectionRecord[]>(() => {
    const query = this.searchQuery().trim().toLowerCase();
    const network = this.networkFilter();
    const appMetadata = this.appMetadataService.metadataByPath();

    let list = this.sourceConnections();
    if (network !== "ALL") {
      list = list.filter((item) => item.network === network);
    }
    if (query) {
      list = list.filter((item) => matchesSearch(item, query, appMetadata));
    }
    return list;
  });

  readonly filteredConnections = computed<ConnectionRecord[]>(() => {
    const sort = this.sortMode();
    return [...this.filteredBaseConnections()].sort((a, b) => compareConnections(a, b, sort));
  });

  readonly groupedConnections = computed<ConnectionGroupSummary[]>(() => {
    const mode = this.viewMode();
    if (mode === "list") return [];
    return buildConnectionGroups(this.filteredBaseConnections(), mode, this.groupSortMode(), {
      mergeSubdomains: mode === "domain"
    });
  });

  readonly networkFilterSelectOptions = computed<SelectOption[]>(() =>
    this.networkFilters.map((filter) => ({
      value: filter,
      label: filter === "ALL" ? this.i18n.t("connections.network.allOption") : this.networkFilterLabel(filter)
    }))
  );

  readonly activeSortSelectOptions = computed<SelectOption[]>(() => {
    if (this.viewMode() === "list") {
      return this.sortOptions.map((option) => ({
        value: option,
        label: this.sortLabel(option)
      }));
    }
    return this.groupSortOptions.map((option) => ({
      value: option,
      label: this.groupSortLabel(option)
    }));
  });

  readonly activeSortValue = computed<string>(() =>
    this.viewMode() === "list" ? this.sortMode() : this.groupSortMode()
  );

  readonly hasActiveFilter = computed<boolean>(
    () => this.searchQuery().trim().length > 0 || this.networkFilter() !== "ALL"
  );

  readonly selectedConnection = computed<ConnectionRecord | null>(() => {
    const id = this.selectedConnectionId();
    if (!id) return null;
    const live =
      this.connectionsService.activeConnections().find((item) => item.id === id) ??
      this.connectionsService.closedConnections().find((item) => item.id === id);
    return live ?? this.selectedConnectionFallback();
  });

  readonly selectedConnectionClosing = computed<boolean>(() => {
    const conn = this.selectedConnection();
    return conn ? this.connectionsService.closingIds().has(conn.id) : false;
  });

  private readonly quickMenuModel = computed<{
    items: ContextMenuItem[];
    targetMap: ReadonlyMap<string, { target: QuickRuleTarget; preset: QuickRulePreset }>;
  }>(() => {
    const menu = this.quickMenu();
    const targetMap = new Map<string, { target: QuickRuleTarget; preset: QuickRulePreset }>();
    if (!menu.open || !menu.connection) {
      return { items: [], targetMap };
    }

    const targets = extractConnectionQuickTargets(menu.connection);
    const outbounds = this.rulesService.quickRuleOutbounds();
    const customRules = this.rulesService.customRules();
    const saving = this.rulesService.savingCustomRules();
    const items: ContextMenuItem[] = [];

    const pushTargetSection = (
      sectionKey: string,
      sectionLabel: string,
      target: QuickRuleTarget,
      dividerBefore: boolean
    ): void => {
      const matched = findMatchingQuickRule(
        customRules,
        target.ruleType,
        target.value,
        outbounds.directOutbound
      );

      const directKey = `${sectionKey}:direct`;
      targetMap.set(directKey, { target, preset: "direct" });
      items.push({
        key: directKey,
        label: this.i18n.t("connections.quickRule.direct"),
        icon: "bolt",
        tone: "good",
        sectionLabel,
        dividerBefore,
        active: matched?.preset === "direct",
        disabled: saving
      });

      const proxyKey = `${sectionKey}:proxy`;
      targetMap.set(proxyKey, { target, preset: "proxy" });
      items.push({
        key: proxyKey,
        label: this.i18n.t("connections.quickRule.proxy"),
        icon: "globe",
        tone: "info",
        badge: outbounds.defaultProxyOutbound ?? undefined,
        active: matched?.preset === "proxy",
        disabled: saving || !outbounds.defaultProxyOutbound
      });

      const rejectKey = `${sectionKey}:reject`;
      targetMap.set(rejectKey, { target, preset: "reject" });
      items.push({
        key: rejectKey,
        label: this.i18n.t("connections.quickRule.reject"),
        icon: "ban",
        tone: "bad",
        active: matched?.preset === "reject",
        disabled: saving
      });
    };

    if (targets.defaultHostTarget) {
      const hostPrefix =
        targets.defaultHostTarget.kind === "ip"
          ? this.i18n.t("connections.quickRule.targetIp")
          : this.i18n.t("connections.quickRule.targetDomain");
      pushTargetSection(
        "host",
        `${hostPrefix} · ${targets.defaultHostTarget.value}`,
        targets.defaultHostTarget,
        false
      );
    }

    if (targets.defaultProcessTarget) {
      const procPrefix = this.i18n.t("connections.quickRule.targetProcess");
      pushTargetSection(
        "process",
        `${procPrefix} · ${targets.defaultProcessTarget.value}`,
        targets.defaultProcessTarget,
        items.length > 0
      );
    }

    return { items, targetMap };
  });

  readonly quickMenuItems = computed<ContextMenuItem[]>(() => this.quickMenuModel().items);

  constructor() {
    effect(() => {
      const paths: string[] = [];
      for (const conn of this.connectionsService.activeConnections()) {
        if (conn.metadata.processPath) {
          paths.push(conn.metadata.processPath);
        }
      }
      for (const conn of this.connectionsService.closedConnections()) {
        if (conn.metadata.processPath) {
          paths.push(conn.metadata.processPath);
        }
      }
      if (paths.length > 0) {
        this.appMetadataService.ensureResolved(paths);
      }
    });

    const release = this.connectionsService.activate();
    this.destroyRef.onDestroy(() => {
      if (this.feedbackTimer !== null) {
        clearTimeout(this.feedbackTimer);
        this.feedbackTimer = null;
      }
      this.connectionsService.setPaused(false);
      release();
    });
  }

  async onStartCore(): Promise<void> {
    if (this.startingCore()) return;
    this.startingCore.set(true);
    try {
      await this.singboxService.start();
    } catch (err: unknown) {
      if (!isPrivilegeRequiredError(err)) {
        await this.notificationProvider.notification(
          this.i18n.t("nav.singboxStartFailed"),
          formatError(err)
        );
      }
    } finally {
      this.startingCore.set(false);
    }
  }

  setTab(tab: ConnectionsTab): void {
    if (tab === this.defaultTabForView()) {
      this.statusOverride.set(null);
    } else {
      this.statusOverride.set(tab);
    }
  }

  setViewMode(mode: ConnectionViewMode): void {
    this.viewMode.set(mode);
    if (this.statusOverride() === (mode === "list" ? "active" : "all")) {
      this.statusOverride.set(null);
    }
  }

  onNetworkFilterChange(value: string): void {
    this.networkFilter.set(value as NetworkFilter);
  }

  onSearchInput(event: Event): void {
    const target = event.target as HTMLInputElement;
    this.searchQuery.set(target.value);
  }

  clearSearch(): void {
    this.searchQuery.set("");
  }

  clearFilters(): void {
    this.searchQuery.set("");
    this.networkFilter.set("ALL");
  }

  onSortChange(value: string): void {
    if (this.viewMode() === "list") {
      this.sortMode.set(value as ConnectionSortMode);
    } else {
      this.groupSortMode.set(value as ConnectionGroupSortMode);
    }
  }

  openCloseAllModal(): void {
    if (this.connectionsService.activeConnections().length === 0) return;
    this.closeAllModalOpen.set(true);
  }

  closeCloseAllModal(): void {
    if (!this.connectionsService.closingAll()) {
      this.closeAllModalOpen.set(false);
    }
  }

  async confirmCloseAll(): Promise<void> {
    await this.connectionsService.closeAllConnections();
    this.closeAllModalOpen.set(false);
  }

  toggleGroupExpanded(key: string): void {
    const next = new Set(this.expandedGroupKeys());
    if (next.has(key)) {
      next.delete(key);
    } else {
      next.add(key);
    }
    this.expandedGroupKeys.set(next);
  }

  isGroupExpanded(key: string): boolean {
    return this.expandedGroupKeys().has(key);
  }

  isClosingGroup(key: string): boolean {
    return this.closingGroupKeys().has(key);
  }

  openDetail(conn: ConnectionRecord): void {
    this.closeQuickMenu();
    this.selectedConnectionFallback.set(conn);
    this.selectedConnectionId.set(conn.id);
  }

  closeDetail(): void {
    this.selectedConnectionId.set(null);
    this.selectedConnectionFallback.set(null);
  }

  openQuickMenu(event: ConnectionQuickMenuEvent): void {
    this.quickMenu.set({
      open: true,
      x: event.x,
      y: event.y,
      connection: event.connection
    });
  }

  closeQuickMenu(): void {
    if (!this.quickMenu().open) return;
    this.quickMenu.set({ open: false, x: 0, y: 0, connection: null });
  }

  async onQuickMenuSelected(key: string): Promise<void> {
    const action = this.quickMenuModel().targetMap.get(key);
    this.closeQuickMenu();
    if (!action) return;
    await this.applyQuickRule(action.target, action.preset);
  }

  async onGroupQuickRule(event: GroupQuickRuleEvent): Promise<void> {
    await this.applyQuickRule(event.target, event.preset);
  }

  async onDetailQuickRule(event: DetailQuickRuleRequest): Promise<void> {
    const ok = await this.applyQuickRule(event.target, event.preset, event.outbound);
    if (ok) {
      this.closeDetail();
    }
  }

  dismissQuickRuleFeedback(): void {
    this.quickRuleFeedback.set(null);
    if (this.feedbackTimer !== null) {
      clearTimeout(this.feedbackTimer);
      this.feedbackTimer = null;
    }
  }

  async closeConnection(conn: ConnectionRecord): Promise<void> {
    await this.connectionsService.closeConnection(conn.id);
  }

  async closeSelectedConnection(conn: ConnectionRecord): Promise<void> {
    const closed = await this.connectionsService.closeConnection(conn.id);
    if (closed) {
      this.closeDetail();
    }
  }

  async closeGroupConnections(group: ConnectionGroupSummary): Promise<void> {
    const activeIds = group.connections.filter((c) => c.active).map((c) => c.id);
    if (activeIds.length === 0 || this.closingGroupKeys().has(group.key)) {
      return;
    }

    const next = new Set(this.closingGroupKeys());
    next.add(group.key);
    this.closingGroupKeys.set(next);
    try {
      await this.connectionsService.closeConnections(activeIds);
    } finally {
      const restored = new Set(this.closingGroupKeys());
      restored.delete(group.key);
      this.closingGroupKeys.set(restored);
    }
  }

  viewModeLabel(mode: ConnectionViewMode): string {
    return this.i18n.t(`connections.views.${mode}`);
  }

  networkFilterLabel(filter: NetworkFilter): string {
    switch (filter) {
      case "TCP":
        return this.i18n.t("connections.network.tcp");
      case "UDP":
        return this.i18n.t("connections.network.udp");
      default:
        return this.i18n.t("connections.network.all");
    }
  }

  sortLabel(mode: ConnectionSortMode): string {
    return this.i18n.t(`connections.sort.${mode}`);
  }

  groupSortLabel(mode: ConnectionGroupSortMode): string {
    return this.i18n.t(`connections.groupSort.${mode}`);
  }

  isClosing(id: string): boolean {
    return this.connectionsService.closingIds().has(id);
  }

  private async applyQuickRule(
    target: QuickRuleTarget,
    preset: QuickRulePreset,
    outbound?: string
  ): Promise<boolean> {
    const result = await this.rulesService.upsertQuickCustomRule({
      ruleType: target.ruleType,
      value: target.value,
      preset,
      outbound
    });

    if (!result.ok || !result.rule) {
      return false;
    }

    const targetLabel =
      result.rule.action === "reject"
        ? this.i18n.t("connections.quickRule.rejectShort")
        : preset === "direct"
          ? this.i18n.t("connections.quickRule.directShort")
          : result.rule.outbound;

    const messageKey = result.updated
      ? "connections.quickRule.updatedFeedback"
      : "connections.quickRule.addedFeedback";

    this.quickRuleFeedback.set({
      message: this.i18n.t(messageKey, {
        value: result.rule.value,
        target: targetLabel
      }),
      nonRuleMode: this.proxySettingsService.mode() !== "rule"
    });

    if (this.feedbackTimer !== null) {
      clearTimeout(this.feedbackTimer);
    }
    this.feedbackTimer = setTimeout(() => {
      this.quickRuleFeedback.set(null);
      this.feedbackTimer = null;
    }, 5000);

    return true;
  }
}
