import {
  ChangeDetectionStrategy,
  Component,
  DestroyRef,
  ElementRef,
  computed,
  effect,
  inject,
  signal,
  viewChild
} from "@angular/core";
import { takeUntilDestroyed } from "@angular/core/rxjs-interop";
import { ActivatedRoute, RouterLink } from "@angular/router";
import { UiTooltipDirective, UiTooltipService } from "@singland/shared";
import { I18nService } from "src/app/core/i18n/i18n.service";
import { TranslatePipe } from "src/app/core/i18n/translate.pipe";
import { NotificationProvider } from "src/app/core/provider/notification.provider";
import {
  AppMetadataService,
  resolveAppDisplayName,
  resolveAppIconDataUrl
} from "src/app/core/service/app-metadata.service";
import {
  ActiveRuleItem,
  CustomRule,
  CustomRuleType,
  RuleBadgeTone,
  RuleSetInfoDto,
  RulesService,
  classifyTargetTone
} from "src/app/core/service/rules.service";
import { SingboxService } from "src/app/core/service/singbox.service";
import { formatError, isPrivilegeRequiredError } from "src/app/core/utils/error.util";
import { UiAppAvatarComponent } from "src/app/shared/ui/ui-app-avatar.component";
import { UiIconComponent } from "src/app/shared/ui/ui-icon.component";
import { UiModalComponent } from "src/app/shared/ui/ui-modal.component";
import { SelectOption, UiSelectComponent } from "src/app/shared/ui/ui-select.component";
import { splitRuleValues } from "../connections/connection-quick-rule.util";
import {
  ProfileRowGeometry,
  clampDragOffsetY,
  computeDraggedStride,
  computeRowShiftY,
  computeTargetIndex
} from "../profiles/profile-reorder.util";
import { RuleDetailModalComponent } from "./rule-detail-modal/rule-detail-modal.component";
import { RuleEditorModalComponent } from "./rule-editor-modal/rule-editor-modal.component";

const DRAG_ACTIVATION_THRESHOLD_PX = 4;
const AUTO_SCROLL_EDGE_PX = 44;
const AUTO_SCROLL_MAX_STEP_PX = 10;

interface RuleDragSession {
  pointerId: number;
  ruleId: string;
  fromIndex: number;
  idsKey: string;
  startClientX: number;
  startClientY: number;
  lastClientY: number;
  activated: boolean;
  rows: ProfileRowGeometry[];
  stride: number;
  scrollContainer: HTMLElement | null;
  startScrollTop: number;
}

function findScrollContainer(start: HTMLElement | null): HTMLElement | null {
  let current = start?.parentElement ?? null;
  while (current) {
    const overflowY = getComputedStyle(current).overflowY;
    if (overflowY === "auto" || overflowY === "scroll") {
      return current;
    }
    current = current.parentElement;
  }
  return null;
}

export type RulesTab = "active" | "custom" | "ruleSets";
export type RuleSetTypeFilter = "ALL" | "remote" | "local" | "inline";

function matchesActiveRule(rule: ActiveRuleItem, query: string): boolean {
  const fields = [
    rule.isFinal ? "final" : `#${rule.index}`,
    rule.rawType,
    rule.matcher,
    rule.payload,
    rule.target,
    rule.action,
    rule.rawProxy
  ];
  return fields.some((field) => field && field.toLowerCase().includes(query));
}

function matchesCustomRule(rule: CustomRule, query: string): boolean {
  const fields = [rule.ruleType, rule.value, rule.action, rule.outbound, rule.remark];
  return fields.some((field) => field && field.toLowerCase().includes(query));
}

function matchesRuleSet(rs: RuleSetInfoDto, query: string): boolean {
  const fields = [rs.tag, rs.ruleSetType, rs.format, rs.url, rs.path, rs.downloadDetour];
  return fields.some((field) => field && field.toLowerCase().includes(query));
}

@Component({
  selector: "app-rules",
  standalone: true,
  imports: [
    RouterLink,
    UiAppAvatarComponent,
    UiIconComponent,
    UiModalComponent,
    UiSelectComponent,
    UiTooltipDirective,
    TranslatePipe,
    RuleEditorModalComponent,
    RuleDetailModalComponent
  ],
  templateUrl: "./rules.component.html",
  styleUrls: ["./rules.component.less"],
  changeDetection: ChangeDetectionStrategy.OnPush
})
export class RulesComponent {
  private readonly destroyRef = inject(DestroyRef);
  private readonly route = inject(ActivatedRoute);
  private readonly i18n = inject(I18nService);
  private readonly appMetadataService = inject(AppMetadataService);
  private readonly singboxService = inject(SingboxService);
  private readonly notificationProvider = inject(NotificationProvider);
  private readonly tooltipService = inject(UiTooltipService);
  private readonly customRulesListEl = viewChild<ElementRef<HTMLElement>>("customRulesList");
  readonly rulesService = inject(RulesService);

