import { registerLocaleData } from "@angular/common";
import { HttpClientModule } from "@angular/common/http";
import en from "@angular/common/locales/en";
import { APP_INITIALIZER, NgModule } from "@angular/core";
import { FormsModule } from "@angular/forms";
import { BrowserModule } from "@angular/platform-browser";
import { BrowserAnimationsModule } from "@angular/platform-browser/animations";
import { NZ_I18N, en_US } from "ng-zorro-antd/i18n";
import { NzLayoutModule } from "ng-zorro-antd/layout";
import { NzMenuModule } from "ng-zorro-antd/menu";
import { AppRoutingModule } from "./app-routing.module";
import { AppComponent } from "./app.component";
import { ConfigInfrastructure } from "./core/infrastructure/config.infrastructure";
import { InfrastructureModule } from "./core/infrastructure/infrastructure.module";
import { getLogger } from "./core/infrastructure/logger.infrastructure";
import { SettingInfrastructure } from "./core/infrastructure/setting.infrastructure";
import { SingboxInfrastructure } from "./core/infrastructure/singbox.infrastructure";
import { ManagerModule } from "./core/manager/manager.module";
import { LogMonitorService } from "./core/service/monitor-log.service";
import { ProfilesService } from "./core/service/profiles.service";
import { IconsProviderModule } from "./icons-provider.module";
import { LogsModule } from "./pages/logs/logs.module";
import { ProfilesModule } from "./pages/profiles/profiles.module";
import { PipeModule } from "./pipe/pipe.module";

registerLocaleData(en);

@NgModule({
  declarations: [AppComponent],
  imports: [
    BrowserModule,
    AppRoutingModule,
    FormsModule,
    HttpClientModule,
    BrowserAnimationsModule,
    IconsProviderModule,
    NzLayoutModule,
    NzMenuModule,
    ProfilesModule,
    LogsModule,
    PipeModule,
    InfrastructureModule,
    ManagerModule
  ],
  providers: [
    {
      provide: NZ_I18N,
      useValue: en_US
    },
    {
      provide: APP_INITIALIZER,
      useFactory: initializeApp,
      deps: [ConfigInfrastructure, SettingInfrastructure, SingboxInfrastructure, ProfilesService, LogMonitorService],
      multi: true
    }
  ],
  bootstrap: [AppComponent]
})
export class AppModule {}

export function initializeApp(
  configInfrastructure: ConfigInfrastructure,
  settingInfrastructure: SettingInfrastructure,
  singboxInfrastructure: SingboxInfrastructure,
  profilesService: ProfilesService,
  logMonitorService: LogMonitorService
) {
  return async (): Promise<void> => {
    await configInfrastructure.init();
    await settingInfrastructure.init();
    await singboxInfrastructure.init();
    await profilesService.init();
    logMonitorService.init();
    getLogger("APP_INITIALIZER").mark("OS information:", configInfrastructure.platform, configInfrastructure.arch);
  };
}
