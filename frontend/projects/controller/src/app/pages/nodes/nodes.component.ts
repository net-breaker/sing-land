import {
  ChangeDetectionStrategy,
  Component,
  ElementRef,
  OnDestroy,
  ViewChild,
  computed,
  inject,
  signal
} from "@angular/core";
import { toSignal } from "@angular/core/rxjs-interop";
import { RouterLink } from "@angular/router";
import { I18nService } from "src/app/core/i18n/i18n.service";
import { TranslatePipe } from "src/app/core/i18n/translate.pipe";
import { NotificationProvider } from "src/app/core/provider/notification.provider";
import { SettingManager } from "src/app/core/manager/setting.manager";
import { NodesService, ProxyGroup, ProxyNode } from "src/app/core/service/nodes.service";
import { ProfilesService } from "src/app/core/service/profiles.service";
import {
  PROXY_MODES,
  ProxyMode,
  ProxySettingsService
} from "src/app/core/service/proxy-settings.service";
import { SingboxService } from "src/app/core/service/singbox.service";
import { formatError, isPrivilegeRequiredError } from "src/app/core/utils/error.util";
import { BookmarkScrollController } from "src/app/shared/ui/bookmark-scroll.controller";
import {
  BookmarkDockItem,
  UiBookmarkDockComponent
} from "src/app/shared/ui/ui-bookmark-dock.component";
import { UiIconComponent } from "src/app/shared/ui/ui-icon.component";
import { UiTooltipDirective } from "@singland/shared";
import { NodeTileComponent } from "./node-tile/node-tile.component";

const COLLAPSED_GROUPS_KEY = "nodes.collapsedGroups";
const HIDE_UNAVAILABLE_KEY = "nodes.hideUnavailable";

export type NodeSortMode = "default" | "latency";

interface DisplayProxyGroup extends ProxyGroup {
  filteredNodes: ProxyNode[];
  collapsed: boolean;
}

function compareNodeByLatency(a: ProxyNode, b: ProxyNode): number {
  const rank = (delay: number | undefined): number => {
    if (delay === undefined) return Number.MAX_SAFE_INTEGER - 1;
    if (delay <= 0) return Number.MAX_SAFE_INTEGER;
    return delay;
  };
  return rank(a.delay) - rank(b.delay);
}

@Component({
  selector: "app-nodes",
  imports: [
    RouterLink,
    UiBookmarkDockComponent,
    UiIconComponent,
    UiTooltipDirective,
    NodeTileComponent,
    TranslatePipe
  ],
  templateUrl: "./nodes.component.html",
  styleUrls: ["./nodes.component.less"],
  changeDetection: ChangeDetectionStrategy.OnPush
})
export class NodesComponent implements OnDestroy {
  private readonly i18n = inject(I18nService);
  private readonly settingManager = inject(SettingManager);
  private readonly profilesService = inject(ProfilesService);
  private readonly singboxService = inject(SingboxService);
  private readonly notificationProvider = inject(NotificationProvider);
  readonly nodesService = inject(NodesService);
  readonly proxySettingsService = inject(ProxySettingsService);

  @ViewChild("scrollPane") private scrollPaneRef?: ElementRef<HTMLElement>;

  private readonly bookmarkScroll = new BookmarkScrollController();

  readonly proxyModes = PROXY_MODES;
  readonly searchQuery = signal("");
  readonly sortMode = signal<NodeSortMode>("default");
  readonly hideUnavailable = signal<boolean>(
    this.settingManager.get<boolean>(HIDE_UNAVAILABLE_KEY, false) === true
  );
  readonly collapsedGroups = signal<ReadonlySet<string>>(
    new Set(this.settingManager.get<string[]>(COLLAPSED_GROUPS_KEY, []) ?? [])
  );
  readonly highlightedGroup = this.bookmarkScroll.highlightedId;
  readonly startingCore = signal(false);

  private readonly selectedProfile = toSignal(this.profilesService.profileSelectedChanged$, {
    initialValue: this.profilesService.selectedProfile
  });
  readonly hasSelectedProfile = computed(() => Boolean(this.selectedProfile()));

  readonly displayGroups = computed<DisplayProxyGroup[]>(() => {
    const query = this.searchQuery().trim().toLowerCase();
    const sort = this.sortMode();
    const hideTimeout = this.hideUnavailable();
    const collapsed = this.collapsedGroups();

    return this.nodesService.groups().map((group) => {
      let nodes = group.nodes;
      if (hideTimeout) {
        nodes = nodes.filter(
          (node) => node.name === group.now || node.delay === undefined || node.delay > 0
        );
      }
      if (query) {
        nodes = nodes.filter(
          (node) =>
            node.name.toLowerCase().includes(query) ||
            node.type.toLowerCase().includes(query) ||
            (node.resolvedNow?.toLowerCase().includes(query) ?? false)
        );
      }
      if (sort === "latency") {
        nodes = [...nodes].sort(compareNodeByLatency);
      }

      return {
        ...group,
        filteredNodes: nodes,
        collapsed: collapsed.has(group.name)
      };
    });
  });

  readonly visibleGroups = computed<DisplayProxyGroup[]>(() => {
    const hasFilter = !!this.searchQuery().trim() || this.hideUnavailable();
    const groups = this.displayGroups();
    return hasFilter ? groups.filter((group) => group.filteredNodes.length > 0) : groups;
  });

