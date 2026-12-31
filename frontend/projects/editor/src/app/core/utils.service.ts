import { Injectable } from "@angular/core";
import { invoke } from "@tauri-apps/api/core";

export type EventType = "RELOAD_FROM_DISK" | "SAVE_TO_DISK";

@Injectable({
  providedIn: "root"
})
export class UtilsService {
  filePath: string = "";

  async resolveFilePath(): Promise<string> {
    if (this.filePath) return this.filePath;
    try {
      this.filePath = await invoke<string>("get_editor_file_path");
      return this.filePath;
    } catch (err) {
      console.error("Failed to resolve editor file path via Tauri IPC:", err);
      const params = new URLSearchParams(window.location.search);
      const fromQuery = params.get("path");
      if (fromQuery) {
        this.filePath = fromQuery;
        return this.filePath;
      }
      throw new Error(
        `No file path found for editor window (${err instanceof Error ? err.message : String(err)})`,
        { cause: err }
      );
    }
  }
}
