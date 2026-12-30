import { Injectable, inject } from "@angular/core";
import { SweetAlertOptions, SweetAlertResult } from "sweetalert2";
import Swal from "sweetalert2/dist/sweetalert2.js";
import { I18nService } from "./i18n.service";
export type EventType = "RELOAD_FROM_DISK" | "SAVE_TO_DISK";

@Injectable({
  providedIn: "root"
})
export class AlertService {
  private readonly i18n = inject(I18nService);

  private swal = Swal.mixin({
    toast: true,
    position: "bottom-end",
    showConfirmButton: false,
    timer: 3000,
    timerProgressBar: true,
    didOpen: (toast) => {
      toast.addEventListener("mouseenter", Swal.stopTimer);
      toast.addEventListener("mouseleave", Swal.resumeTimer);
    }
  } as SweetAlertOptions);

  saveChanges(): Promise<SweetAlertResult> {
    return Swal.fire({
      title: this.i18n.t("saveChangesTitle"),
      width: "36em",
      allowOutsideClick: false,
      showDenyButton: true,
      showCancelButton: true,
      confirmButtonText: this.i18n.t("save"),
      denyButtonText: this.i18n.t("dontSave"),
      cancelButtonText: this.i18n.t("cancel")
    });
  }

  success(title: string): void {
    this.swal.fire({
      icon: "success",
      title
    });
  }

  info(title: string): void {
    this.swal.fire({
      icon: "info",
      title
    });
  }
}
