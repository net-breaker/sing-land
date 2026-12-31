import { ChangeDetectionStrategy, Component, computed, inject, signal } from "@angular/core";
import { RouterLink } from "@angular/router";
import { I18nService } from "src/app/core/i18n/i18n.service";
import { TranslatePipe } from "src/app/core/i18n/translate.pipe";
import {
  NodesService,
  OutboundCategory,
  ProfileOutboundDto,
  ProxyGroup,
  ProxyNode
} from "src/app/core/service/nodes.service";
import {
  PROXY_MODES,
  ProxyMode,
  ProxySettingsService
} from "src/app/core/service/proxy-settings.service";
import { UiIconComponent } from "src/app/shared/ui/ui-icon.component";
import { UiModalComponent } from "src/app/shared/ui/ui-modal.component";
import { SelectOption, UiSelectComponent } from "src/app/shared/ui/ui-select.component";
import { UiTooltipDirective } from "@singland/shared";
import {
  NodeEditorModalComponent,
  NodeEditorSubmitPayload
} from "./node-editor-modal/node-editor-modal.component";
import { NodeTileComponent } from "./node-tile/node-tile.component";

export type NodesTab = "runtime" | "config";
export type NodeSortMode = "default" | "latency";
export type OutboundCategoryFilter = "all" | OutboundCategory;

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
    UiIconComponent,
    UiModalComponent,
    UiSelectComponent,
    UiTooltipDirective,
    NodeTileComponent,
    NodeEditorModalComponent,
    TranslatePipe
  ],
  templateUrl: "./nodes.component.html",
  styleUrls: ["./nodes.component.less"],
  changeDetection: ChangeDetectionStrategy.OnPush
})
export class NodesComponent {
  private readonly i18n = inject(I18nService);
  readonly nodesService = inject(NodesService);
  readonly proxySettingsService = inject(ProxySettingsService);

  readonly proxyModes = PROXY_MODES;
  readonly activeTab = signal<NodesTab>("runtime");

  // Runtime tab state
  readonly searchQuery = signal("");
  readonly sortMode = signal<NodeSortMode>("default");
  readonly collapsedGroups = signal<ReadonlySet<string>>(new Set());

  // Config tab state
  readonly configSearchQuery = signal("");
  readonly categoryFilter = signal<OutboundCategoryFilter>("all");

  // Editor & delete modal state
  readonly editorOpen = signal(false);
  readonly editingOutbound = signal<ProfileOutboundDto | null>(null);
  readonly duplicateRawJson = signal<Record<string, unknown> | null>(null);
  readonly editorSubmitError = signal<string | null>(null);
  readonly deleteTarget = signal<ProfileOutboundDto | null>(null);

