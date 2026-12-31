import {
  ChangeDetectionStrategy,
  Component,
  ElementRef,
  HostListener,
  OnDestroy,
  OnInit,
  ViewChild,
  computed,
  effect,
  inject,
  signal
} from "@angular/core";
import { invoke } from "@tauri-apps/api/core";
import { listen, UnlistenFn } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { openUrl } from "@tauri-apps/plugin-opener";
import * as monaco from "monaco-editor/editor/editor.api";
import { AlertService } from "../core/alert.service";
import { I18nService } from "../core/i18n.service";
import { JsonAstService, OutlineItem } from "../core/json-ast.service";
import { SingboxIntelligenceService } from "../core/singbox-intelligence.service";
import { MigrationIssue, SingboxMigrationService } from "../core/singbox-migration.service";
import { SingboxSchemaService } from "../core/singbox-schema.service";
import { SINGBOX_SNIPPETS, SingboxSnippet } from "../core/singbox-snippets";
import { UtilsService } from "../core/utils.service";
import { SCROLLBAR_HIDE_DELAY_MS, UiTooltipDirective } from "@singland/shared";

interface EditorDiagnosticDto {
  severity: "error" | "warning" | string;
  source: "syntax" | "sing-box" | string;
  message: string;
  jsonPath?: string | null;
  line?: number | null;
  column?: number | null;
  migrationUrl?: string | null;
}

interface EditorValidationResultDto {
  valid: boolean;
  singboxVersion: string;
  diagnostics: EditorDiagnosticDto[];
  durationMs: number;
}

interface EditorFocusTarget {
  section: string;
  tag: string;
}

export type ProblemSource = "sing-box" | "syntax" | "migration" | "ref" | "schema";
export type ProblemFilter = "all" | "error" | "warning";

export interface EditorProblem {
  id: string;
  severity: "error" | "warning";
  source: ProblemSource;
  message: string;
  line: number;
  column: number;
  endLine: number;
  endColumn: number;
  jsonPath?: string;
  migrationUrl?: string;
  migrationIssue?: MigrationIssue;
}

