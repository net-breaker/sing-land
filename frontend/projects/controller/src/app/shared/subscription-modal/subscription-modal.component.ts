import {
  ChangeDetectionStrategy,
  Component,
  ElementRef,
  computed,
  effect,
  inject,
  input,
  output,
  signal,
  viewChild
} from "@angular/core";
import { I18nService } from "src/app/core/i18n/i18n.service";
import { TranslatePipe } from "src/app/core/i18n/translate.pipe";
import { ProfilesService } from "src/app/core/service/profiles.service";
import { UiModalComponent } from "src/app/shared/ui/ui-modal.component";

export interface SubscriptionModalResult {
  url: string;
  name: string;
  autoUpdate: boolean;
  updateIntervalHours: number;
}

const INTERVAL_PRESETS = [6, 12, 24, 48, 168];

function isValidHttpUrl(raw: string): boolean {
  const trimmed = raw.trim();
  if (!trimmed) return false;
  try {
    const parsed = new URL(trimmed);
    return (parsed.protocol === "http:" || parsed.protocol === "https:") && Boolean(parsed.hostname);
  } catch {
    return false;
  }
}

@Component({
  selector: "app-subscription-modal",
  standalone: true,
  imports: [UiModalComponent, TranslatePipe],
  templateUrl: "./subscription-modal.component.html",
  styleUrls: ["./subscription-modal.component.less"],
  changeDetection: ChangeDetectionStrategy.OnPush
})
export class SubscriptionModalComponent {
  private readonly i18n = inject(I18nService);
  private readonly profilesService = inject(ProfilesService);
  private readonly urlInput = viewChild<ElementRef<HTMLInputElement>>("urlInput");

  readonly open = input<boolean>(false);
  readonly mode = input<"create" | "edit">("create");
  readonly initialUrl = input<string>("");
  readonly initialName = input<string>("");
  readonly initialAutoUpdate = input<boolean>(true);
  readonly initialIntervalHours = input<number>(24);
  readonly profileId = input<string | null>(null);
  readonly subtitle = input<string>("");
  readonly submitting = input<boolean>(false);
  readonly submitError = input<string | null>(null);

  readonly submitted = output<SubscriptionModalResult>();
  readonly cancelled = output<void>();

  readonly intervalPresets = INTERVAL_PRESETS;

  readonly urlValue = signal("");
  readonly nameValue = signal("");
  readonly autoUpdateValue = signal(true);
  readonly intervalHoursValue = signal("24");
  readonly touched = signal(false);

  readonly modalTitle = computed(() =>
    this.mode() === "edit"
      ? this.i18n.t("profiles.subscription.editTitle")
      : this.i18n.t("profiles.subscription.addTitle")
  );

  readonly okText = computed(() =>
    this.mode() === "edit"
      ? this.i18n.t("common.confirm")
      : this.i18n.t("profiles.subscription.importAction")
  );

  readonly urlError = computed<string | null>(() => {
    const val = this.urlValue().trim();
    if (!val) return this.i18n.t("profiles.subscription.errorUrlRequired");
    if (!isValidHttpUrl(val)) return this.i18n.t("profiles.subscription.errorInvalidUrl");
    return null;
  });

  readonly nameError = computed<string | null>(() => {
    const val = this.nameValue().trim();
    if (this.mode() === "edit" && !val) {
      return this.i18n.t("profiles.form.errorNameRequired");
    }
    if (val && this.profilesService.existsName(val, this.profileId() ?? undefined)) {
      return this.i18n.t("profiles.form.errorNameExists");
    }
    return null;
  });

  readonly parsedIntervalHours = computed<number | null>(() => {
    const trimmed = this.intervalHoursValue().trim();
    if (!/^\d+$/.test(trimmed)) return null;
    const parsed = Number.parseInt(trimmed, 10);
    if (!Number.isSafeInteger(parsed) || parsed < 1 || parsed > 720) return null;
    return parsed;
  });

  readonly intervalError = computed<string | null>(() => {
    if (!this.autoUpdateValue()) return null;
    if (this.parsedIntervalHours() === null) {
      return this.i18n.t("profiles.subscription.errorIntervalRange");
    }
    return null;
  });

  readonly hasError = computed(
    () => this.urlError() !== null || this.nameError() !== null || this.intervalError() !== null
  );

  constructor() {
    effect(() => {
      if (this.open()) {
        this.urlValue.set(this.initialUrl());
        this.nameValue.set(this.initialName());
        this.autoUpdateValue.set(this.initialAutoUpdate());
        this.intervalHoursValue.set(String(this.initialIntervalHours() || 24));
        this.touched.set(false);
        requestAnimationFrame(() => {
          this.urlInput()?.nativeElement.focus();
        });
      }
    });
  }

  onUrlInput(event: Event): void {
    this.urlValue.set((event.target as HTMLInputElement).value);
  }

  onNameInput(event: Event): void {
    this.nameValue.set((event.target as HTMLInputElement).value);
  }

  onAutoUpdateChange(event: Event): void {
    this.autoUpdateValue.set((event.target as HTMLInputElement).checked);
  }

  onIntervalInput(event: Event): void {
    this.intervalHoursValue.set((event.target as HTMLInputElement).value);
  }

  selectPreset(hours: number): void {
    this.intervalHoursValue.set(String(hours));
  }

  onFormSubmit(event: Event): void {
    event.preventDefault();
    this.onConfirm();
  }

  onConfirm(): void {
    if (this.submitting()) return;
    this.touched.set(true);
    if (this.hasError()) return;
    this.submitted.emit({
      url: this.urlValue().trim(),
      name: this.nameValue().trim(),
      autoUpdate: this.autoUpdateValue(),
      updateIntervalHours: this.parsedIntervalHours() ?? 24
    });
  }

  onCancel(): void {
    if (!this.submitting()) {
      this.cancelled.emit();
    }
  }
}
