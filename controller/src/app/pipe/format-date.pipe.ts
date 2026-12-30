import { Pipe, PipeTransform, inject } from "@angular/core";
import dayjs from "dayjs";
import { I18nService } from "../core/i18n/i18n.service";

@Pipe({ name: "formatDate", pure: false })
export class FormatDatePipe implements PipeTransform {
  private readonly i18n = inject(I18nService);

  transform(time: number): string {
    return dayjs(time).locale(this.i18n.dayjsLocale()).format("YYYY-MM-DD HH:mm:ss");
  }
}
