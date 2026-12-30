import { ChangeDetectionStrategy, Component, computed, inject, input, output, signal } from "@angular/core";
import { toSignal } from "@angular/core/rxjs-interop";
import { firstValueFrom, timer } from "rxjs";
import { I18nService } from "src/app/core/i18n/i18n.service";
import { TranslatePipe } from "src/app/core/i18n/translate.pipe";
import { NotificationProvider } from "src/app/core/provider/notification.provider";
import { Profile, ProfilesService } from "src/app/core/service/profiles.service";
import { DurationTimePipe } from "src/app/pipe/duration-time.pipe";
import { UiIconComponent } from "src/app/shared/ui/ui-icon.component";
import { UiTooltipDirective } from "src/app/shared/ui/ui-tooltip.directive";

@Component({
  selector: "app-profiles-item",
  imports: [DurationTimePipe, UiIconComponent, UiTooltipDirective, TranslatePipe],
  templateUrl: "./profiles-item.component.html",
  styleUrls: ["./profiles-item.component.less"],
  changeDetection: ChangeDetectionStrategy.OnPush
})
export class ProfilesItemComponent {
  private readonly profilesService = inject(ProfilesService);
  private readonly notificationProvider = inject(NotificationProvider);
  private readonly i18n = inject(I18nService);

  readonly profile = input<Profile>();
  readonly openMenu = output<MouseEvent>();

  private readonly selectedProfile = toSignal(this.profilesService.profileSelectedChanged$);
  private readonly selecting = signal(false);

  readonly selected = computed<boolean>(() => {
    const selected = this.selectedProfile();
    const current = this.profile();
    return selected !== undefined && current !== undefined && selected.id === current.id;
  });

  readonly loadding = computed<boolean>(() => this.selecting());

  readonly timestamp = computed<number>(() => {
    const current = this.profile();
    if (!current) return 0;
    return current.updateTimestamp ? current.updateTimestamp : current.createTimestamp;
  });

  onMenuTrigger(event: MouseEvent): void {
    event.stopPropagation();
    this.openMenu.emit(event);
  }

  async selectProfile(): Promise<void> {
    const current = this.profile();
    if (!current || this.selected() || this.loadding()) return;
    try {
      this.selecting.set(true);
      // for ui animation
      await firstValueFrom(timer(1000));
      await this.profilesService.selectProfile(current.id);
    } catch (e: any) {
      this.notificationProvider.notification(this.i18n.t("profiles.notify.changeFailed"), e?.message ?? String(e));
    } finally {
      this.selecting.set(false);
    }
  }
}
