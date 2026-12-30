import { Routes } from "@angular/router";
import { EditorComponent } from "./editor/editor.component";

export const routes: Routes = [
  { path: "", pathMatch: "full", redirectTo: "/editor" },
  { path: "editor", component: EditorComponent }
];