  readonly ruleSetTypeFilters: readonly RuleSetTypeFilter[] = ["ALL", "remote", "local", "inline"];

  readonly activeTab = signal<RulesTab>("active");
  readonly searchQuery = signal("");
  readonly targetFilter = signal<string>("ALL");
  readonly ruleSetTypeFilter = signal<RuleSetTypeFilter>("ALL");
  readonly startingCore = signal(false);

  readonly editorOpen = signal(false);
  readonly editingRule = signal<CustomRule | null>(null);
  readonly inspectingRule = signal<ActiveRuleItem | null>(null);
  readonly deleteTarget = signal<CustomRule | null>(null);
  readonly copiedRuleSetTag = signal<string | null>(null);

  readonly draggingRuleId = signal<string | null>(null);
  readonly dragFromIndex = signal(-1);
  readonly dragTargetIndex = signal(-1);
  readonly dragOffsetY = signal(0);
  readonly dragStride = signal(0);

  private dragSession: RuleDragSession | null = null;
  private autoScrollRafId: number | null = null;
  private copyTimer: ReturnType<typeof setTimeout> | null = null;

  private readonly onWindowPointerMove = (event: PointerEvent): void => {
    const session = this.dragSession;
    if (!session || event.pointerId !== session.pointerId) return;

    session.lastClientY = event.clientY;
    if (!session.activated) {
      const dx = event.clientX - session.startClientX;
      const dy = event.clientY - session.startClientY;
      if (Math.hypot(dx, dy) < DRAG_ACTIVATION_THRESHOLD_PX) {
        return;
      }
      session.activated = true;
      this.tooltipService.hide(true);
      this.draggingRuleId.set(session.ruleId);
      this.dragFromIndex.set(session.fromIndex);
      this.dragTargetIndex.set(session.fromIndex);
      this.dragStride.set(session.stride);
    }

    event.preventDefault();
    this.updateDragMetrics(session);
    this.ensureAutoScrollLoop();
  };

  private readonly onWindowPointerUp = (event: PointerEvent): void => {
    const session = this.dragSession;
    if (!session || event.pointerId !== session.pointerId) return;

    const wasActivated = session.activated;
    const sourceId = session.ruleId;
    const fromIndex = session.fromIndex;
    const targetIndex = this.dragTargetIndex();

    this.teardownDragSession();

    if (wasActivated && targetIndex >= 0 && targetIndex !== fromIndex) {
      void this.rulesService.reorderCustomRule(sourceId, targetIndex);
    }
  };

  private readonly onWindowPointerCancel = (event: PointerEvent): void => {
    if (this.dragSession && event.pointerId === this.dragSession.pointerId) {
      this.teardownDragSession();
    }
  };

  private readonly onWindowKeydown = (event: KeyboardEvent): void => {
    if (event.key === "Escape" && this.dragSession) {
      event.preventDefault();
      this.teardownDragSession();
    }
  };

  private readonly onWindowBlur = (): void => {
    if (this.dragSession) {
      this.teardownDragSession();
    }
  };

  readonly targetFilterOptions = computed<string[]>(() => {
    const seen = new Set<string>();
    const options: string[] = [];
    for (const rule of this.rulesService.activeRules()) {
      const target = rule.target.trim();
      if (target && !seen.has(target)) {
        seen.add(target);
        options.push(target);
      }
    }
    return options;
  });

  readonly targetFilterSelectOptions = computed<SelectOption[]>(() => [
    { value: "ALL", label: this.i18n.t("rules.filter.allTargets") },
    ...this.targetFilterOptions().map((target) => ({ value: target, label: target }))
  ]);

  readonly ruleSetTypeSelectOptions = computed<SelectOption<RuleSetTypeFilter>[]>(() =>
    this.ruleSetTypeFilters.map((item) => ({
      value: item,
      label: this.ruleSetTypeFilterLabel(item)
    }))
  );

  readonly effectiveTargetFilter = computed<string>(() => {
    const current = this.targetFilter();
    if (current === "ALL") return "ALL";
    return this.targetFilterOptions().includes(current) ? current : "ALL";
  });

