import { Routes } from "@angular/router";
import { HomeComponent } from "./pages/home/home.component";

export const routes: Routes = [
  { path: "", pathMatch: "full", redirectTo: "/home" },
  { path: "home", component: HomeComponent },
  {
    path: "profiles",
    loadComponent: () =>
      import("./pages/profiles/profiles.component").then((m) => m.ProfilesComponent)
  },
  {
    path: "nodes",
    loadComponent: () => import("./pages/nodes/nodes.component").then((m) => m.NodesComponent)
  },
  {
    path: "rules",
    loadComponent: () => import("./pages/rules/rules.component").then((m) => m.RulesComponent)
  },
  {
    path: "connections",
    loadComponent: () =>
      import("./pages/connections/connections.component").then((m) => m.ConnectionsComponent)
  },
  {
    path: "logs",
    loadComponent: () => import("./pages/logs/logs.component").then((m) => m.LogsComponent)
  },
  {
    path: "dns",
    loadComponent: () => import("./pages/dns/dns.component").then((m) => m.DnsComponent)
  },
  {
    path: "endpoints",
    loadComponent: () =>
      import("./pages/endpoints/endpoints.component").then((m) => m.EndpointsComponent)
  },
  {
    path: "setting",
    loadComponent: () =>
      import("./pages/setting/setting.component").then((m) => m.SettingComponent)
  }
];
