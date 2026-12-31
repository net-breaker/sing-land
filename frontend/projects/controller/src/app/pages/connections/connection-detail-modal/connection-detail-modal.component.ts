import {
  ChangeDetectionStrategy,
  Component,
  DestroyRef,
  computed,
  effect,
  inject,
  input,
  output,
  signal
} from "@angular/core";
import { I18nService } from "src/app/core/i18n/i18n.service";
import { TranslatePipe } from "src/app/core/i18n/translate.pipe";
import {
  AppMetadataDto,
  resolveAppDisplayName,
  resolveAppIconDataUrl
} from "src/app/core/service/app-metadata.service";
import { ConnectionRecord } from "src/app/core/service/connections.service";
import { ProxyMode } from "src/app/core/service/proxy-settings.service";
import { CustomRule } from "src/app/core/service/rules.service";
import { UiIconComponent } from "src/app/shared/ui/ui-icon.component";
import { UiModalComponent } from "src/app/shared/ui/ui-modal.component";
import { SelectOption, UiSelectComponent } from "src/app/shared/ui/ui-select.component";
import { UiTooltipDirective } from "@singland/shared";
import {
  formatConnectionElapsed,
  formatConnectionStartTime,
  formatTrafficBytes,
  formatTrafficSpeed,
  getNetworkTone
} from "../connection-format.util";
import {
  ConnectionQuickTargets,
  QuickDomainScope,
  QuickProcessScope,
  QuickRuleMatch,
  QuickRuleOutbounds,
  QuickRulePreset,
  QuickRuleTarget,
  extractConnectionQuickTargets,
  findMatchingQuickRule
} from "../connection-quick-rule.util";

export interface DetailQuickRuleRequest {
  target: QuickRuleTarget;
  preset: QuickRulePreset;
  outbound?: string;
}

@Component({
  selector: "app-connection-detail-modal",
  standalone: true,
  imports: [UiIconComponent, UiModalComponent, UiSelectComponent, UiTooltipDirective, TranslatePipe],
  templateUrl: "./connection-detail-modal.component.html",
  styleUrls: ["./connection-detail-modal.component.less"],
  changeDetection: ChangeDetectionStrategy.OnPush
})
export class ConnectionDetailModalComponent {
  private readonly destroyRef = inject(DestroyRef);
  private readonly i18n = inject(I18nService);

  readonly connection = input<ConnectionRecord | null>(null);
  readonly nowMs = input.required<number>();
  readonly closing = input<boolean>(false);
  readonly customRules = input<readonly CustomRule[]>([]);
  readonly quickRuleOutbounds = input<QuickRuleOutbounds>({
    directOutbound: "direct",
    defaultProxyOutbound: null,
    proxyOutbounds: []
  });
  readonly proxyMode = input<ProxyMode>("rule");
  readonly applyingRule = input<boolean>(false);
  readonly appMetadata = input<ReadonlyMap<string, AppMetadataDto>>(new Map());

  readonly dismissed = output<void>();
  readonly closeRequested = output<ConnectionRecord>();
  readonly quickRuleRequested = output<DetailQuickRuleRequest>();

  readonly copiedField = signal<string | null>(null);
  readonly selectedDomainScope = signal<QuickDomainScope>("domain_suffix");
  readonly selectedProcessScope = signal<QuickProcessScope>("process_name");
  readonly selectedProxyOutbound = signal<string>("");

  private copyResetTimer: ReturnType<typeof setTimeout> | null = null;
  private lastConnectionId: string | null = null;

  readonly formatBytes = formatTrafficBytes;
  readonly formatSpeed = formatTrafficSpeed;
  readonly formatStartTime = formatConnectionStartTime;
  readonly networkTone = getNetworkTone;

  readonly quickTargets = computed<ConnectionQuickTargets | null>(() => {
    const conn = this.connection();
    return conn ? extractConnectionQuickTargets(conn) : null;
  });

  readonly hasAnyQuickTarget = computed<boolean>(() => {
    const targets = this.quickTargets();
    return Boolean(targets?.defaultHostTarget || targets?.defaultProcessTarget);
  });

  readonly activeHostTarget = computed<QuickRuleTarget | null>(() => {
    const targets = this.quickTargets();
    if (!targets) return null;
    if (targets.domainOptions.length > 0) {
      const scope = this.selectedDomainScope();
      return targets.domainOptions.find((opt) => opt.scope === scope) ?? targets.domainOptions[0];
    }
    return targets.ipTarget;
  });

  readonly activeProcessTarget = computed<QuickRuleTarget | null>(() => {
    const targets = this.quickTargets();
    if (!targets || targets.processOptions.length === 0) return null;
    const scope = this.selectedProcessScope();
    return targets.processOptions.find((opt) => opt.scope === scope) ?? targets.processOptions[0];
  });