  readonly filteredActiveRules = computed<ActiveRuleItem[]>(() => {
    const query = this.searchQuery().trim().toLowerCase();
    const target = this.effectiveTargetFilter();
    let list = this.rulesService.activeRules();
    if (target !== "ALL") {
      list = list.filter((item) => item.target === target);
    }
    if (query) {
      list = list.filter((item) => matchesActiveRule(item, query));
    }
    return list;
  });

  readonly filteredCustomRules = computed<CustomRule[]>(() => {
    const query = this.searchQuery().trim().toLowerCase();
    const list = this.rulesService.customRules();
    if (!query) return list;
    return list.filter((item) => matchesCustomRule(item, query));
  });

  readonly filteredRuleSets = computed<RuleSetInfoDto[]>(() => {
    const query = this.searchQuery().trim().toLowerCase();
    const typeFilter = this.ruleSetTypeFilter();
    let list = this.rulesService.ruleSets();
    if (typeFilter !== "ALL") {
      list = list.filter((item) => item.ruleSetType.toLowerCase() === typeFilter);
    }
    if (query) {
      list = list.filter((item) => matchesRuleSet(item, query));
    }
    return list;
  });

  readonly searchPlaceholder = computed(() =>
    this.i18n.t(`rules.searchPlaceholder.${this.activeTab()}`)
  );

  readonly hasActiveFilter = computed<boolean>(() => {
    if (this.searchQuery().trim().length > 0) return true;
    if (this.activeTab() === "active" && this.effectiveTargetFilter() !== "ALL") return true;
    if (this.activeTab() === "ruleSets" && this.ruleSetTypeFilter() !== "ALL") return true;
    return false;
  });

  readonly finalOutboundBadge = computed<string | null>(() => {
    const target = this.rulesService.profileOverview()?.finalOutbound?.trim();
    if (!target) return null;
    return this.i18n.t("rules.stats.finalPrefix", { target });
  });

  readonly canReorderCustomRules = computed<boolean>(
    () => this.searchQuery().trim().length === 0 && !this.rulesService.savingCustomRules()
  );

  constructor() {
    this.route.queryParamMap.pipe(takeUntilDestroyed(this.destroyRef)).subscribe((params) => {
      const tab = params.get("tab");
      if (tab === "active" || tab === "custom" || tab === "ruleSets") {
        this.activeTab.set(tab);
      }
    });

    effect(() => {
      const paths: string[] = [];
      for (const rule of this.rulesService.customRules()) {
        if (rule.ruleType !== "process_path") continue;
        for (const item of splitRuleValues(rule.value)) {
          paths.push(item);
        }
      }
      if (paths.length > 0) {
        this.appMetadataService.ensureResolved(paths);
      }
    });

    effect(() => {
      const idsKey = this.rulesService
        .customRules()
        .map((rule) => rule.id)
        .join("\0");
      if (this.dragSession && this.dragSession.idsKey !== idsKey) {
        this.teardownDragSession();
      }
    });

    this.destroyRef.onDestroy(() => {
      this.teardownDragSession();
      if (this.copyTimer) {
        clearTimeout(this.copyTimer);
      }
    });
  }

  setTab(tab: RulesTab): void {
    this.activeTab.set(tab);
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
    const target = event.target as HTMLInputElement | null;
    if (!target) return;
    this.searchQuery.set(target.value);
  }

  clearSearch(): void {
    this.searchQuery.set("");
  }

  clearFilters(): void {
    this.searchQuery.set("");
    this.targetFilter.set("ALL");
    this.ruleSetTypeFilter.set("ALL");
  }

  onTargetFilterChange(value: string): void {
    this.targetFilter.set(value);
  }

  onRuleSetTypeFilterChange(value: string): void {
    this.ruleSetTypeFilter.set(value as RuleSetTypeFilter);
  }

  openAddModal(): void {
    this.editingRule.set(null);
    this.editorOpen.set(true);
  }

  openEditModal(rule: CustomRule): void {
    this.editingRule.set(rule);
    this.editorOpen.set(true);
  }

  closeEditorModal(): void {
    if (this.rulesService.savingCustomRules()) return;
    this.editorOpen.set(false);
    this.editingRule.set(null);
  }

  async onRuleSubmitted(rule: CustomRule): Promise<void> {
    const ok = await this.rulesService.upsertCustomRule(rule);
    if (ok) {
      this.editorOpen.set(false);
      this.editingRule.set(null);
      if (this.activeTab() !== "custom") {
        this.activeTab.set("custom");
      }
    }
  }

