import { ChangeDetectionStrategy, Component, DestroyRef, computed, inject, signal } from "@angular/core";
import { RouterLink } from "@angular/router";
import { I18nService } from "src/app/core/i18n/i18n.service";
import { TranslatePipe } from "src/app/core/i18n/translate.pipe";
import { ConnectionRecord, ConnectionsService } from "src/app/core/service/connections.service";
import { UiIconComponent } from "src/app/shared/ui/ui-icon.component";
import { SelectOption, UiSelectComponent } from "src/app/shared/ui/ui-select.component";
import { ConnectionDetailModalComponent } from "./connection-detail-modal/connection-detail-modal.component";
import { formatTrafficBytes, formatTrafficSpeed } from "./connection-format.util";
import { ConnectionItemComponent } from "./connection-item/connection-item.component";

export type ConnectionsTab = "active" | "closed";
export type NetworkFilter = "ALL" | "TCP" | "UDP";
export type ConnectionSortMode = "latest" | "download" | "upload" | "speed" | "host";

function matchesSearch(conn: ConnectionRecord, query: string): boolean {
  const haystack = [
    conn.hostDisplay,
    conn.destinationDisplay,
    conn.sourceDisplay,
    conn.metadata.host,
    conn.metadata.destinationIP,
    conn.metadata.sourceIP,
    conn.metadata.processPath,
    conn.processName,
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
    UiSelectComponent,
    ConnectionItemComponent,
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
  readonly connectionsService = inject(ConnectionsService);

  readonly networkFilters: readonly NetworkFilter[] = ["ALL", "TCP", "UDP"];
  readonly sortOptions: readonly ConnectionSortMode[] = ["latest", "download", "upload", "speed", "host"];
  readonly sortSelectOptions = computed<SelectOption<ConnectionSortMode>[]>(() =>
    this.sortOptions.map((option) => ({
      value: option,
      label: this.sortLabel(option)
    }))
  );

  readonly activeTab = signal<ConnectionsTab>("active");
  readonly networkFilter = signal<NetworkFilter>("ALL");
  readonly sortMode = signal<ConnectionSortMode>("latest");
  readonly searchQuery = signal("");
  readonly selectedConnectionId = signal<string | null>(null);

  readonly formatBytes = formatTrafficBytes;
  readonly formatSpeed = formatTrafficSpeed;

  readonly sourceConnections = computed<ConnectionRecord[]>(() =>
    this.activeTab() === "active"
      ? this.connectionsService.activeConnections()
      : this.connectionsService.closedConnections()
  );

  readonly filteredConnections = computed<ConnectionRecord[]>(() => {
    const query = this.searchQuery().trim().toLowerCase();
    const network = this.networkFilter();
    const sort = this.sortMode();

    let list = this.sourceConnections();
    if (network !== "ALL") {
      list = list.filter((item) => item.network === network);
    }
    if (query) {
      list = list.filter((item) => matchesSearch(item, query));
    }

    return [...list].sort((a, b) => compareConnections(a, b, sort));
  });

  readonly hasActiveFilter = computed<boolean>(
    () => this.searchQuery().trim().length > 0 || this.networkFilter() !== "ALL"
  );

  readonly selectedConnection = computed<ConnectionRecord | null>(() => {
    const id = this.selectedConnectionId();
    if (!id) return null;
    return (
      this.connectionsService.activeConnections().find((item) => item.id === id) ??
      this.connectionsService.closedConnections().find((item) => item.id === id) ??
      null
    );
  });

  readonly selectedConnectionClosing = computed<boolean>(() => {
    const conn = this.selectedConnection();
    return conn ? this.connectionsService.closingIds().has(conn.id) : false;
  });

  constructor() {
    const release = this.connectionsService.activate();
    this.destroyRef.onDestroy(() => {
      this.connectionsService.setPaused(false);
      release();
    });
  }

  setTab(tab: ConnectionsTab): void {
    this.activeTab.set(tab);
  }

  setNetworkFilter(filter: NetworkFilter): void {
    this.networkFilter.set(filter);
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
    this.sortMode.set(value as ConnectionSortMode);
  }

  openDetail(conn: ConnectionRecord): void {
    this.selectedConnectionId.set(conn.id);
  }

  closeDetail(): void {
    this.selectedConnectionId.set(null);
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

  isClosing(id: string): boolean {
    return this.connectionsService.closingIds().has(id);
  }
}
