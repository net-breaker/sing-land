import { Injectable } from "@angular/core";
import { isPermissionGranted, requestPermission, sendNotification } from "@tauri-apps/plugin-notification";

/**
 * system notification service
 */
@Injectable({
  providedIn: "root"
})
export class NotificationProvider {
  async notification(title: string, message: string): Promise<void> {
    try {
      let permissionGranted = await isPermissionGranted();
      if (!permissionGranted) {
        const permission = await requestPermission();
        permissionGranted = permission === "granted";
      }
      if (permissionGranted) {
        sendNotification({ title, body: message });
      }
    } catch {
      if (typeof Notification !== "undefined") {
        new Notification(title, {
          icon: "assets/logo.png",
          body: message
        });
      }
    }
  }
}