  readonly proxyOutboundSelectOptions = computed<SelectOption[]>(() =>
    this.quickRuleOutbounds().proxyOutbounds.map((ob) => ({
      value: ob.tag,
      label: ob.tag
    }))
  );

  readonly effectiveProxyOutbound = computed<string | null>(() => {
    const outbounds = this.quickRuleOutbounds();
    const chosen = this.selectedProxyOutbound().trim();
    if (chosen && outbounds.proxyOutbounds.some((ob) => ob.tag === chosen)) {
      return chosen;
    }
    return outbounds.defaultProxyOutbound;
  });

  readonly hostRuleMatch = computed<QuickRuleMatch | null>(() => {
    const target = this.activeHostTarget();
    if (!target) return null;
    return findMatchingQuickRule(
      this.customRules(),
      target.ruleType,
      target.value,
      this.quickRuleOutbounds().directOutbound
    );
  });

  readonly processRuleMatch = computed<QuickRuleMatch | null>(() => {
    const target = this.activeProcessTarget();
    if (!target) return null;
    return findMatchingQuickRule(
      this.customRules(),
      target.ruleType,
      target.value,
      this.quickRuleOutbounds().directOutbound
    );
  });

  readonly showNonRuleModeHint = computed<boolean>(() => this.proxyMode() !== "rule");

  readonly processDisplayName = computed<string | null>(() => {
    const conn = this.connection();
    if (!conn || !conn.processName) return null;
    return (
      resolveAppDisplayName(conn.metadata.processPath, conn.processName, this.appMetadata()) ||
      conn.processName
    );
  });

  readonly processIconUrl = computed<string | null>(() => {
    const conn = this.connection();
    if (!conn || !conn.metadata.processPath) return null;
    return resolveAppIconDataUrl(conn.metadata.processPath, this.appMetadata());
  });

  constructor() {
    effect(() => {
      const conn = this.connection();
      const id = conn?.id ?? null;
      if (id !== this.lastConnectionId) {
        this.lastConnectionId = id;
        this.selectedDomainScope.set("domain_suffix");
        this.selectedProcessScope.set("process_name");
        this.selectedProxyOutbound.set(this.quickRuleOutbounds().defaultProxyOutbound ?? "");
      }
    });

    effect(() => {
      const defaultProxy = this.quickRuleOutbounds().defaultProxyOutbound ?? "";
      if (!this.selectedProxyOutbound() && defaultProxy) {
        this.selectedProxyOutbound.set(defaultProxy);
      }
    });

    this.destroyRef.onDestroy(() => {
      if (this.copyResetTimer !== null) {
        clearTimeout(this.copyResetTimer);
      }
    });
  }

  elapsed(conn: ConnectionRecord): string {
    return formatConnectionElapsed(conn, this.nowMs());
  }

  domainScopeLabel(scope: QuickDomainScope): string {
    switch (scope) {
      case "domain":
        return this.i18n.t("connections.quickRule.scopeExactDomain");
      case "root_domain_suffix":
        return this.i18n.t("connections.quickRule.scopeRootDomain");
      default:
        return this.i18n.t("connections.quickRule.scopeDomainSuffix");
    }
  }

  processScopeLabel(scope: QuickProcessScope): string {
    return scope === "process_path"
      ? this.i18n.t("connections.quickRule.scopeProcessPath")
      : this.i18n.t("connections.quickRule.scopeProcessName");
  }

  setDomainScope(scope: QuickDomainScope): void {
    this.selectedDomainScope.set(scope);
  }

  setProcessScope(scope: QuickProcessScope): void {
    this.selectedProcessScope.set(scope);
  }

  onProxyOutboundChange(value: string): void {
    this.selectedProxyOutbound.set(value);
  }

  applyQuickRule(target: QuickRuleTarget | null, preset: QuickRulePreset): void {
    if (!target || this.applyingRule()) return;
    if (preset === "proxy") {
      const outbound = this.effectiveProxyOutbound();
      if (!outbound) return;
      this.quickRuleRequested.emit({ target, preset, outbound });
      return;
    }
    this.quickRuleRequested.emit({ target, preset });
  }

  onCancel(): void {
    if (this.applyingRule()) return;
    this.copiedField.set(null);
    this.dismissed.emit();
  }

  onConfirm(): void {
    const conn = this.connection();
    if (!conn || !conn.active) {
      this.onCancel();
      return;
    }
    this.closeRequested.emit(conn);
  }

  async copyText(field: string, value: string): Promise<void> {
    if (!value) return;
    try {
      await navigator.clipboard.writeText(value);
      this.copiedField.set(field);
      if (this.copyResetTimer !== null) {
        clearTimeout(this.copyResetTimer);
      }
      this.copyResetTimer = setTimeout(() => {
        this.copiedField.set(null);
      }, 1500);
    } catch {
      // Clipboard write may fail if document lacks focus
    }
  }
}