  async onToggleCustomRule(rule: CustomRule, event: Event): Promise<void> {
    const input = event.target as HTMLInputElement | null;
    if (!input) return;
    const nextEnabled = input.checked;
    const ok = await this.rulesService.toggleCustomRule(rule.id, nextEnabled);
    if (!ok) {
      input.checked = rule.enabled;
    }
  }

  ruleShiftY(index: number): number {
    if (this.draggingRuleId() === null) return 0;
    return computeRowShiftY(index, this.dragFromIndex(), this.dragTargetIndex(), this.dragStride());
  }

  onRuleHandlePointerDown(event: PointerEvent, rule: CustomRule, index: number): void {
    if (event.button !== 0 || !event.isPrimary) return;
    if (!this.canReorderCustomRules() || this.filteredCustomRules().length <= 1) return;
    if (this.editorOpen() || this.deleteTarget() !== null) return;

    event.stopPropagation();

    const listEl = this.customRulesListEl()?.nativeElement;
    if (!listEl) return;

    const rowEls = Array.from(listEl.querySelectorAll<HTMLElement>(".custom-rule-row"));
    if (rowEls.length <= 1 || index < 0 || index >= rowEls.length) return;

    const rows: ProfileRowGeometry[] = rowEls.map((el) => {
      const rect = el.getBoundingClientRect();
      return {
        id: el.dataset["ruleId"] ?? "",
        top: rect.top,
        height: rect.height,
        midY: rect.top + rect.height / 2
      };
    });

    const scrollContainer = findScrollContainer(listEl);
    this.teardownDragSession();

    this.dragSession = {
      pointerId: event.pointerId,
      ruleId: rule.id,
      fromIndex: index,
      idsKey: this.rulesService
        .customRules()
        .map((item) => item.id)
        .join("\0"),
      startClientX: event.clientX,
      startClientY: event.clientY,
      lastClientY: event.clientY,
      activated: false,
      rows,
      stride: computeDraggedStride(rows, index),
      scrollContainer,
      startScrollTop: scrollContainer?.scrollTop ?? 0
    };

    window.addEventListener("pointermove", this.onWindowPointerMove, { passive: false });
    window.addEventListener("pointerup", this.onWindowPointerUp);
    window.addEventListener("pointercancel", this.onWindowPointerCancel);
    window.addEventListener("keydown", this.onWindowKeydown, { capture: true });
    window.addEventListener("blur", this.onWindowBlur);
  }

  onCustomRuleKeydown(event: KeyboardEvent, rule: CustomRule, index: number): void {
    if (event.target !== event.currentTarget) return;
    if (!event.altKey || (event.key !== "ArrowUp" && event.key !== "ArrowDown")) return;
    if (!this.canReorderCustomRules()) return;

    const targetIndex = event.key === "ArrowUp" ? index - 1 : index + 1;
    if (targetIndex < 0 || targetIndex >= this.filteredCustomRules().length) return;
    event.preventDefault();
    void this.rulesService.reorderCustomRule(rule.id, targetIndex);
  }

  private updateDragMetrics(session: RuleDragSession): void {
    const scrollDelta = session.scrollContainer
      ? session.scrollContainer.scrollTop - session.startScrollTop
      : 0;
    const rawOffsetY = session.lastClientY - session.startClientY + scrollDelta;
    const clampedOffsetY = clampDragOffsetY(rawOffsetY, session.fromIndex, session.rows);
    const targetIndex = computeTargetIndex(session.rows, session.fromIndex, clampedOffsetY);

    this.dragOffsetY.set(clampedOffsetY);
    this.dragTargetIndex.set(targetIndex);
  }

  private ensureAutoScrollLoop(): void {
    if (this.autoScrollRafId !== null) return;
    const tick = (): void => {
      this.autoScrollRafId = null;
      const session = this.dragSession;
      const container = session?.scrollContainer;
      if (!session || !session.activated || !container) return;

      const rect = container.getBoundingClientRect();
      let step = 0;
      if (session.lastClientY < rect.top + AUTO_SCROLL_EDGE_PX && container.scrollTop > 0) {
        const ratio = Math.min(1, (rect.top + AUTO_SCROLL_EDGE_PX - session.lastClientY) / AUTO_SCROLL_EDGE_PX);
        step = -Math.max(2, Math.round(ratio * AUTO_SCROLL_MAX_STEP_PX));
      } else if (
        session.lastClientY > rect.bottom - AUTO_SCROLL_EDGE_PX &&
        container.scrollTop + container.clientHeight < container.scrollHeight
      ) {
        const ratio = Math.min(
          1,
          (session.lastClientY - (rect.bottom - AUTO_SCROLL_EDGE_PX)) / AUTO_SCROLL_EDGE_PX
        );
        step = Math.max(2, Math.round(ratio * AUTO_SCROLL_MAX_STEP_PX));
      }

      if (step !== 0) {
        const prev = container.scrollTop;
        container.scrollTop += step;
        if (container.scrollTop !== prev) {
          this.updateDragMetrics(session);
          this.autoScrollRafId = requestAnimationFrame(tick);
        }
      }
    };
    this.autoScrollRafId = requestAnimationFrame(tick);
  }

