import { registerLocaleData } from "@angular/common";
import { provideHttpClient } from "@angular/common/http";
import en from "@angular/common/locales/en";
import { ApplicationConfig, inject, provideAppInitializer, provideZonelessChangeDetection } from "@angular/core";
import { provideRouter, withHashLocation } from "@angular/router";
import {
  ClearOutline,
  DashboardOutline,
  FormOutline,
  GroupOutline,
  HistoryOutline,
  InfoCircleOutline,
  MenuFoldOutline,
  MenuUnfoldOutline,
  PlusOutline
} from "@ant-design/icons-angular/icons";
import { en_US, provideNzI18n } from "ng-zorro-antd/i18n";
import { provideNzIcons } from "ng-zorro-antd/icon";
import { routes } from "./app.routes";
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

registerLocaleData(en);

const icons = [
  MenuFoldOutline,
  MenuUnfoldOutline,
  DashboardOutline,
  FormOutline,
  GroupOutline,
  HistoryOutline,
  InfoCircleOutline,
  ClearOutline,
  PlusOutline
];

export const appConfig: ApplicationConfig = {
  providers: [
    provideZonelessChangeDetection(),
    provideRouter(routes, withHashLocation()),
    provideHttpClient(),
    provideNzI18n(en_US),
    provideNzIcons(icons),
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
      useFactory: (notificationProvider: NotificationProvider) => new SingboxInfrastructureImpl(notificationProvider),
      deps: [NotificationProvider]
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
      const singboxInfrastructure = inject(SingboxInfrastructure);
      const profilesService = inject(ProfilesService);
      const logMonitorService = inject(LogMonitorService);

      await configInfrastructure.init();
      await settingInfrastructure.init();
      await singboxInfrastructure.init();
      await profilesService.init();
      logMonitorService.init();
      getLogger("APP_INITIALIZER").mark("OS information:", configInfrastructure.platform, configInfrastructure.arch);
    })
  ]
};
