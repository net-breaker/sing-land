import { ChangeDetectionStrategy, Component, computed, inject } from "@angular/core";
import { I18nService } from "src/app/core/i18n/i18n.service";
import { LanguagePreference } from "src/app/core/i18n/i18n.types";
import { TranslatePipe } from "src/app/core/i18n/translate.pipe";

@Component({
  selector: "app-setting",
  imports: [TranslatePipe],
  templateUrl: "./setting.component.html",
  styleUrls: ["./setting.component.less"],
  changeDetection: ChangeDetectionStrategy.OnPush
})
export class SettingComponent {
  readonly i18n = inject(I18nService);

  readonly systemLanguageLabel = computed(() => {
    const detected = this.i18n.systemLocale();
    return this.i18n.t("settings.general.followSystem", {
      language: this.i18n.getLocaleLabel(detected)
    });
  });

  onLanguageChange(event: Event): void {
    const select = event.target as HTMLSelectElement | null;
    if (!select) return;
    this.i18n.setPreference(select.value as LanguagePreference);
  }
}
