import { ChangeDetectionStrategy, Component, computed, inject, signal } from "@angular/core";
import { RouterLink } from "@angular/router";
import { I18nService } from "src/app/core/i18n/i18n.service";
import { TranslatePipe } from "src/app/core/i18n/translate.pipe";
import { NodesService, ProxyGroup, ProxyNode } from "src/app/core/service/nodes.service";
import {
  PROXY_MODES,
  ProxyMode,
  ProxySettingsService
} from "src/app/core/service/proxy-settings.service";
import { UiIconComponent } from "src/app/shared/ui/ui-icon.component";
import { UiTooltipDirective } from "src/app/shared/ui/ui-tooltip.directive";
import { NodeTileComponent } from "./node-tile/node-tile.component";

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
  imports: [RouterLink, UiIconComponent, UiTooltipDirective, NodeTileComponent, TranslatePipe],
  templateUrl: "./nodes.component.html",
  styleUrls: ["./nodes.component.less"],
  changeDetection: ChangeDetectionStrategy.OnPush
})
export class NodesComponent {
  private readonly i18n = inject(I18nService);
  readonly nodesService = inject(NodesService);
  readonly proxySettingsService = inject(ProxySettingsService);

  readonly proxyModes = PROXY_MODES;
  readonly searchQuery = signal("");
  readonly sortMode = signal<NodeSortMode>("default");
  readonly collapsedGroups = signal<ReadonlySet<string>>(new Set());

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

  onSearchInput(event: Event): void {
    const target = event.target as HTMLInputElement;
    this.searchQuery.set(target.value);
  }

  clearSearch(): void {
    this.searchQuery.set("");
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

  isNodeTesting(groupName: string, nodeName: string): boolean {
    return this.nodesService.testingNodes().has(nodeName) || this.nodesService.testingGroups().has(groupName);
  }

  groupTypeTone(type: string): "info" | "muted" {
    return type.toLowerCase() === "selector" ? "info" : "muted";
  }
}
