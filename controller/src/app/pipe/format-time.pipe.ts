import { Pipe, PipeTransform, inject } from "@angular/core";
import dayjs from "dayjs";
import { I18nService } from "../core/i18n/i18n.service";

@Pipe({ name: "formatTime", pure: false })
export class FormatTimePipe implements PipeTransform {
  private readonly i18n = inject(I18nService);

  transform(time: number): string {
    return dayjs(time).locale(this.i18n.dayjsLocale()).format("HH:mm:ss");
  }
}
