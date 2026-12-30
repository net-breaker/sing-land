import { ChangeDetectionStrategy, Component, ElementRef, HostListener, OnDestroy, OnInit, ViewChild, computed, inject, signal } from "@angular/core";
import { invoke } from "@tauri-apps/api/core";
import { listen, UnlistenFn } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import * as monaco from "monaco-editor/editor/editor.api";
import { SweetAlertResult } from "sweetalert2";
import { AlertService } from "../core/alert.service";
import { I18nService } from "../core/i18n.service";
import { UtilsService } from "../core/utils.service";
import { UiTooltipDirective } from "../shared/ui/ui-tooltip.directive";

function getBaseName(filePath: string): string {
  const normalized = filePath.replace(/\\/g, "/");
  const idx = normalized.lastIndexOf("/");
  return idx >= 0 ? normalized.slice(idx + 1) : normalized;
}

function detectFallbackPlatform(): string {
  if (typeof navigator !== "undefined" && /mac/i.test(navigator.userAgent)) {
    return "darwin";
  }
  return "win32";
}

@Component({
  selector: "app-editor",
  imports: [UiTooltipDirective],
  templateUrl: "./editor.component.html",
  styleUrls: ["./editor.component.less"],
  changeDetection: ChangeDetectionStrategy.OnPush
})
export class EditorComponent implements OnInit, OnDestroy {
  readonly i18n = inject(I18nService);
  private readonly utilsService = inject(UtilsService);
  private readonly alertService = inject(AlertService);

  @ViewChild("editor", { read: ElementRef, static: true })
  editorElement!: ElementRef<HTMLElement>;
  editorInstance?: monaco.editor.IStandaloneCodeEditor;
  filePath = "";

  readonly fileName = signal("");
  readonly fileContentChanged = signal(false);
  readonly platform = signal(detectFallbackPlatform());
  readonly maximized = signal(false);

  readonly saveShortcutLabel = computed(() => {
    const shortcut = this.platform() === "darwin" ? "⌘S" : "Ctrl+S";
    return `${this.i18n.t("save")} (${shortcut})`;
  });

  private isPromptingClose = false;
  private unlistenFns: UnlistenFn[] = [];

  async ngOnInit(): Promise<void> {
    void this.initPlatformAndWindow();

    this.filePath = await this.utilsService.resolveFilePath();
    this.fileName.set(getBaseName(this.filePath));

    const initialContent = await invoke<string>("read_text_file", { path: this.filePath });
    this.editorInitialized(initialContent);

    // editor content changed
    this.editorInstance!.onDidChangeModelContent(() => {
      this.fileContentChanged.set(true);
    });

    // watch file changes via Rust backend
    await invoke<void>("watch_editor_file", { filePath: this.filePath });
    const unlistenFileChanged = await listen<string>("editor://file-changed", (event) => {
      if (this.fileName() !== getBaseName(event.payload)) return;
      if (!this.fileContentChanged()) {
        void this.reloadFileFromDisk(false, false);
      }
    });

    // intercept window close when there are unsaved changes
    const currentWindow = getCurrentWindow();
    const unlistenClose = await currentWindow.onCloseRequested(async (event) => {
      if (!this.fileContentChanged()) return;
      event.preventDefault();
      if (this.isPromptingClose) return;
      this.isPromptingClose = true;
      try {
        const result: SweetAlertResult = await this.alertService.saveChanges();
        if (result.isConfirmed) {
          await this.saveFileToDisk();
        }
        if (!result.isDismissed) {
          this.fileContentChanged.set(false);
          await currentWindow.destroy();
        }
      } finally {
        this.isPromptingClose = false;
      }
    });

    this.unlistenFns.push(unlistenFileChanged, unlistenClose);
  }

