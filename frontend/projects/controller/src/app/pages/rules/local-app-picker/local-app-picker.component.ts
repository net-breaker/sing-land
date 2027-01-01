import {
  ChangeDetectionStrategy,
  Component,
  computed,
  effect,
  inject,
  input,
  output,
  signal,
  untracked
} from "@angular/core";
import { open } from "@tauri-apps/plugin-dialog";
import { platform } from "@tauri-apps/plugin-os";
import { UiTooltipDirective } from "@singland/shared";
import { I18nService } from "src/app/core/i18n/i18n.service";
import { TranslatePipe } from "src/app/core/i18n/translate.pipe";
import { AppMetadataService, formatFallbackAppName } from "src/app/core/service/app-metadata.service";
import {
  ExistingAppRuleMatch,
  LocalAppCandidateDto,
  LocalAppFilterTab,
  LocalAppsService,
  ProcessRuleType,
  candidateMatchesTab,
  filterLocalAppCandidates,
  findExistingAppRuleMatch,
  isCandidateSelectedInValue,
  resolveCandidateDisplayName,
  resolveCandidateIconUrl
} from "src/app/core/service/local-apps.service";
import { CustomRule } from "src/app/core/service/rules.service";
import { UiAppAvatarComponent } from "src/app/shared/ui/ui-app-avatar.component";
import { UiIconComponent } from "src/app/shared/ui/ui-icon.component";

function detectHostPlatform(): string {
  try {
    return platform();
  } catch {
    return "";
  }
}

@Component({
  selector: "app-local-app-picker",
  standalone: true,
  imports: [UiAppAvatarComponent, UiIconComponent, UiTooltipDirective, TranslatePipe],
  templateUrl: "./local-app-picker.component.html",
  styleUrls: ["./local-app-picker.component.less"],
  changeDetection: ChangeDetectionStrategy.OnPush
})
export class LocalAppPickerComponent {
  private readonly i18n = inject(I18nService);
  private readonly appMetadataService = inject(AppMetadataService);
  readonly localAppsService = inject(LocalAppsService);

  readonly ruleType = input.required<ProcessRuleType>();
  readonly currentValue = input<string>("");
  readonly customRules = input<readonly CustomRule[]>([]);
  readonly directOutbound = input<string>("direct");
  readonly active = input<boolean>(true);

  readonly candidateToggled = output<LocalAppCandidateDto>();
  readonly candidateSelected = output<LocalAppCandidateDto>();

  readonly filterTabs: readonly LocalAppFilterTab[] = ["apps", "recent", "all"];

  readonly activeTab = signal<LocalAppFilterTab>("apps");
  readonly searchQuery = signal("");
  readonly browsing = signal(false);

  readonly metadataMap = this.appMetadataService.metadataByPath;

  readonly tabCounts = computed<Record<LocalAppFilterTab, number>>(() => {
    const all = this.localAppsService.candidates();
    let apps = 0;
    let recent = 0;
    for (const item of all) {
      if (candidateMatchesTab(item, "apps")) apps++;
      if (candidateMatchesTab(item, "recent")) recent++;
    }
    return {
      apps,
      recent,
      all: all.length
    };
  });

  readonly filteredCandidates = computed<LocalAppCandidateDto[]>(() =>
    filterLocalAppCandidates(
      this.localAppsService.candidates(),
      this.activeTab(),
      this.searchQuery(),
      this.metadataMap()
    )
  );

  constructor() {
    effect(() => {
      if (!this.active()) return;
      untracked(() => {
        this.searchQuery.set("");
        void this.localAppsService.loadCandidates();
      });
    });

    effect(() => {
      if (!this.active()) return;
      const visible = this.filteredCandidates();
      if (visible.length === 0) return;

      const paths: string[] = [];
      for (const item of visible) {
        if (!item.metadataResolved && item.processPath) {
          paths.push(item.processPath);
        }
      }
      if (paths.length > 0) {
        untracked(() => this.appMetadataService.ensureResolved(paths));
      }
    });
  }

  tabLabel(tab: LocalAppFilterTab): string {
    return this.i18n.t(`rules.appPicker.tabs.${tab}`);
  }

  setTab(tab: LocalAppFilterTab): void {
    this.activeTab.set(tab);
  }

  onSearchInput(event: Event): void {
    const inputEl = event.target as HTMLInputElement | null;
    if (!inputEl) return;
    this.searchQuery.set(inputEl.value);
  }

  clearSearch(): void {
    this.searchQuery.set("");
  }

  refresh(): void {
    void this.localAppsService.loadCandidates();
  }

  displayName(candidate: LocalAppCandidateDto): string {
    return resolveCandidateDisplayName(candidate, this.metadataMap());
  }

  iconUrl(candidate: LocalAppCandidateDto): string | null {
    return resolveCandidateIconUrl(candidate, this.metadataMap());
  }

  showProcessSub(candidate: LocalAppCandidateDto): boolean {
    const name = candidate.processName.trim();
    if (!name) return false;
    const display = this.displayName(candidate).trim().toLowerCase();
    const fallback = formatFallbackAppName(name).toLowerCase();
    return display !== name.toLowerCase() && display !== fallback;
  }

  isSelected(candidate: LocalAppCandidateDto): boolean {
    return isCandidateSelectedInValue(this.currentValue(), this.ruleType(), candidate);
  }

  existingRule(candidate: LocalAppCandidateDto): ExistingAppRuleMatch | null {
    return findExistingAppRuleMatch(candidate, this.customRules(), this.directOutbound());
  }

  existingRuleTooltip(existing: ExistingAppRuleMatch): string {
    const target =
      existing.match.rule.action === "reject"
        ? this.i18n.t("rules.ruleAction.reject")
        : existing.match.rule.outbound;
    return this.i18n.t("rules.appPicker.badges.hasRuleTooltip", { target });
  }

  onToggleCandidate(candidate: LocalAppCandidateDto): void {
    this.candidateToggled.emit(candidate);
  }

  async browseExecutable(): Promise<void> {
    if (this.browsing()) return;
    this.browsing.set(true);
    try {
      const hostOs = detectHostPlatform();
      const filters =
        hostOs === "windows"
          ? [
              {
                name: this.i18n.t("rules.appPicker.exeFilterName"),
                extensions: ["exe"]
              }
            ]
          : hostOs === "macos"
            ? [
                {
                  name: this.i18n.t("rules.appPicker.appFilterName"),
                  extensions: ["app"]
                }
              ]
            : undefined;

      const selected = await open({
        title: this.i18n.t("rules.appPicker.browseDialogTitle"),
        multiple: false,
        directory: false,
        filters
      });
      if (!selected || Array.isArray(selected)) return;

      const inspected = await this.localAppsService.inspectExecutablePath(selected);
      if (inspected) {
        this.candidateSelected.emit(inspected);
      }
    } finally {
      this.browsing.set(false);
    }
  }
}
