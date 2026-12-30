import { CommonModule } from "@angular/common";
import { NgModule, NgZone } from "@angular/core";
import { NotificationProvider } from "../provider/notification.provider";
import { ConfigInfrastructure } from "./config.infrastructure";
import { ConfigInfrastructureImpl } from "./impl/config.infrastructure.impl";
import { LoggerInfrastructureImpl } from "./impl/logger.infrastructure.impl";
import { SettingInfrastructureImpl } from "./impl/setting.infrastructure.impl";
import { SingboxInfrastructureImpl } from "./impl/singbox.infrastructure.impl";
import { LoggerInfrastructure } from "./logger.infrastructure";
import { SettingInfrastructure } from "./setting.infrastructure";
import { SingboxInfrastructure } from "./singbox.infrastructure";

@NgModule({
  declarations: [],
  imports: [CommonModule],
  providers: [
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
      useFactory: (notificationProvider: NotificationProvider, ngZone: NgZone) =>
        new SingboxInfrastructureImpl(notificationProvider, ngZone),
      deps: [NotificationProvider, NgZone]
    }
  ]
})
export class InfrastructureModule {}