  readonly displayGroups = computed<DisplayProxyGroup[]>(() => {
    const query = this.searchQuery().trim().toLowerCase();
    const sort = this.sortMode();
    const collapsed = this.collapsedGroups();

    return this.nodesService.groups().map((group) => {
      let nodes = group.nodes;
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

  readonly hasAnyMatch = computed<boolean>(() =>
    this.displayGroups().some((group) => group.filteredNodes.length > 0)
  );

  readonly categoryCounts = computed(() => {
    const all = this.nodesService.profileOutbounds();
    let proxy = 0;
    let group = 0;
    let builtin = 0;
    for (const item of all) {
      if (item.category === "proxy") proxy++;
      else if (item.category === "group") group++;
      else builtin++;
    }
    return { all: all.length, proxy, group, builtin };
  });

  readonly categoryFilterOptions = computed<SelectOption<OutboundCategoryFilter>[]>(() => {
    const counts = this.categoryCounts();
    return [
      { value: "all", label: `${this.i18n.t("nodes.config.filterAll")} (${counts.all})` },
      { value: "proxy", label: `${this.i18n.t("nodes.config.filterProxy")} (${counts.proxy})` },
      { value: "group", label: `${this.i18n.t("nodes.config.filterGroup")} (${counts.group})` },
      { value: "builtin", label: `${this.i18n.t("nodes.config.filterBuiltin")} (${counts.builtin})` }
    ];
  });

  readonly filteredProfileOutbounds = computed<ProfileOutboundDto[]>(() => {
    const filter = this.categoryFilter();
    const query = this.configSearchQuery().trim().toLowerCase();

    return this.nodesService.profileOutbounds().filter((item) => {
      if (filter !== "all" && item.category !== filter) {
        return false;
      }
      if (!query) return true;
      return (
        item.tag.toLowerCase().includes(query) ||
        item.outboundType.toLowerCase().includes(query) ||
        item.server.toLowerCase().includes(query) ||
        item.detour.toLowerCase().includes(query) ||
        item.transportType.toLowerCase().includes(query) ||
        item.members.some((m) => m.toLowerCase().includes(query))
      );
    });
  });

  readonly isRemoteProfile = computed(() => this.nodesService.selectedProfile()?.type === "remote");

  setTab(tab: NodesTab): void {
    this.activeTab.set(tab);
    if (tab === "config" && this.nodesService.selectedProfile() && this.nodesService.profileOutbounds().length === 0) {
      void this.nodesService.loadProfileOutbounds();
    }
  }

  onSearchInput(event: Event): void {
    const target = event.target as HTMLInputElement;
    if (this.activeTab() === "runtime") {
      this.searchQuery.set(target.value);
    } else {
      this.configSearchQuery.set(target.value);
    }
  }

  currentSearchValue(): string {
    return this.activeTab() === "runtime" ? this.searchQuery() : this.configSearchQuery();
  }

  clearSearch(): void {
    if (this.activeTab() === "runtime") {
      this.searchQuery.set("");
    } else {
      this.configSearchQuery.set("");
    }
  }

  setProxyMode(mode: ProxyMode): void {
    void this.proxySettingsService.setMode(mode);
  }

  modeLabel(mode: ProxyMode): string {
    return this.i18n.t(`nodes.mode.${mode}`);
  }

  isGlobalActiveGroup(groupName: string): boolean {
    return this.proxySettingsService.mode() === "global" && groupName === "GLOBAL";
  }

  setSortMode(mode: NodeSortMode): void {
    this.sortMode.set(mode);
  }

  onCategoryFilterChange(value: string): void {
    if (value === "all" || value === "proxy" || value === "group" || value === "builtin") {
      this.categoryFilter.set(value);
    }
  }

  toggleGroup(groupName: string): void {
    const next = new Set(this.collapsedGroups());
    if (next.has(groupName)) {
      next.delete(groupName);
    } else {
      next.add(groupName);
    }
    this.collapsedGroups.set(next);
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

  outboundTypeTone(item: ProfileOutboundDto): "info" | "good" | "muted" {
    if (item.category === "group") return "info";
    if (item.category === "proxy") return "good";
    return "muted";
  }

  canEditTag(tag: string): boolean {
    return this.nodesService.profileOutboundsByTag().has(tag);
  }

  openAddModal(): void {
    this.editingOutbound.set(null);
    this.duplicateRawJson.set(null);
    this.editorSubmitError.set(null);
    this.editorOpen.set(true);
  }

  openEditModalByTag(tag: string, event?: MouseEvent): void {
    event?.stopPropagation();
    const found = this.nodesService.profileOutboundsByTag().get(tag);
    if (!found) return;
    this.openEditModal(found);
  }

  openEditModal(outbound: ProfileOutboundDto): void {
    this.editingOutbound.set(outbound);
    this.duplicateRawJson.set(null);
    this.editorSubmitError.set(null);
    this.editorOpen.set(true);
  }

  openDuplicateModal(outbound: ProfileOutboundDto): void {
    const cloned = JSON.parse(JSON.stringify(outbound.rawJson)) as Record<string, unknown>;
    cloned["tag"] = this.buildCopyTag(outbound.tag);
    this.editingOutbound.set(null);
    this.duplicateRawJson.set(cloned);
    this.editorSubmitError.set(null);
    this.editorOpen.set(true);
  }

  closeEditorModal(): void {
    this.editorOpen.set(false);
    this.editorSubmitError.set(null);
  }

  async onEditorSubmit(payload: NodeEditorSubmitPayload): Promise<void> {
    this.editorSubmitError.set(null);
    const res = await this.nodesService.saveProfileOutbound(
      payload.originalTag,
      payload.outbound,
      payload.joinGroups
    );
    if (res.ok) {
      this.editorOpen.set(false);
    } else if (res.error) {
      this.editorSubmitError.set(res.error);
    }
  }

  requestDelete(outbound: ProfileOutboundDto): void {
    this.deleteTarget.set(outbound);
  }

  cancelDelete(): void {
    this.deleteTarget.set(null);
  }

  async confirmDelete(): Promise<void> {
    const target = this.deleteTarget();
    if (!target) return;
    const res = await this.nodesService.deleteProfileOutbound(target.tag);
    if (res.ok) {
      this.deleteTarget.set(null);
    }
  }

  openInExternalEditor(focusTag?: string): void {
    void this.nodesService.openProfileInEditor(focusTag);
  }

  formatEndpointAddress(item: ProfileOutboundDto): string {
    if (!item.server) return "";
    return item.serverPort ? `${item.server}:${item.serverPort}` : item.server;
  }

  formatMembersPreview(item: ProfileOutboundDto): string {
    if (item.members.length === 0) return "";
    const preview = item.members.slice(0, 4).join(", ");
    const rest = item.members.length - 4;
    return rest > 0 ? `${preview} (+${rest})` : preview;
  }

  private buildCopyTag(baseTag: string): string {
    const existing = new Set(this.nodesService.profileOutbounds().map((o) => o.tag));
    let candidate = `${baseTag} (copy)`;
    let idx = 2;
    while (existing.has(candidate)) {
      candidate = `${baseTag} (copy ${idx})`;
      idx++;
    }
    return candidate;
  }
}
