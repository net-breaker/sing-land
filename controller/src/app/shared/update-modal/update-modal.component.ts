import { ChangeDetectionStrategy, Component, computed, inject } from "@angular/core";
import { I18nService } from "src/app/core/i18n/i18n.service";
import { TranslatePipe } from "src/app/core/i18n/translate.pipe";
import { UpdaterService } from "src/app/core/service/updater.service";
import { FormatBytesPipe } from "src/app/pipe/format-bytes.pipe";
import { UiIconComponent } from "../ui/ui-icon.component";
import { UiModalComponent } from "../ui/ui-modal.component";

@Component({
  selector: "app-update-modal",
  standalone: true,
  imports: [UiModalComponent, UiIconComponent, TranslatePipe, FormatBytesPipe],
  templateUrl: "./update-modal.component.html",
  styleUrls: ["./update-modal.component.less"],
  changeDetection: ChangeDetectionStrategy.OnPush
})
export class UpdateModalComponent {
  readonly updater = inject(UpdaterService);
  private readonly i18n = inject(I18nService);

  readonly state = this.updater.state;

  readonly modalTitle = computed(() => {
    const s = this.state();
    switch (s.status) {
      case "checking":
        return this.i18n.t("updater.modal.checkingTitle");
      case "upToDate":
        return this.i18n.t("updater.modal.upToDateTitle");
      case "ready":
        return this.i18n.t("updater.modal.readyTitle");
      case "downloading":
        return this.i18n.t("updater.modal.downloadingTitle");
      case "installing":
        return this.i18n.t("updater.modal.installingTitle");
      case "error":
        return this.i18n.t("updater.modal.errorTitle");
      default:
        return this.i18n.t("updater.modal.availableTitle");
    }
  });

  readonly modalSubtitle = computed(() => {
    const s = this.state();
    if (s.available) {
      return `v${s.currentVersion} → v${s.available.version}`;
    }
    return `v${s.currentVersion}`;
  });

  readonly formattedDate = computed(() => {
    const raw = this.state().available?.pubDate;
    if (!raw) return null;
    const date = new Date(raw);
    if (Number.isNaN(date.getTime())) {
      return raw.slice(0, 10);
    }
    return date.toLocaleDateString();
  });

  readonly showPrimaryAction = computed(() => {
    const s = this.state();
    return (
      s.status === "available" ||
      s.status === "ready" ||
      s.status === "error" ||
      s.status === "downloading" ||
      s.status === "installing"
    );
  });

  readonly primaryActionText = computed(() => {
    const s = this.state();
    if (s.status === "ready") {
      return this.i18n.t("updater.actions.installAndRestart");
    }
    if (s.status === "downloading") {
      return this.i18n.t("updater.actions.downloading");
    }
    if (s.status === "installing") {
      return this.i18n.t("updater.actions.installing");
    }
    if (s.status === "error") {
      return this.i18n.t("updater.actions.retry");
    }
    if (s.available && !s.available.canInAppInstall) {
      return this.i18n.t("updater.actions.downloadOnGithub");
    }
    return this.i18n.t("updater.actions.downloadAndInstall");
  });

  readonly secondaryActionText = computed(() => {
    const s = this.state();
    if (s.status === "available" || s.status === "ready") {
      return this.i18n.t("updater.actions.later");
    }
    return this.i18n.t("common.close");
  });

  onPrimaryAction(): void {
    const s = this.state();
    if (s.status === "error") {
      void this.updater.checkForUpdates(true);
      return;
    }
    if (!s.available) {
      void this.updater.checkForUpdates(true);
      return;
    }
    if (!s.available.canInAppInstall) {
      this.updater.openReleasePage();
      return;
    }
    void this.updater.installAndRestart();
  }

  onSkipVersion(): void {
    void this.updater.skipCurrentVersion();
  }

  onOpenGithub(): void {
    this.updater.openReleasePage();
  }

  onClose(): void {
    this.updater.closeModal();
  }
}
