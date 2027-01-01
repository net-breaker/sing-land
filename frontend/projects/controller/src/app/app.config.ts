import { provideHttpClient } from "@angular/common/http";
import { ApplicationConfig, inject, provideAppInitializer, provideZonelessChangeDetection } from "@angular/core";
import { provideRouter, withHashLocation } from "@angular/router";
import { AutoHideScrollbarService } from "@singland/shared";
import { routes } from "./app.routes";
import { I18nService } from "./core/i18n/i18n.service";
import { ConfigInfrastructure } from "./core/infrastructure/config.infrastructure";
import { ConfigInfrastructureImpl } from "./core/infrastructure/impl/config.infrastructure.impl";
import { LoggerInfrastructureImpl } from "./core/infrastructure/impl/logger.infrastructure.impl";
import { SettingInfrastructureImpl } from "./core/infrastructure/impl/setting.infrastructure.impl";
import { SingboxInfrastructureImpl } from "./core/infrastructure/impl/singbox.infrastructure.impl";
import { getLogger, LoggerInfrastructure } from "./core/infrastructure/logger.infrastructure";
import { SettingInfrastructure } from "./core/infrastructure/setting.infrastructure";
import { SingboxInfrastructure } from "./core/infrastructure/singbox.infrastructure";
import { ConfigManager } from "./core/manager/config.manager";
import { SettingManager } from "./core/manager/setting.manager";
import { SingboxManager } from "./core/manager/singbox.manager";
import { NotificationProvider } from "./core/provider/notification.provider";
import { LogMonitorService } from "./core/service/monitor-log.service";
import { ProfilesService } from "./core/service/profiles.service";
import { ThemeService } from "./core/service/theme.service";

export const appConfig: ApplicationConfig = {
  providers: [
    provideZonelessChangeDetection(),
    provideRouter(routes, withHashLocation()),
    provideHttpClient(),
    {
      provide: ConfigInfrastructure,
      useFactory: () => new ConfigInfrastructureImpl()
    },
    {
      provide: SettingInfrastructure,
      useFactory: () => new SettingInfrastructureImpl()
    },
    {
      provide: LoggerInfrastructure,
      useFactory: () => new LoggerInfrastructureImpl()
    },
    {
      provide: SingboxInfrastructure,
      useFactory: (notificationProvider: NotificationProvider, i18n: I18nService) =>
        new SingboxInfrastructureImpl(notificationProvider, i18n),
      deps: [NotificationProvider, I18nService]
    },
    {
      provide: SingboxManager,
      useFactory: (singboxInfrastructure: SingboxInfrastructure) => new SingboxManager(singboxInfrastructure),
      deps: [SingboxInfrastructure]
    },
    {
      provide: ConfigManager,
      useFactory: (configInfrastructure: ConfigInfrastructure) => new ConfigManager(configInfrastructure),
      deps: [ConfigInfrastructure]
    },
    {
      provide: SettingManager,
      useFactory: (settingInfrastructure: SettingInfrastructure) => new SettingManager(settingInfrastructure),
      deps: [SettingInfrastructure]
    },
    provideAppInitializer(async () => {
      const configInfrastructure = inject(ConfigInfrastructure);
      const settingInfrastructure = inject(SettingInfrastructure);
      const themeService = inject(ThemeService);
      const i18nService = inject(I18nService);
      const singboxInfrastructure = inject(SingboxInfrastructure);
      const profilesService = inject(ProfilesService);
      const logMonitorService = inject(LogMonitorService);
      const autoHideScrollbarService = inject(AutoHideScrollbarService);

      autoHideScrollbarService.init();
      await Promise.all([
        configInfrastructure.init(),
        settingInfrastructure.init(),
        singboxInfrastructure.init()
      ]);
      themeService.init();
      logMonitorService.init();
      await Promise.all([i18nService.init(), profilesService.init()]);
      getLogger("APP_INITIALIZER").mark("OS information:", configInfrastructure.platform, configInfrastructure.arch);
    })
  ]
};
