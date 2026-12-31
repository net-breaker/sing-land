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
import { UiTooltipDirective } from "@singland/shared";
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
export class NodesComponent implements OnDestroy {
  private readonly i18n = inject(I18nService);
  readonly nodesService = inject(NodesService);
  readonly proxySettingsService = inject(ProxySettingsService);

  @ViewChild("scrollPane") private scrollPaneRef?: ElementRef<HTMLElement>;
  @ViewChild("navList") private navListRef?: ElementRef<HTMLElement>;

  readonly proxyModes = PROXY_MODES;
  readonly searchQuery = signal("");
  readonly sortMode = signal<NodeSortMode>("default");
  readonly collapsedGroups = signal<ReadonlySet<string>>(new Set());
  readonly highlightedGroup = signal<string | null>(null);
  readonly bookmarkOpen = signal(false);
  private readonly activeGroupSignal = signal<string | null>(null);

  private highlightTimer?: ReturnType<typeof setTimeout>;
  private unlockTimer?: ReturnType<typeof setTimeout>;
  private closeBookmarkTimer?: ReturnType<typeof setTimeout>;
  private scrollRafId?: number;
  private lockScrollSpy = false;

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

  readonly visibleGroups = computed<DisplayProxyGroup[]>(() => {
    const query = this.searchQuery().trim();
    const groups = this.displayGroups();
    return query ? groups.filter((group) => group.filteredNodes.length > 0) : groups;
  });

  readonly showBookmarkDock = computed<boolean>(
    () => this.nodesService.connectionState() === "ready" && this.displayGroups().length > 1
  );

  readonly activeGroupName = computed<string | null>(() => {
    const visible = this.visibleGroups();
    if (visible.length === 0) return null;
    const current = this.activeGroupSignal();
    if (current && visible.some((group) => group.name === current)) {
      return current;
    }
    return visible[0].name;
  });

  readonly hasAnyMatch = computed<boolean>(() =>
    this.displayGroups().some((group) => group.filteredNodes.length > 0)
  );

  ngOnDestroy(): void {
    if (this.highlightTimer) clearTimeout(this.highlightTimer);
    if (this.unlockTimer) clearTimeout(this.unlockTimer);
    if (this.closeBookmarkTimer) clearTimeout(this.closeBookmarkTimer);
    if (this.scrollRafId !== undefined) cancelAnimationFrame(this.scrollRafId);
  }

  onSearchInput(event: Event): void {
    const target = event.target as HTMLInputElement;
    this.searchQuery.set(target.value);
  }

  clearSearch(): void {
    this.searchQuery.set("");
  }

  openBookmarks(): void {
    if (this.closeBookmarkTimer) {
      clearTimeout(this.closeBookmarkTimer);
      this.closeBookmarkTimer = undefined;
    }
    if (!this.bookmarkOpen()) {
      this.bookmarkOpen.set(true);
      const active = this.activeGroupName();
      if (active) {
        requestAnimationFrame(() => this.scrollActiveBookmarkIntoView(active));
      }
    }
  }

  scheduleCloseBookmarks(): void {
    if (this.closeBookmarkTimer) clearTimeout(this.closeBookmarkTimer);
    this.closeBookmarkTimer = setTimeout(() => {
      this.closeBookmarkTimer = undefined;
      this.bookmarkOpen.set(false);
    }, 180);
  }

  onBookmarkFocusOut(event: FocusEvent): void {
    const currentTarget = event.currentTarget as HTMLElement | null;
    const related = event.relatedTarget as Node | null;
    if (currentTarget && related && currentTarget.contains(related)) return;
    this.scheduleCloseBookmarks();
  }

  jumpToGroup(groupName: string): void {
    if (this.collapsedGroups().has(groupName)) {
      const next = new Set(this.collapsedGroups());
      next.delete(groupName);
      this.collapsedGroups.set(next);
    }

    this.activeGroupSignal.set(groupName);
    this.lockScrollSpyForProgrammaticScroll();
    this.flashGroupHighlight(groupName);

    requestAnimationFrame(() => {
      const pane = this.scrollPaneRef?.nativeElement;
      if (!pane) return;
      const targetIndex = this.visibleGroups().findIndex((g) => g.name === groupName);
      if (targetIndex < 0) return;

      const card = pane.querySelector<HTMLElement>(`[data-group-index="${targetIndex}"]`);
      if (!card) return;

      const paneRect = pane.getBoundingClientRect();
      const cardRect = card.getBoundingClientRect();
      const targetTop = Math.max(0, pane.scrollTop + (cardRect.top - paneRect.top) - 4);
      pane.scrollTo({ top: targetTop, behavior: "smooth" });
    });
  }

  onBodyManualInteract(): void {
    if (this.lockScrollSpy) {
      this.lockScrollSpy = false;
      if (this.unlockTimer) {
        clearTimeout(this.unlockTimer);
        this.unlockTimer = undefined;
      }
    }
  }

  onBodyScroll(): void {
    if (this.lockScrollSpy) return;
    if (this.scrollRafId !== undefined) return;
    this.scrollRafId = requestAnimationFrame(() => {
      this.scrollRafId = undefined;
      this.syncActiveGroupFromScroll();
    });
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
      this.activeGroupSignal.set("GLOBAL");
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

  isNodeTesting(_groupName: string, nodeName: string): boolean {
    return this.nodesService.testingNodes().has(nodeName);
  }

  groupTypeTone(type: string): "info" | "muted" {
    return type.toLowerCase() === "selector" ? "info" : "muted";
  }

  private syncActiveGroupFromScroll(): void {
    const pane = this.scrollPaneRef?.nativeElement;
    if (!pane) return;
    const visible = this.visibleGroups();
    if (visible.length === 0) return;

    const cards = pane.querySelectorAll<HTMLElement>("[data-group-index]");
    if (cards.length === 0) return;

    const paneTop = pane.getBoundingClientRect().top;
    let activeIdx = 0;

    cards.forEach((card) => {
      const idx = Number(card.dataset["groupIndex"]);
      if (Number.isNaN(idx)) return;
      const offsetFromTop = card.getBoundingClientRect().top - paneTop;
      if (offsetFromTop <= 44) {
        activeIdx = idx;
      }
    });

    const nextName = visible[activeIdx]?.name ?? visible[0].name;
    if (this.activeGroupSignal() !== nextName) {
      this.activeGroupSignal.set(nextName);
      if (this.bookmarkOpen()) {
        this.scrollActiveBookmarkIntoView(nextName);
      }
    }
  }

  private scrollActiveBookmarkIntoView(groupName: string): void {
    const navList = this.navListRef?.nativeElement;
    if (!navList) return;
    const navIdx = this.displayGroups().findIndex((g) => g.name === groupName);
    if (navIdx < 0) return;
    const btn = navList.querySelector<HTMLElement>(`[data-nav-index="${navIdx}"]`);
    btn?.scrollIntoView({ block: "nearest" });
  }

  private lockScrollSpyForProgrammaticScroll(): void {
    this.lockScrollSpy = true;
    if (this.unlockTimer) clearTimeout(this.unlockTimer);
    this.unlockTimer = setTimeout(() => {
      this.lockScrollSpy = false;
      this.unlockTimer = undefined;
    }, 650);
  }

  private flashGroupHighlight(groupName: string): void {
    this.highlightedGroup.set(groupName);
    if (this.highlightTimer) clearTimeout(this.highlightTimer);
    this.highlightTimer = setTimeout(() => {
      if (this.highlightedGroup() === groupName) {
        this.highlightedGroup.set(null);
      }
      this.highlightTimer = undefined;
    }, 950);
  }
}
