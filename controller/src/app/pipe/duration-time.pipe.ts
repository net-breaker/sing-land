import { Pipe, PipeTransform, inject } from "@angular/core";
import { I18nService } from "../core/i18n/i18n.service";

@Pipe({ name: "durationTime", pure: false })
export class DurationTimePipe implements PipeTransform {
  private readonly i18n = inject(I18nService);

  transform(timespan: number): string {
    const now = new Date().getTime();
    const durationMillisecond = now - timespan;
    const durationMinutes = Math.floor(durationMillisecond / 1000 / 60);

    if (durationMinutes < 1) {
      return this.i18n.t("duration.justNow");
    } else if (durationMinutes < 60) {
      return durationMinutes === 1
        ? this.i18n.t("duration.minuteOne")
        : this.i18n.t("duration.minuteOther", { count: durationMinutes });
    } else if (durationMinutes < 60 * 24) {
      const durationHours = Math.floor(durationMinutes / 60);
      return durationHours === 1
        ? this.i18n.t("duration.hourOne")
        : this.i18n.t("duration.hourOther", { count: durationHours });
    } else if (durationMinutes < 60 * 24 * 30) {
      const durationDays = Math.floor(durationMinutes / 60 / 24);
      return durationDays === 1
        ? this.i18n.t("duration.dayOne")
        : this.i18n.t("duration.dayOther", { count: durationDays });
    } else if (durationMinutes < 60 * 24 * 30 * 12) {
      const durationMonths = Math.floor(durationMinutes / 60 / 24 / 30);
      return durationMonths === 1
        ? this.i18n.t("duration.monthOne")
        : this.i18n.t("duration.monthOther", { count: durationMonths });
    }

    // more than one year
    return this.i18n.t("duration.longAgo");
  }
}
