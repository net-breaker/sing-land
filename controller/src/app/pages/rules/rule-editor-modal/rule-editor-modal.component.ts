import { ChangeDetectionStrategy, Component, computed, effect, inject, input, output, signal } from "@angular/core";
import { I18nService } from "src/app/core/i18n/i18n.service";
import { TranslatePipe } from "src/app/core/i18n/translate.pipe";
import {
  CUSTOM_RULE_ACTIONS,
  CUSTOM_RULE_TYPES,
  CustomRule,
  CustomRuleAction,
  CustomRuleType,
  OutboundSummaryDto,
  RuleSetInfoDto
} from "src/app/core/service/rules.service";
import { UiModalComponent } from "src/app/shared/ui/ui-modal.component";
import { SelectOption, UiSelectComponent } from "src/app/shared/ui/ui-select.component";

const CUSTOM_OUTBOUND_SENTINEL = "__custom__";

function splitValues(raw: string): string[] {
  return raw
    .split(/[,，\n\r]/)
    .map((item) => item.trim())
    .filter((item) => item.length > 0);
}

function isValidIpv4(ip: string): boolean {
  const parts = ip.split(".");
  if (parts.length !== 4) return false;
  return parts.every((part) => {
    if (!/^\d{1,3}$/.test(part)) return false;
    if (part.length > 1 && part.startsWith("0")) return false;
    const num = Number(part);
    return num >= 0 && num <= 255;
  });
}

function isValidIpv6(ip: string): boolean {
  if (!ip.includes(":") || ip.includes(":::") || /\s/.test(ip)) return false;
  const halves = ip.split("::");
  if (halves.length > 2) return false;
  const groups = halves.flatMap((half) => (half === "" ? [] : half.split(":")));
  if (halves.length === 1 && groups.length !== 8) return false;
  if (halves.length === 2 && groups.length >= 8) return false;
  return groups.every((group) => /^[0-9a-fA-F]{1,4}$/.test(group));
}

function isValidCidrEntry(raw: string): boolean {
  const trimmed = raw.trim();
  if (!trimmed || /\s/.test(trimmed)) return false;
  const slashIdx = trimmed.indexOf("/");
  if (slashIdx === -1) {
    return isValidIpv4(trimmed) || isValidIpv6(trimmed);
  }
  const ip = trimmed.slice(0, slashIdx);
  const prefixStr = trimmed.slice(slashIdx + 1);
  if (!/^\d{1,3}$/.test(prefixStr)) return false;
  const prefix = Number(prefixStr);
  if (isValidIpv4(ip)) return prefix >= 0 && prefix <= 32;
  if (isValidIpv6(ip)) return prefix >= 0 && prefix <= 128;
  return false;
}

@Component({
  selector: "app-rule-editor-modal",
  standalone: true,
  imports: [UiModalComponent, UiSelectComponent, TranslatePipe],
  templateUrl: "./rule-editor-modal.component.html",
  styleUrls: ["./rule-editor-modal.component.less"],
  changeDetection: ChangeDetectionStrategy.OnPush
})
export class RuleEditorModalComponent {
  private readonly i18n = inject(I18nService);

  readonly open = input<boolean>(false);
  readonly editingRule = input<CustomRule | null>(null);
  readonly outbounds = input<readonly OutboundSummaryDto[]>([]);
  readonly ruleSets = input<readonly RuleSetInfoDto[]>([]);
  readonly saving = input<boolean>(false);

  readonly dismissed = output<void>();
  readonly submitted = output<CustomRule>();

  readonly ruleTypes = CUSTOM_RULE_TYPES;
  readonly ruleActions = CUSTOM_RULE_ACTIONS;
  readonly customOutboundSentinel = CUSTOM_OUTBOUND_SENTINEL;

  readonly ruleTypeSelectOptions = computed<SelectOption<CustomRuleType>[]>(() =>
    this.ruleTypes.map((item) => ({
      value: item,
      label: this.ruleTypeLabel(item),
      hint: item
    }))
  );

  readonly ruleType = signal<CustomRuleType>("domain_suffix");
  readonly value = signal("");
  readonly action = signal<CustomRuleAction>("route");
  readonly selectedOutbound = signal("direct");
  readonly customOutbound = signal("");
  readonly invert = signal(false);
  readonly enabled = signal(true);
  readonly remark = signal("");
  readonly showErrors = signal(false);

  readonly outboundOptions = computed<string[]>(() => {
    const tags: string[] = [];
    const seen = new Set<string>();
    const add = (tag: string) => {
      const trimmed = tag.trim();
      if (!trimmed || seen.has(trimmed)) return;
      seen.add(trimmed);
      tags.push(trimmed);
    };

    for (const ob of this.outbounds()) {
      add(ob.tag);
    }
    if (!tags.some((t) => t.toLowerCase() === "direct")) {
      add("direct");
    }
    return tags;
  });

  readonly isUsingCustomOutbound = computed(
    () => this.selectedOutbound() === CUSTOM_OUTBOUND_SENTINEL
  );

  readonly effectiveOutbound = computed(() =>
    this.isUsingCustomOutbound() ? this.customOutbound().trim() : this.selectedOutbound().trim()
  );

