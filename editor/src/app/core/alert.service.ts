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

  confirmSaveWithErrors(errorCount: number, firstMessage: string): Promise<SweetAlertResult> {
    const escaped = firstMessage
      .replace(/&/g, "&amp;")
      .replace(/</g, "&lt;")
      .replace(/>/g, "&gt;");
    return Swal.fire({
      icon: "warning",
      title: `${this.i18n.t("saveGuardTitle")} (${errorCount})`,
      html: `<p style="margin:0 0 10px;font-size:13px;opacity:.85;">${this.i18n.t(
        "saveGuardText"
      )}</p><pre style="margin:0;padding:8px 10px;border-radius:8px;background:rgba(0,0,0,.35);text-align:left;font-size:12px;white-space:pre-wrap;word-break:break-word;max-height:110px;overflow:auto;">${escaped}</pre>`,
      width: "40em",
      showCancelButton: true,
      confirmButtonText: this.i18n.t("cancelAndFix"),
      cancelButtonText: this.i18n.t("saveAnyway"),
      reverseButtons: true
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

  error(title: string): void {
    this.swal.fire({
      icon: "error",
      title
    });
  }
}
