import { ChangeDetectionStrategy, Component, ElementRef, OnDestroy, OnInit, ViewChild } from "@angular/core";
import { invoke } from "@tauri-apps/api/core";
import { listen, UnlistenFn } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import * as monaco from "monaco-editor/editor/editor.api";
import { SweetAlertResult } from "sweetalert2";
import { AlertService } from "../core/alert.service";
import { I18nService } from "../core/i18n.service";
import { UtilsService } from "../core/utils.service";

function getBaseName(filePath: string): string {
  const normalized = filePath.replace(/\\/g, "/");
  const idx = normalized.lastIndexOf("/");
  return idx >= 0 ? normalized.slice(idx + 1) : normalized;
}

@Component({
  selector: "app-editor",
  templateUrl: "./editor.component.html",
  styleUrls: ["./editor.component.less"],
  changeDetection: ChangeDetectionStrategy.OnPush
})
export class EditorComponent implements OnInit, OnDestroy {
  @ViewChild("editor", { read: ElementRef, static: true })
  editorElement!: ElementRef<HTMLElement>;
  editorInstance?: monaco.editor.IStandaloneCodeEditor;
  filePath: string = "";
  fileName: string = "";
  fileContentChanged = false;
  private isPromptingClose = false;
  private unlistenFns: UnlistenFn[] = [];

  constructor(
    private utilsService: UtilsService,
    private alertService: AlertService,
    private i18n: I18nService
  ) {}

  async ngOnInit(): Promise<void> {
    this.filePath = await this.utilsService.resolveFilePath();
    this.fileName = getBaseName(this.filePath);

    const initialContent = await invoke<string>("read_text_file", { path: this.filePath });
    this.editorInitialized(initialContent);

    // editor content changed
    this.editorInstance!.onDidChangeModelContent(() => {
      this.fileContentChanged = true;
    });

    // watch file changes via Rust backend
    await invoke<void>("watch_editor_file", { filePath: this.filePath });
    const unlistenFileChanged = await listen<string>("editor://file-changed", (event) => {
      if (this.fileName !== getBaseName(event.payload)) return;
      if (!this.fileContentChanged) {
        this.reloadFileFromDisk(false, false);
      }
    });

    // observe native menu events
    const unlistenMenu = await listen<string>("editor://menu", (event) => {
      switch (event.payload) {
        case "save":
          this.saveFileToDisk();
          break;
        case "reload":
          this.reloadFileFromDisk(true, true);
          break;
      }
    });

    // intercept window close when there are unsaved changes
    const currentWindow = getCurrentWindow();
    const unlistenClose = await currentWindow.onCloseRequested(async (event) => {
      if (!this.fileContentChanged) return;
      event.preventDefault();
      if (this.isPromptingClose) return;
      this.isPromptingClose = true;
      try {
        const result: SweetAlertResult = await this.alertService.saveChanges();
        if (result.isConfirmed) {
          await this.saveFileToDisk();
        }
        if (!result.isDismissed) {
          this.fileContentChanged = false;
          await currentWindow.destroy();
        }
      } finally {
        this.isPromptingClose = false;
      }
    });

    this.unlistenFns.push(unlistenFileChanged, unlistenMenu, unlistenClose);
  }

  editorInitialized(initialContent: string) {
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
      this.saveFileToDisk();
    });
  }

  async reloadFileFromDisk(force: boolean, notify: boolean): Promise<void> {
    if (!this.editorInstance) return;
    const fileContentOnDisk = await invoke<string>("read_text_file", { path: this.filePath });
    const fileContentOnEditor = this.editorInstance.getValue();
    if (!force && fileContentOnDisk === fileContentOnEditor) return;
    this.editorInstance.setValue(fileContentOnDisk);
    this.fileContentChanged = false;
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
      this.fileContentChanged = false;
      this.alertService.success(this.i18n.t("fileSaved"));
    }
  }

  ngOnDestroy() {
    for (const unlisten of this.unlistenFns) {
      unlisten();
    }
    this.unlistenFns = [];
    invoke<void>("unwatch_editor_file").catch(() => {
      // ignore on window teardown
    });
    this.editorInstance?.dispose();
  }
}