  readonly allCollapsed = computed<boolean>(() => {
    const groups = this.visibleGroups();
    return groups.length > 0 && groups.every((group) => group.collapsed);
  });

  readonly visibleGroupIds = computed<string[]>(() =>
    this.visibleGroups().map((group) => group.name)
  );

  readonly showBookmarkDock = computed<boolean>(
    () => this.nodesService.connectionState() === "ready" && this.displayGroups().length > 1
  );

  readonly bookmarkItems = computed<BookmarkDockItem[]>(() => {
    const hasSearch = !!this.searchQuery().trim();
    return this.displayGroups().map((group) => {
      const muted = hasSearch && group.filteredNodes.length === 0;
      return {
        id: group.name,
        label: group.name,
        subtitle: this.groupCurrentSummary(group),
        badge: hasSearch ? group.filteredNodes.length : null,
        dot: !hasSearch && this.isGlobalActiveGroup(group.name),
        muted,
        disabled: muted,
        tooltip: this.groupTabTooltip(group)
      };
    });
  });

  readonly activeGroupName = computed<string | null>(() =>
    this.bookmarkScroll.resolveActive(this.visibleGroupIds())
  );

  readonly hasAnyMatch = computed<boolean>(() =>
    this.displayGroups().some((group) => group.filteredNodes.length > 0)
  );

  ngOnDestroy(): void {
    this.bookmarkScroll.destroy();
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

  onSearchInput(event: Event): void {
    const target = event.target as HTMLInputElement;
    this.searchQuery.set(target.value);
  }

  clearSearch(): void {
    this.searchQuery.set("");
  }

  clearFilters(): void {
    this.searchQuery.set("");
    if (this.hideUnavailable()) {
      this.hideUnavailable.set(false);
      this.settingManager.set(HIDE_UNAVAILABLE_KEY, false);
    }
  }

  toggleHideUnavailable(): void {
    const next = !this.hideUnavailable();
    this.hideUnavailable.set(next);
    this.settingManager.set(HIDE_UNAVAILABLE_KEY, next);
  }

  toggleCollapseAll(): void {
    const groups = this.visibleGroups();
    if (groups.length === 0) return;
    if (this.allCollapsed()) {
      this.persistCollapsedGroups(new Set());
    } else {
      this.persistCollapsedGroups(new Set(groups.map((g) => g.name)));
    }
  }

  jumpToGroup(groupName: string): void {
    if (this.collapsedGroups().has(groupName)) {
      const next = new Set(this.collapsedGroups());
      next.delete(groupName);
      this.persistCollapsedGroups(next);
    }

    this.bookmarkScroll.jumpTo(this.scrollPaneRef?.nativeElement, groupName);
  }

  onBodyManualInteract(): void {
    this.bookmarkScroll.onManualInteract();
  }

  onBodyScroll(): void {
    this.bookmarkScroll.onScroll(this.scrollPaneRef?.nativeElement, this.visibleGroupIds());
  }

  groupCurrentSummary(group: DisplayProxyGroup): string {
    if (!group.now) return group.type;
    return group.resolvedNow ? `${group.now} → ${group.resolvedNow}` : group.now;
  }

  groupTabTooltip(group: DisplayProxyGroup): string {
    if (!group.now) return group.name;
    return `${group.name} · ${this.groupCurrentSummary(group)}`;
  }

  setProxyMode(mode: ProxyMode): void {
    if (mode === "global") {
      this.bookmarkScroll.setActive("GLOBAL");
      const pane = this.scrollPaneRef?.nativeElement;
      pane?.scrollTo({ top: 0, behavior: "smooth" });
    }
    void this.proxySettingsService.setMode(mode);
  }

  modeLabel(mode: ProxyMode): string {
    return this.i18n.t(`nodes.mode.${mode}`);
  }

  isGlobalActiveGroup(groupName: string): boolean {
    return this.proxySettingsService.mode() === "global" && groupName === "GLOBAL";
  }

  isGlobalInactiveGroup(groupName: string): boolean {
    return this.proxySettingsService.mode() === "global" && groupName !== "GLOBAL";
  }

  setSortMode(mode: NodeSortMode): void {
    this.sortMode.set(mode);
  }

  toggleGroup(groupName: string): void {
    const next = new Set(this.collapsedGroups());
    if (next.has(groupName)) {
      next.delete(groupName);
    } else {
      next.add(groupName);
    }
    this.persistCollapsedGroups(next);
  }

  private persistCollapsedGroups(next: ReadonlySet<string>): void {
    this.collapsedGroups.set(next);
    this.settingManager.set(COLLAPSED_GROUPS_KEY, [...next]);
  }

  selectNode(group: ProxyGroup, node: ProxyNode): void {
    if (!group.selectable || group.now === node.name) return;
    void this.nodesService.selectNode(group.name, node.name);
  }

  testGroupDelay(event: MouseEvent, groupName: string): void {
    event.stopPropagation();
    void this.nodesService.testGroupDelay(groupName);
  }

  testNodeDelay(nodeName: string): void {
    void this.nodesService.testNodeDelay(nodeName);
  }

  isNodeTesting(_groupName: string, nodeName: string): boolean {
    return this.nodesService.testingNodes().has(nodeName);
  }

  groupTypeTone(type: string): "info" | "muted" {
    return type.toLowerCase() === "selector" ? "info" : "muted";
  }
}