  readonly valuePlaceholder = computed(() =>
    this.i18n.t(`rules.form.placeholders.${this.ruleType()}`)
  );

  readonly valueError = computed<string | null>(() => {
    const values = splitValues(this.value());
    if (values.length === 0) {
      return this.i18n.t("rules.form.errors.valueRequired");
    }

    const type = this.ruleType();
    if (type === "port") {
      const valid = values.every((item) => {
        if (!/^\d+$/.test(item)) return false;
        const num = Number(item);
        return Number.isSafeInteger(num) && num >= 1 && num <= 65535;
      });
      return valid ? null : this.i18n.t("rules.form.errors.invalidPort");
    }

    if (type === "ip_cidr" || type === "source_ip_cidr") {
      const valid = values.every((item) => isValidCidrEntry(item));
      return valid ? null : this.i18n.t("rules.form.errors.invalidCidr");
    }

    if (type === "domain_regex") {
      for (const item of values) {
        try {
          new RegExp(item);
        } catch {
          return this.i18n.t("rules.form.errors.invalidRegex");
        }
      }
    }

    return null;
  });

  readonly outboundError = computed<string | null>(() => {
    if (this.action() !== "route") return null;
    if (!this.effectiveOutbound()) {
      return this.i18n.t("rules.form.errors.outboundRequired");
    }
    return null;
  });

  readonly modalTitle = computed(() =>
    this.editingRule() ? this.i18n.t("rules.form.editTitle") : this.i18n.t("rules.form.addTitle")
  );

  readonly outboundSelectOptions = computed<SelectOption[]>(() => [
    ...this.outboundOptions().map((tag) => ({ value: tag, label: tag })),
    {
      value: CUSTOM_OUTBOUND_SENTINEL,
      label: this.i18n.t("rules.form.outboundCustomOption")
    }
  ]);

  constructor() {
    effect(() => {
      if (!this.open()) return;
      const rule = this.editingRule();
      const options = this.outboundOptions();
      this.showErrors.set(false);

      if (rule) {
        this.ruleType.set(rule.ruleType);
        this.value.set(rule.value);
        this.action.set(rule.action);
        this.invert.set(rule.invert);
        this.enabled.set(rule.enabled);
        this.remark.set(rule.remark);

        if (rule.action === "route") {
          if (options.includes(rule.outbound)) {
            this.selectedOutbound.set(rule.outbound);
            this.customOutbound.set("");
          } else {
            this.selectedOutbound.set(CUSTOM_OUTBOUND_SENTINEL);
            this.customOutbound.set(rule.outbound);
          }
        } else {
          this.selectedOutbound.set(options[0] ?? "direct");
          this.customOutbound.set("");
        }
      } else {
        this.ruleType.set("domain_suffix");
        this.value.set("");
        this.action.set("route");
        this.selectedOutbound.set(options[0] ?? "direct");
        this.customOutbound.set("");
        this.invert.set(false);
        this.enabled.set(true);
        this.remark.set("");
      }
    });
  }

  ruleTypeLabel(type: CustomRuleType): string {
    return this.i18n.t(`rules.types.${type}`);
  }

  actionLabel(action: CustomRuleAction): string {
    return this.i18n.t(`rules.ruleAction.${action}`);
  }

  onRuleTypeChange(value: string): void {
    this.ruleType.set(value as CustomRuleType);
  }

  onValueInput(event: Event): void {
    const input = event.target as HTMLInputElement | null;
    if (!input) return;
    this.value.set(input.value);
  }

  appendRuleSetTag(tag: string): void {
    const existing = splitValues(this.value());
    if (existing.includes(tag)) return;
    this.value.set([...existing, tag].join(", "));
  }

  setAction(action: CustomRuleAction): void {
    this.action.set(action);
  }

  onOutboundSelectChange(value: string): void {
    this.selectedOutbound.set(value);
  }

  onCustomOutboundInput(event: Event): void {
    const input = event.target as HTMLInputElement | null;
    if (!input) return;
    this.customOutbound.set(input.value);
  }

  onInvertChange(event: Event): void {
    const input = event.target as HTMLInputElement | null;
    if (!input) return;
    this.invert.set(input.checked);
  }

  onEnabledChange(event: Event): void {
    const input = event.target as HTMLInputElement | null;
    if (!input) return;
    this.enabled.set(input.checked);
  }

  onRemarkInput(event: Event): void {
    const input = event.target as HTMLInputElement | null;
    if (!input) return;
    this.remark.set(input.value);
  }

  onCancel(): void {
    this.dismissed.emit();
  }

  onConfirm(): void {
    this.showErrors.set(true);
    if (this.valueError() || this.outboundError()) {
      return;
    }

    const existing = this.editingRule();
    const id = existing?.id ?? crypto.randomUUID().replace(/-/g, "");
    const payload: CustomRule = {
      id,
      enabled: this.enabled(),
      ruleType: this.ruleType(),
      value: splitValues(this.value()).join(", "),
      action: this.action(),
      outbound: this.action() === "route" ? this.effectiveOutbound() : "",
      invert: this.invert(),
      remark: this.remark().trim()
    };

    this.submitted.emit(payload);
  }
}