  @HostListener("window:keydown", ["$event"])
  onKeydown(event: KeyboardEvent): void {
    const key = event.key.toLowerCase();
    const mod = this.platform() === "darwin" ? event.metaKey : event.ctrlKey;
    if (mod && !event.shiftKey && !event.altKey && key === "s") {
      event.preventDefault();
      void this.saveFileToDisk();
      return;
    }
    if (event.key === "F12" || ((event.ctrlKey || event.metaKey) && event.shiftKey && key === "i")) {
      event.preventDefault();
      void invoke<void>("toggle_editor_devtools").catch(() => {});
    }
  }

  editorInitialized(initialContent: string): void {
    this.editorInstance = monaco.editor.create(this.editorElement.nativeElement, {
      value: initialContent,
      language: "json",
      theme: "vs-dark",
      wordWrap: "off",
      automaticLayout: true,
      scrollbar: {
        useShadows: false,
        verticalHasArrows: true,
        horizontalHasArrows: true,
        vertical: "visible",
        horizontal: "visible",
        verticalScrollbarSize: 17,
        horizontalScrollbarSize: 17,
        arrowSize: 30
      },
      minimap: {
        enabled: true
      }
    });
    this.editorInstance.addCommand(monaco.KeyMod.CtrlCmd | monaco.KeyCode.KeyS, () => {
      void this.saveFileToDisk();
    });
  }

  async reloadFileFromDisk(force: boolean, notify: boolean): Promise<void> {
    if (!this.editorInstance) return;
    const fileContentOnDisk = await invoke<string>("read_text_file", { path: this.filePath });
    const fileContentOnEditor = this.editorInstance.getValue();
    if (!force && fileContentOnDisk === fileContentOnEditor) return;
    this.editorInstance.setValue(fileContentOnDisk);
    this.fileContentChanged.set(false);
    if (notify) this.alertService.info(this.i18n.t("fileReloaded"));
  }

  async saveFileToDisk(): Promise<void> {
    if (!this.editorInstance) return;
    const fileContentOnDisk = await invoke<string>("read_text_file", { path: this.filePath });
    const fileContentOnEditor = this.editorInstance.getValue();
    if (fileContentOnDisk === fileContentOnEditor) {
      this.alertService.info(this.i18n.t("nothingChanged"));
    } else {
      await invoke<void>("write_text_file", { path: this.filePath, content: fileContentOnEditor });
      this.fileContentChanged.set(false);
      this.alertService.success(this.i18n.t("fileSaved"));
    }
  }

  async minimizeWindow(): Promise<void> {
    try {
      await getCurrentWindow().minimize();
    } catch {
      // Ignore outside Tauri runtime
    }
  }

  async toggleMaximizeWindow(): Promise<void> {
    try {
      const win = getCurrentWindow();
      await win.toggleMaximize();
      this.maximized.set(await win.isMaximized());
    } catch {
      // Ignore outside Tauri runtime
    }
  }

  async closeWindow(): Promise<void> {
    try {
      await getCurrentWindow().close();
    } catch {
      // Ignore outside Tauri runtime
    }
  }

  ngOnDestroy(): void {
    for (const unlisten of this.unlistenFns) {
      unlisten();
    }
    this.unlistenFns = [];
    invoke<void>("unwatch_editor_file").catch(() => {
      // ignore on window teardown
    });
    this.editorInstance?.dispose();
  }

  private async initPlatformAndWindow(): Promise<void> {
    try {
      const cfg = await invoke<{ platform?: string }>("get_app_config");
      if (cfg?.platform) {
        this.platform.set(cfg.platform);
      }
    } catch {
      // Ignore outside Tauri runtime
    }

    try {
      const win = getCurrentWindow();
      this.maximized.set(await win.isMaximized());
      const unlistenResize = await win.onResized(async () => {
        try {
          this.maximized.set(await win.isMaximized());
        } catch {
          // Ignore resize query errors during teardown
        }
      });
      this.unlistenFns.push(unlistenResize);
    } catch {
      // Ignore outside Tauri runtime
    }
  }
}
