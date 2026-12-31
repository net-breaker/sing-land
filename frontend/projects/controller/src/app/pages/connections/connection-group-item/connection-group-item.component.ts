import { ChangeDetectionStrategy, Component, computed, inject, input, output } from "@angular/core";
import { I18nService } from "src/app/core/i18n/i18n.service";
import { TranslatePipe } from "src/app/core/i18n/translate.pipe";
import {
  AppAvatarVisual,
  AppMetadataDto,
  getAppAvatarVisual,
  lookupAppMetadata,
  resolveAppDisplayName,
  resolveAppIconDataUrl
} from "src/app/core/service/app-metadata.service";
import { ConnectionRecord } from "src/app/core/service/connections.service";
import { CustomRule } from "src/app/core/service/rules.service";
import { UiIconComponent } from "src/app/shared/ui/ui-icon.component";
import { UiTooltipDirective } from "@singland/shared";
import { formatTrafficBytes, formatTrafficSpeed } from "../connection-format.util";
import { ConnectionGroupSortMode, ConnectionGroupSummary } from "../connection-group.util";
import {
  QuickRuleMatch,
  QuickRuleOutbounds,
  QuickRulePreset,
  QuickRuleTarget,
  findMatchingQuickRule
} from "../connection-quick-rule.util";
import {
  ConnectionItemComponent,
  ConnectionQuickMenuEvent
} from "../connection-item/connection-item.component";

export interface GroupQuickRuleEvent {
  target: QuickRuleTarget;
  preset: QuickRulePreset;
}

@Component({
  selector: "app-connection-group-item",
  standalone: true,
  imports: [UiIconComponent, UiTooltipDirective, ConnectionItemComponent, TranslatePipe],
  templateUrl: "./connection-group-item.component.html",
  styleUrls: ["./connection-group-item.component.less"],
  changeDetection: ChangeDetectionStrategy.OnPush
})
export class ConnectionGroupItemComponent {
  private readonly i18n = inject(I18nService);

  readonly group = input.required<ConnectionGroupSummary>();
  readonly sortMode = input<ConnectionGroupSortMode>("total");
  readonly expanded = input<boolean>(false);
  readonly nowMs = input.required<number>();
  readonly closingIds = input<ReadonlySet<string>>(new Set());
  readonly closingGroup = input<boolean>(false);
  readonly customRules = input<readonly CustomRule[]>([]);
  readonly quickRuleOutbounds = input.required<QuickRuleOutbounds>();
  readonly quickRuleBusy = input<boolean>(false);
  readonly appMetadata = input<ReadonlyMap<string, AppMetadataDto>>(new Map());

  readonly toggleExpand = output<string>();
  readonly quickRuleApply = output<GroupQuickRuleEvent>();
  readonly closeGroup = output<ConnectionGroupSummary>();
  readonly inspectConnection = output<ConnectionRecord>();
  readonly closeConnection = output<ConnectionRecord>();
  readonly childQuickRuleMenu = output<ConnectionQuickMenuEvent>();

  readonly formatBytes = formatTrafficBytes;
  readonly formatSpeed = formatTrafficSpeed;

  readonly displayName = computed<string>(() => {
    const g = this.group();
    if (g.isUnknown) {
      return g.kind === "app"
        ? this.i18n.t("connections.groups.unknownApp")
        : this.i18n.t("connections.groups.unknownDomain");
    }
    if (g.kind === "app") {
      return resolveAppDisplayName(g.processPath, g.label, this.appMetadata()) || g.label;
    }
    return g.label;
  });

  readonly appProcessSub = computed<string | null>(() => {
    const g = this.group();
    if (g.kind !== "app" || g.isUnknown || !g.label) return null;
    const meta = lookupAppMetadata(g.processPath, this.appMetadata());
    if (meta?.displayName?.trim() && meta?.iconDataUrl) {
      return null;
    }
    const friendly = this.displayName();
    return friendly.toLowerCase() !== g.label.toLowerCase() ? g.label : null;
  });

  readonly appIconUrl = computed<string | null>(() => {
    const g = this.group();
    if (g.kind !== "app" || g.isUnknown) return null;
    return resolveAppIconDataUrl(g.processPath, this.appMetadata());
  });

  readonly appAvatar = computed<AppAvatarVisual>(() => getAppAvatarVisual(this.displayName()));

  readonly displayTitleTooltip = computed<string>(() => {
    const g = this.group();
    if (g.kind === "app" && g.processPath) {
      return g.processPath;
    }
    return this.displayName();
  });

  readonly sharePercent = computed<number>(() => {
    const g = this.group();
    if (this.sortMode() === "speed" && g.speedSharePercent > 0) {
      return g.speedSharePercent;
    }
    return g.trafficSharePercent;
  });

  readonly shareBarWidth = computed<number>(() => {
    const pct = this.sharePercent();
    return pct > 0 ? Math.max(pct, 1.5) : 0;
  });

  readonly shareText = computed<string>(() => {
    const pct = this.sharePercent();
    if (pct <= 0) return "0%";
    if (pct < 0.1) return "<0.1%";
    if (pct >= 10) return `${pct.toFixed(0)}%`;
    return `${pct.toFixed(1)}%`;
  });

  readonly shareTone = computed<"warn" | "info" | "muted">(() => {
    const pct = this.sharePercent();
    if (pct >= 40) return "warn";
    if (pct >= 15) return "info";
    return "muted";
  });

  readonly connectionCountText = computed<string>(() => {
    const count = this.group().connectionCount;
    return this.i18n.t(
      count === 1 ? "connections.groups.countOne" : "connections.groups.countOther",
      { count }
    );
  });

  readonly subdomainsText = computed<string | null>(() => {
    const g = this.group();
    if (g.kind !== "domain" || g.subdomainsCount <= 1) return null;
    return this.i18n.t("connections.groups.subdomainsCount", { count: g.subdomainsCount });
  });

  readonly activeRuleMatch = computed<QuickRuleMatch | null>(() => {
    const target = this.group().quickRuleTarget;
    if (!target) return null;
    return findMatchingQuickRule(
      this.customRules(),
      target.ruleType,
      target.value,
      this.quickRuleOutbounds().directOutbound
    );
  });

  readonly proxyAvailable = computed<boolean>(
    () => Boolean(this.quickRuleOutbounds().defaultProxyOutbound)
  );

  readonly proxyTooltip = computed<string>(() => {
    const tag = this.quickRuleOutbounds().defaultProxyOutbound;
    if (!tag) {
      return this.i18n.t("connections.quickRule.noProxyOutbound");
    }
    return this.i18n.t("connections.quickRule.setProxyWithTarget", { outbound: tag });
  });

  onToggle(): void {
    this.toggleExpand.emit(this.group().key);
  }

  onApplyPreset(event: MouseEvent, preset: QuickRulePreset): void {
    event.stopPropagation();
    const target = this.group().quickRuleTarget;
    if (!target || this.quickRuleBusy()) return;
    if (preset === "proxy" && !this.proxyAvailable()) return;
    this.quickRuleApply.emit({ target, preset });
  }

  onCloseGroup(event: MouseEvent): void {
    event.stopPropagation();
    if (this.group().activeCount === 0 || this.closingGroup()) return;
    this.closeGroup.emit(this.group());
  }

  isClosingChild(id: string): boolean {
    return this.closingIds().has(id);
  }
}
