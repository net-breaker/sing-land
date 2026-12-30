import { Routes } from "@angular/router";
import { ConnectionsComponent } from "./pages/connections/connections.component";
import { EndpointsComponent } from "./pages/endpoints/endpoints.component";
import { HomeComponent } from "./pages/home/home.component";
import { LogsComponent } from "./pages/logs/logs.component";
import { NodesComponent } from "./pages/nodes/nodes.component";
import { RulesComponent } from "./pages/rules/rules.component";
import { SettingComponent } from "./pages/setting/setting.component";

export const routes: Routes = [
  { path: "", pathMatch: "full", redirectTo: "/home" },
  { path: "home", component: HomeComponent },
  { path: "nodes", component: NodesComponent },
  { path: "rules", component: RulesComponent },
  { path: "connections", component: ConnectionsComponent },
  { path: "logs", component: LogsComponent },
  { path: "endpoints", component: EndpointsComponent },
  { path: "setting", component: SettingComponent }
];