const OWNER_SINGBOX_CHECK = "singbox-check";
const OWNER_TAG_REF = "singbox-ref";
const OWNER_MIGRATION = "singbox-migration";
const VALIDATION_DEBOUNCE_MS = 600;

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
  readonly schemaService = inject(SingboxSchemaService);
  private readonly astService = inject(JsonAstService);
  private readonly intelligenceService = inject(SingboxIntelligenceService);
  private readonly migrationService = inject(SingboxMigrationService);
  private readonly utilsService = inject(UtilsService);
  private readonly alertService = inject(AlertService);

  @ViewChild("editor", { read: ElementRef, static: true })
  editorElement!: ElementRef<HTMLElement>;

  editorInstance?: monaco.editor.IStandaloneCodeEditor;
  filePath = "";

  readonly snippets = SINGBOX_SNIPPETS;

  readonly fileName = signal("");
  readonly fileContentChanged = signal(false);
  readonly platform = signal(detectFallbackPlatform());
  readonly maximized = signal(false);

  // Panels & toolbar state
  readonly outlineOpen = signal(false);
  readonly problemsOpen = signal(false);
  readonly snippetsOpen = signal(false);
  readonly problemFilter = signal<ProblemFilter>("all");
  readonly collapsedOutlineIds = signal<Set<string>>(new Set());

  // Live intelligence & validation state
  readonly outlineItems = signal<OutlineItem[]>([]);
  readonly checking = signal(false);
  readonly formatting = signal(false);
  readonly singboxVersion = signal<string>("");
  readonly cursorLine = signal(1);
  readonly cursorColumn = signal(1);
  readonly editorScrolling = signal(false);

  private readonly checkProblems = signal<EditorProblem[]>([]);
  private readonly refProblems = signal<EditorProblem[]>([]);
  private readonly migrationProblems = signal<EditorProblem[]>([]);
  private readonly schemaProblems = signal<EditorProblem[]>([]);

  readonly allProblems = computed<EditorProblem[]>(() => {
    const merged = [
      ...this.checkProblems(),
      ...this.migrationProblems(),
      ...this.refProblems(),
      ...this.schemaProblems()
    ];
    return merged.sort((a, b) => {
      if (a.severity !== b.severity) return a.severity === "error" ? -1 : 1;
      if (a.line !== b.line) return a.line - b.line;
      return a.column - b.column;
    });
  });

  readonly filteredProblems = computed(() => {
    const filter = this.problemFilter();
    const list = this.allProblems();
    if (filter === "all") return list;
    return list.filter((p) => p.severity === filter);
  });

  readonly errorCount = computed(
    () => this.allProblems().filter((p) => p.severity === "error").length
  );
  readonly warningCount = computed(
    () => this.allProblems().filter((p) => p.severity === "warning").length
  );
  readonly fixableMigrationCount = computed(
    () => this.migrationProblems().filter((p) => Boolean(p.migrationIssue?.autoFixable)).length
  );

  readonly saveShortcutLabel = computed(() => {
    const shortcut = this.platform() === "darwin" ? "⌘S" : "Ctrl+S";
    return `${this.i18n.t("save")} (${shortcut})`;
  });

  readonly displayVersion = computed(
    () => this.singboxVersion() || this.schemaService.singboxVersion()
  );

  private isPromptingClose = false;
  private unlistenFns: UnlistenFn[] = [];
  private monacoDisposables: monaco.IDisposable[] = [];
  private validateTimer?: ReturnType<typeof setTimeout>;
  private scrollHideTimer?: ReturnType<typeof setTimeout>;
  private checkSequence = 0;

  constructor() {
    effect(() => {
      const locale = this.i18n.locale();
      this.schemaService.updateLocale(locale);
      if (this.editorInstance) {
        this.runLocalAnalysis();
      }
    });
  }

  async ngOnInit(): Promise<void> {
    void this.initPlatformAndWindow();
    void this.schemaService.init(this.i18n.locale());

    this.intelligenceService.registerProviders();
    this.migrationService.registerCodeActionProvider();

    this.filePath = await this.utilsService.resolveFilePath();
    this.fileName.set(getBaseName(this.filePath));

    const initialContent = await invoke<string>("read_text_file", { path: this.filePath });
    this.editorInitialized(initialContent);

    // Run local AST/reference/migration analysis and initial sing-box check immediately.
    this.runLocalAnalysis();
    void this.runSingboxCheck(false);

    // Apply initial focus target if the editor was opened for a specific node/outbound.
    try {
      const pendingFocus = await invoke<EditorFocusTarget | null>("take_editor_focus_target");
      if (pendingFocus) {
        this.focusTarget(pendingFocus);
      }
    } catch {
      // Ignore outside Tauri runtime or when unsupported
    }

    // Editor content changed
    const changeDisp = this.editorInstance!.onDidChangeModelContent(() => {
      this.fileContentChanged.set(true);
      this.runLocalAnalysis();
      this.scheduleSingboxCheck();
    });
    const cursorDisp = this.editorInstance!.onDidChangeCursorPosition((ev) => {
      this.cursorLine.set(ev.position.lineNumber);
      this.cursorColumn.set(ev.position.column);
    });
    const markerDisp = monaco.editor.onDidChangeMarkers((uris) => {
      const model = this.editorInstance?.getModel();
      if (!model) return;
      if (uris.some((u) => u.toString() === model.uri.toString())) {
        this.syncSchemaMarkers(model);
      }
    });
    this.monacoDisposables.push(changeDisp, cursorDisp, markerDisp);

    // Watch file changes via Rust backend
    await invoke<void>("watch_editor_file", { filePath: this.filePath });
    const unlistenFileChanged = await listen<string>("editor://file-changed", (event) => {
      if (this.fileName() !== getBaseName(event.payload)) return;
      if (!this.fileContentChanged()) {
        void this.reloadFileFromDisk(false, false);
      }
    });
    const unlistenFocusTarget = await listen<EditorFocusTarget>("editor://focus-target", (event) => {
      if (event.payload) {
        this.focusTarget(event.payload);
      }
    });

    // Intercept window close when there are unsaved changes
    const currentWindow = getCurrentWindow();
    const unlistenClose = await currentWindow.onCloseRequested(async (event) => {
      if (!this.fileContentChanged()) return;
      event.preventDefault();
      if (this.isPromptingClose) return;
      this.isPromptingClose = true;
      try {
        const result = await this.alertService.saveChanges(this.fileName());
        if (result === "save") {
          const saved = await this.saveFileToDisk();
          if (!saved) return;
        }
        if (result !== "cancel") {
          this.fileContentChanged.set(false);
          await currentWindow.destroy();
        }
      } finally {
        this.isPromptingClose = false;
      }
    });

    this.unlistenFns.push(unlistenFileChanged, unlistenFocusTarget, unlistenClose);
  }

  @HostListener("window:keydown", ["$event"])
  onKeydown(event: KeyboardEvent): void {
    if (this.alertService.activeDialog()) return;
    const key = event.key.toLowerCase();
    const mod = this.platform() === "darwin" ? event.metaKey : event.ctrlKey;
    if (mod && !event.shiftKey && !event.altKey && key === "s") {
      event.preventDefault();
      void this.saveFileToDisk();
      return;
    }
    if (mod && event.shiftKey && !event.altKey && key === "k") {
      event.preventDefault();
      void this.runSingboxCheck(true);
      return;
    }
    if (event.shiftKey && event.altKey && !mod && key === "f") {
      event.preventDefault();
      void this.formatDocument();
      return;
    }
    if (event.key === "Escape" && this.snippetsOpen()) {
      this.snippetsOpen.set(false);
      return;
    }
    if (event.key === "F12" || ((event.ctrlKey || event.metaKey) && event.shiftKey && key === "i")) {
      event.preventDefault();
      void invoke<void>("toggle_editor_devtools").catch(() => {});
    }
  }

  @HostListener("document:click", ["$event"])
  onDocumentClick(event: MouseEvent): void {
    if (!this.snippetsOpen()) return;
    const target = event.target as HTMLElement | null;
    if (!target?.closest(".snippet-menu-anchor")) {
      this.snippetsOpen.set(false);
    }
  }

  editorInitialized(initialContent: string): void {
    this.editorInstance = monaco.editor.create(this.editorElement.nativeElement, {
      value: initialContent,
      language: "json",
      theme: "vs-dark",
      fontFamily: `ui-monospace, "Cascadia Code", "SF Mono", Consolas, "Apple Color Emoji", "Twemoji", "Segoe UI Emoji", "Noto Color Emoji", monospace`,
      wordWrap: "off",
      automaticLayout: true,
      quickSuggestions: {
        other: true,
        comments: false,
        strings: true
      },
      suggestOnTriggerCharacters: true,
      lightbulb: {
        enabled: monaco.editor.ShowLightbulbIconMode.On
      },
      scrollbar: {
        useShadows: false,
        verticalHasArrows: false,
        horizontalHasArrows: false,
        vertical: "auto",
        horizontal: "auto",
        verticalScrollbarSize: 10,
        horizontalScrollbarSize: 10
      },
      minimap: {
        enabled: true
      }
    });
    this.editorInstance.addCommand(monaco.KeyMod.CtrlCmd | monaco.KeyCode.KeyS, () => {
      void this.saveFileToDisk();
    });
    this.editorInstance.addCommand(
      monaco.KeyMod.Shift | monaco.KeyMod.Alt | monaco.KeyCode.KeyF,
      () => {
        void this.formatDocument();
      }
    );

    const scrollDisp = this.editorInstance.onDidScrollChange((event) => {
      if (!event.scrollTopChanged && !event.scrollLeftChanged) return;
      this.revealEditorScrollbar();
    });
    this.monacoDisposables.push(scrollDisp);

    if (typeof document !== "undefined" && document.fonts) {
      const onFontLoaded = () => {
        if (this.editorInstance) {
          monaco.editor.remeasureFonts();
        }
      };
      document.fonts.addEventListener("loadingdone", onFontLoaded);
      void document.fonts.ready.then(onFontLoaded);
      this.unlistenFns.push(() => {
        document.fonts.removeEventListener("loadingdone", onFontLoaded);
      });
    }
  }

  private revealEditorScrollbar(): void {
    this.editorScrolling.set(true);
    if (this.scrollHideTimer) {
      clearTimeout(this.scrollHideTimer);
    }
    this.scrollHideTimer = setTimeout(() => {
      this.scrollHideTimer = undefined;
      this.editorScrolling.set(false);
    }, SCROLLBAR_HIDE_DELAY_MS);
  }

  toggleOutline(): void {
    this.outlineOpen.update((v) => !v);
    setTimeout(() => this.editorInstance?.layout(), 0);
  }

  toggleProblems(): void {
    this.problemsOpen.update((v) => !v);
    setTimeout(() => this.editorInstance?.layout(), 0);
  }

  toggleSnippetsMenu(): void {
    this.snippetsOpen.update((v) => !v);
  }

  setProblemFilter(filter: ProblemFilter): void {
    this.problemFilter.set(filter);
  }

  toggleOutlineSection(id: string, event: MouseEvent): void {
    event.stopPropagation();
    this.collapsedOutlineIds.update((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  }

  isOutlineCollapsed(id: string): boolean {
    return this.collapsedOutlineIds().has(id);
  }

  jumpToPosition(line: number, column = 1): void {
    if (!this.editorInstance) return;
    const pos = { lineNumber: Math.max(1, line), column: Math.max(1, column) };
    this.editorInstance.setPosition(pos);
    this.editorInstance.revealPositionInCenter(pos);
    this.editorInstance.focus();
  }

  focusTarget(target: EditorFocusTarget): void {
    const editor = this.editorInstance;
    const model = editor?.getModel();
    if (!editor || !model) return;
    const tag = String(target.tag ?? "").trim();
    if (!tag) return;

    const ast = this.astService.parse(model.getValue());
    const index = this.astService.extractTagIndex(ast, model);
    const section = (target.section ?? "").trim();

    let declared =
      index.byKind.outbound.find(
        (item) => item.tag === tag && (!section || item.section === section)
      ) ??
      index.byKindMap.outbound.get(tag) ??
      index.byKindMap.endpoint.get(tag);

    if (!declared) {
      return;
    }

    editor.setSelection(declared.range);
    editor.revealRangeInCenter(declared.range);
    editor.focus();
  }

  insertSnippet(snippet: SingboxSnippet): void {
    this.snippetsOpen.set(false);
    const editor = this.editorInstance;
    const model = editor?.getModel();
    if (!editor || !model) return;

    const selection = editor.getSelection();
    if (!selection) return;

    const lineText = model.getLineContent(selection.startLineNumber);
    const indentMatch = /^(\s*)/.exec(lineText);
    const baseIndent = indentMatch ? indentMatch[1] : "";
    const indentedBody = snippet.body
      .split("\n")
      .map((line, idx) => (idx === 0 ? line : `${baseIndent}${line}`))
      .join("\n");

    editor.pushUndoStop();
    editor.executeEdits("singbox-snippet", [
      {
        range: selection,
        text: indentedBody,
        forceMoveMarkers: true
      }
    ]);
    editor.pushUndoStop();
    editor.focus();
  }

  snippetLabel(snippet: SingboxSnippet): string {
    return snippet.label[this.i18n.locale()];
  }

  snippetHint(snippet: SingboxSnippet): string {
    return snippet.hint[this.i18n.locale()];
  }

  async formatDocument(): Promise<void> {
    const editor = this.editorInstance;
    const model = editor?.getModel();
    if (!editor || !model || this.formatting()) return;

    this.formatting.set(true);
    try {
      const current = model.getValue();
      const formatted = await invoke<string>("format_editor_config", { content: current });
      if (formatted !== current) {
        const pos = editor.getPosition();
        editor.pushUndoStop();
        editor.executeEdits("singbox-format", [
          {
            range: model.getFullModelRange(),
            text: formatted
          }
        ]);
        editor.pushUndoStop();
        if (pos) editor.setPosition(pos);
      }
      this.alertService.success(this.i18n.t("formatSuccess"));
    } catch {
      this.alertService.error(this.i18n.t("formatFailed"));
    } finally {
      this.formatting.set(false);
    }
  }

  applySingleMigrationFix(problem: EditorProblem): void {
    const issue = problem.migrationIssue;
    const editor = this.editorInstance;
    const model = editor?.getModel();
    if (!issue || !editor || !model) return;

    const fixed = this.migrationService.computeFixedText(model.getValue(), [issue]);
    if (!fixed) return;

    editor.pushUndoStop();
    editor.executeEdits("singbox-migration-fix", [
      {
        range: model.getFullModelRange(),
        text: fixed
      }
    ]);
    editor.pushUndoStop();
    this.alertService.success(this.i18n.t("fixesApplied"));
    void this.runSingboxCheck(false);
  }

  applyAllSafeMigrations(): void {
    const editor = this.editorInstance;
    const model = editor?.getModel();
    if (!editor || !model) return;

    const fixed = this.migrationService.applyAllSafeFixes(model.getValue());
    if (!fixed) return;

    editor.pushUndoStop();
    editor.executeEdits("singbox-migration-fix-all", [
      {
        range: model.getFullModelRange(),
        text: fixed
      }
    ]);
    editor.pushUndoStop();
    this.alertService.success(this.i18n.t("fixesApplied"));
    void this.runSingboxCheck(false);
  }

  openMigrationUrl(url: string, event: MouseEvent): void {
    event.stopPropagation();
    openUrl(url).catch(() => {
      window.open(url, "_blank", "noopener,noreferrer");
    });
  }

  async reloadFileFromDisk(force: boolean, notify: boolean): Promise<void> {
    if (!this.editorInstance) return;
    const fileContentOnDisk = await invoke<string>("read_text_file", { path: this.filePath });
    const fileContentOnEditor = this.editorInstance.getValue();
    if (!force && fileContentOnDisk === fileContentOnEditor) return;
    this.editorInstance.setValue(fileContentOnDisk);
    this.fileContentChanged.set(false);
    this.runLocalAnalysis();
    void this.runSingboxCheck(false);
    if (notify) this.alertService.info(this.i18n.t("fileReloaded"));
  }

  async saveFileToDisk(): Promise<boolean> {
    if (!this.editorInstance) return false;
    const fileContentOnDisk = await invoke<string>("read_text_file", { path: this.filePath });
    const fileContentOnEditor = this.editorInstance.getValue();
    if (fileContentOnDisk === fileContentOnEditor) {
      this.alertService.info(this.i18n.t("nothingChanged"));
      return true;
    }

    // Run fresh sing-box check before writing to disk so invalid active profiles don't silently crash hot reload.
    const checkResult = await this.runSingboxCheck(false);
    if (checkResult && !checkResult.valid) {
      const fatalErrors = checkResult.diagnostics.filter((d) => d.severity === "error");
      const firstMsg = fatalErrors[0]?.message ?? "Configuration validation failed";
      const decision = await this.alertService.confirmSaveWithErrors(
        Math.max(1, fatalErrors.length),
        firstMsg
      );
      if (decision === "fix") {
        // User chose "Cancel & Fix"
        this.problemsOpen.set(true);
        const firstProblem = this.checkProblems()[0];
        if (firstProblem) {
          this.jumpToPosition(firstProblem.line, firstProblem.column);
        }
        setTimeout(() => this.editorInstance?.layout(), 0);
        return false;
      }
      if (decision !== "saveAnyway") {
        // Escaped / backdrop dismiss / close button — abort save without modifying disk
        return false;
      }
    }

    await invoke<void>("write_text_file", { path: this.filePath, content: fileContentOnEditor });
    this.fileContentChanged.set(false);
    this.alertService.success(this.i18n.t("fileSaved"));
    return true;
  }

  async runSingboxCheck(interactive: boolean): Promise<EditorValidationResultDto | null> {
    const model = this.editorInstance?.getModel();
    if (!model) return null;

    if (this.validateTimer) {
      clearTimeout(this.validateTimer);
      this.validateTimer = undefined;
    }

    const seq = ++this.checkSequence;
    const content = model.getValue();
    this.checking.set(true);

    try {
      const res = await invoke<EditorValidationResultDto>("validate_editor_config", { content });
      if (seq !== this.checkSequence) return null;

      this.singboxVersion.set(res.singboxVersion);

      const ast = this.astService.parse(content);
      const markers: monaco.editor.IMarkerData[] = [];
      const problems: EditorProblem[] = [];

      res.diagnostics.forEach((diag, idx) => {
        const range = this.resolveDiagnosticRange(diag, ast, model);
        const severity: "error" | "warning" = diag.severity === "warning" ? "warning" : "error";
        markers.push({
          severity:
            severity === "warning"
              ? monaco.MarkerSeverity.Warning
              : monaco.MarkerSeverity.Error,
          message: diag.jsonPath ? `[${diag.jsonPath}] ${diag.message}` : diag.message,
          source: diag.source === "syntax" ? "JSON" : "sing-box check",
          startLineNumber: range.startLineNumber,
          startColumn: range.startColumn,
          endLineNumber: range.endLineNumber,
          endColumn: range.endColumn
        });
        problems.push({
          id: `check-${seq}-${idx}`,
          severity,
          source: diag.source === "syntax" ? "syntax" : "sing-box",
          message: diag.message,
          line: range.startLineNumber,
          column: range.startColumn,
          endLine: range.endLineNumber,
          endColumn: range.endColumn,
          jsonPath: diag.jsonPath ?? undefined,
          migrationUrl: diag.migrationUrl ?? undefined
        });
      });

      monaco.editor.setModelMarkers(model, OWNER_SINGBOX_CHECK, markers);
      this.checkProblems.set(problems);

      if (interactive) {
        if (res.valid) {
          this.alertService.success(this.i18n.t("checkPassed"));
        } else {
          this.problemsOpen.set(true);
          if (problems[0]) {
            this.jumpToPosition(problems[0].line, problems[0].column);
          }
          setTimeout(() => this.editorInstance?.layout(), 0);
        }
      }

      return res;
    } catch (err) {
      if (seq !== this.checkSequence) return null;
      if (interactive) {
        const msg = err instanceof Error ? err.message : String(err);
        this.alertService.error(msg);
      }
      return null;
    } finally {
      if (seq === this.checkSequence) {
        this.checking.set(false);
      }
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

  private destroyed = false;

  ngOnDestroy(): void {
    this.destroyed = true;
    if (this.validateTimer) {
      clearTimeout(this.validateTimer);
    }
    if (this.scrollHideTimer) {
      clearTimeout(this.scrollHideTimer);
    }
    for (const d of this.monacoDisposables) {
      d.dispose();
    }
    this.monacoDisposables = [];
    for (const unlisten of this.unlistenFns) {
      unlisten();
    }
    this.unlistenFns = [];
    this.migrationService.dispose();
    this.i18n.dispose();
    invoke<void>("unwatch_editor_file").catch(() => {
      // ignore on window teardown
    });
    this.editorInstance?.dispose();
  }

  private scheduleSingboxCheck(): void {
    if (this.validateTimer) {
      clearTimeout(this.validateTimer);
    }
    this.validateTimer = setTimeout(() => {
      void this.runSingboxCheck(false);
    }, VALIDATION_DEBOUNCE_MS);
  }

  private runLocalAnalysis(): void {
    const model = this.editorInstance?.getModel();
    if (!model) return;
    const text = model.getValue();
    const ast = this.astService.parse(text);

    if (ast) {
      this.outlineItems.set(this.astService.extractOutline(ast, model));
    }

    // Tag cross-reference diagnostics
    const refDiags = this.intelligenceService.analyzeTagReferences(ast, model);
    monaco.editor.setModelMarkers(
      model,
      OWNER_TAG_REF,
      refDiags.map((d) => ({
        severity: monaco.MarkerSeverity.Error,
        message: d.message,
        source: "sing-box ref",
        startLineNumber: d.range.startLineNumber,
        startColumn: d.range.startColumn,
        endLineNumber: d.range.endLineNumber,
        endColumn: d.range.endColumn
      }))
    );
    this.refProblems.set(
      refDiags.map((d, idx) => ({
        id: `ref-${idx}`,
        severity: "error",
        source: "ref",
        message: d.message,
        line: d.range.startLineNumber,
        column: d.range.startColumn,
        endLine: d.range.endLineNumber,
        endColumn: d.range.endColumn
      }))
    );

    // 1.11 -> 1.14 migration diagnostics
    const migrations = this.migrationService.analyze(ast, model);
    monaco.editor.setModelMarkers(
      model,
      OWNER_MIGRATION,
      migrations.map((m) => ({
        severity:
          m.severity === "warning"
            ? monaco.MarkerSeverity.Warning
            : monaco.MarkerSeverity.Error,
        message: m.message,
        source: "sing-box migration",
        startLineNumber: m.range.startLineNumber,
        startColumn: m.range.startColumn,
        endLineNumber: m.range.endLineNumber,
        endColumn: m.range.endColumn
      }))
    );
    this.migrationProblems.set(
      migrations.map((m) => ({
        id: m.id,
        severity: m.severity,
        source: "migration",
        message: m.message,
        line: m.range.startLineNumber,
        column: m.range.startColumn,
        endLine: m.range.endLineNumber,
        endColumn: m.range.endColumn,
        migrationUrl: m.migrationUrl,
        migrationIssue: m
      }))
    );
  }

  private syncSchemaMarkers(model: monaco.editor.ITextModel): void {
    const markers = monaco.editor.getModelMarkers({ resource: model.uri });
    const schemaOnly = markers.filter(
      (m) =>
        m.owner !== OWNER_SINGBOX_CHECK &&
        m.owner !== OWNER_TAG_REF &&
        m.owner !== OWNER_MIGRATION &&
        (m.severity === monaco.MarkerSeverity.Error ||
          m.severity === monaco.MarkerSeverity.Warning)
    );
    this.schemaProblems.set(
      schemaOnly.map((m, idx) => ({
        id: `schema-${idx}-${m.startLineNumber}-${m.startColumn}`,
        severity: m.severity === monaco.MarkerSeverity.Error ? "error" : "warning",
        source: "schema",
        message: m.message,
        line: m.startLineNumber,
        column: m.startColumn,
        endLine: m.endLineNumber,
        endColumn: m.endColumn
      }))
    );
  }

  private resolveDiagnosticRange(
    diag: EditorDiagnosticDto,
    ast: ReturnType<JsonAstService["parse"]>,
    model: monaco.editor.ITextModel
  ): monaco.IRange {
    if (diag.line && diag.line > 0) {
      const line = Math.min(diag.line, model.getLineCount());
      const maxCol = model.getLineMaxColumn(line);
      const col = Math.min(Math.max(1, diag.column ?? 1), maxCol);
      return {
        startLineNumber: line,
        startColumn: col,
        endLineNumber: line,
        endColumn: Math.min(maxCol, col + 12)
      };
    }
    if (diag.jsonPath) {
      const found = this.astService.findRangeByJsonPath(ast, model, diag.jsonPath);
      if (found) return found;
    }
    return {
      startLineNumber: 1,
      startColumn: 1,
      endLineNumber: 1,
      endColumn: model.getLineMaxColumn(1)
    };
  }

  private async initPlatformAndWindow(): Promise<void> {
    try {
      const cfg = await invoke<{ platform?: string; singboxVersionInPackage?: string }>(
        "get_app_config"
      );
      if (cfg?.platform) {
        this.platform.set(cfg.platform);
      }
      if (cfg?.singboxVersionInPackage) {
        this.singboxVersion.set(cfg.singboxVersionInPackage);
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
      if (this.destroyed) {
        unlistenResize();
        return;
      }
      this.unlistenFns.push(unlistenResize);
    } catch {
      // Ignore outside Tauri runtime
    }
  }
}
