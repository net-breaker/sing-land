import { ApplicationConfig, inject, provideAppInitializer, provideZonelessChangeDetection } from "@angular/core";
import { provideRouter, withHashLocation } from "@angular/router";
import { AutoHideScrollbarService } from "@singland/shared";
import { routes } from "./app.routes";
import { I18nService } from "./core/i18n.service";

export const appConfig: ApplicationConfig = {
  providers: [
    provideZonelessChangeDetection(),
    provideRouter(routes, withHashLocation()),
    provideAppInitializer(() => {
      inject(AutoHideScrollbarService).init();
      return inject(I18nService).init();
    })
  ]
};