  private teardownDragSession(): void {
    if (this.autoScrollRafId !== null) {
      cancelAnimationFrame(this.autoScrollRafId);
      this.autoScrollRafId = null;
    }
    this.dragSession = null;
    this.draggingRuleId.set(null);
    this.dragFromIndex.set(-1);
    this.dragTargetIndex.set(-1);
    this.dragOffsetY.set(0);
    this.dragStride.set(0);

    window.removeEventListener("pointermove", this.onWindowPointerMove);
    window.removeEventListener("pointerup", this.onWindowPointerUp);
    window.removeEventListener("pointercancel", this.onWindowPointerCancel);
    window.removeEventListener("keydown", this.onWindowKeydown, { capture: true });
    window.removeEventListener("blur", this.onWindowBlur);
  }

  requestDeleteCustomRule(rule: CustomRule): void {
    this.deleteTarget.set(rule);
  }

  cancelDeleteCustomRule(): void {
    if (!this.rulesService.savingCustomRules()) {
      this.deleteTarget.set(null);
    }
  }

  async confirmDeleteCustomRule(): Promise<void> {
    const target = this.deleteTarget();
    if (!target) return;
    const ok = await this.rulesService.deleteCustomRule(target.id);
    if (ok) {
      this.deleteTarget.set(null);
    }
  }

  inspectActiveRule(rule: ActiveRuleItem): void {
    this.inspectingRule.set(rule);
  }

  closeDetailModal(): void {
    this.inspectingRule.set(null);
  }

  customRuleTypeLabel(type: CustomRuleType): string {
    return this.i18n.t(`rules.types.${type}`);
  }

  customRuleAppVisual(rule: CustomRule): { displayName: string; iconUrl: string | null } | null {
    if (rule.ruleType !== "process_path") return null;
    const values = splitRuleValues(rule.value);
    if (values.length !== 1) return null;
    const processPath = values[0];
    const map = this.appMetadataService.metadataByPath();
    const displayName = resolveAppDisplayName(processPath, processPath, map);
    const iconUrl = resolveAppIconDataUrl(processPath, map);
    return { displayName, iconUrl };
  }

  customRuleTargetText(rule: CustomRule): string {
    if (rule.action === "reject") {
      return this.i18n.t("rules.ruleAction.reject");
    }
    return rule.outbound;
  }

  customRuleTargetTone(rule: CustomRule): RuleBadgeTone {
    return classifyTargetTone(rule.action, rule.action === "reject" ? "reject" : rule.outbound);
  }

  ruleSetTypeLabel(type: string): string {
    const lower = type.trim().toLowerCase();
    if (lower === "remote" || lower === "local" || lower === "inline") {
      return this.i18n.t(`rules.ruleSetTypes.${lower}`);
    }
    return type || this.i18n.t("common.unknown");
  }

  ruleSetTypeFilterLabel(filter: RuleSetTypeFilter): string {
    if (filter === "ALL") return this.i18n.t("rules.filter.allTypes");
    return this.i18n.t(`rules.ruleSetTypes.${filter}`);
  }

  ruleSetTypeTone(type: string): RuleBadgeTone {
    const lower = type.trim().toLowerCase();
    if (lower === "remote") return "info";
    if (lower === "local") return "good";
    return "muted";
  }

  inlineRulesCountLabel(count: number): string {
    return this.i18n.t("rules.badges.inlineRulesCount", { count });
  }

  async copyRuleSetSource(rs: RuleSetInfoDto): Promise<void> {
    const text = rs.url || rs.path;
    if (!text) return;
    try {
      await navigator.clipboard.writeText(text);
      this.copiedRuleSetTag.set(rs.tag);
      if (this.copyTimer) clearTimeout(this.copyTimer);
      this.copyTimer = setTimeout(() => {
        this.copiedRuleSetTag.set(null);
        this.copyTimer = null;
      }, 1500);
    } catch {
      // Clipboard may be unavailable when unfocused.
    }
  }
}
