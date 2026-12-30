import { Injectable, OnDestroy, inject, signal } from "@angular/core";
import { I18nService } from "./i18n.service";

export type SaveChangesResult = "save" | "discard" | "cancel";
export type SaveWithErrorsResult = "fix" | "saveAnyway" | "dismiss";
export type ToastTone = "success" | "info" | "warning" | "error";
export type DialogTone = "info" | "warning" | "danger";
export type DialogButtonVariant = "default" | "primary" | "danger" | "danger-soft";

export interface DialogAction<T extends string = string> {
  id: T;
  label: string;
  variant: DialogButtonVariant;
  align?: "start" | "end";
  autoFocus?: boolean;
}

export interface AlertDialogState {
  id: number;
  title: string;
  subtitle?: string;
  message?: string;
  codeBlock?: string;
  tone?: DialogTone;
  width: string;
  allowBackdropClose: boolean;
  actions: DialogAction[];
}

export interface ToastItem {
  id: number;
  tone: ToastTone;
  message: string;
  durationMs: number;
  paused: boolean;
}

interface PendingDialog {
  id: number;
  dismissValue: string;
  resolve: (value: string) => void;
}

interface ToastTimerEntry {
  timerId?: ReturnType<typeof setTimeout>;
  startedAt: number;
  remainingMs: number;
}

const DEFAULT_TOAST_DURATION_MS = 3000;
const MAX_VISIBLE_TOASTS = 4;

@Injectable({
  providedIn: "root"
})
export class AlertService implements OnDestroy {
  private readonly i18n = inject(I18nService);

  private dialogSeq = 0;
  private toastSeq = 0;
  private pendingDialog: PendingDialog | null = null;
  private readonly toastTimers = new Map<number, ToastTimerEntry>();

  readonly activeDialog = signal<AlertDialogState | null>(null);
  readonly toasts = signal<ToastItem[]>([]);

  saveChanges(fileName?: string): Promise<SaveChangesResult> {
    return this.openDialog<SaveChangesResult>(
      {
        title: this.i18n.t("saveChangesTitle"),
        subtitle: fileName || undefined,
        width: "420px",
        allowBackdropClose: false,
        actions: [
          {
            id: "discard",
            label: this.i18n.t("dontSave"),
            variant: "danger-soft",
            align: "start"
          },
          {
            id: "cancel",
            label: this.i18n.t("cancel"),
            variant: "default"
          },
          {
            id: "save",
            label: this.i18n.t("save"),
            variant: "primary",
            autoFocus: true
          }
        ]
      },
      "cancel"
    );
  }

  confirmSaveWithErrors(errorCount: number, firstMessage: string): Promise<SaveWithErrorsResult> {
    return this.openDialog<SaveWithErrorsResult>(
      {
        tone: "warning",
        title: `${this.i18n.t("saveGuardTitle")} (${errorCount})`,
        message: this.i18n.t("saveGuardText"),
        codeBlock: firstMessage,
        width: "480px",
        allowBackdropClose: true,
        actions: [
          {
            id: "saveAnyway",
            label: this.i18n.t("saveAnyway"),
            variant: "danger-soft"
          },
          {
            id: "fix",
            label: this.i18n.t("cancelAndFix"),
            variant: "primary",
            autoFocus: true
          }
        ]
      },
      "dismiss"
    );
  }

  success(title: string): void {
    this.enqueueToast("success", title);
  }

  info(title: string): void {
    this.enqueueToast("info", title);
  }

  warning(title: string): void {
    this.enqueueToast("warning", title);
  }

  error(title: string): void {
    this.enqueueToast("error", title);
  }

  resolveDialog(actionId: string): void {
    const pending = this.pendingDialog;
    if (!pending) return;
    this.pendingDialog = null;
    this.activeDialog.set(null);
    pending.resolve(actionId);
  }

  dismissDialog(): void {
    const pending = this.pendingDialog;
    if (!pending) return;
    this.resolveDialog(pending.dismissValue);
  }

  handleBackdropClick(): void {
    if (this.activeDialog()?.allowBackdropClose) {
      this.dismissDialog();
    }
  }

  pauseToast(id: number): void {
    const entry = this.toastTimers.get(id);
    if (!entry || entry.timerId === undefined) return;
    clearTimeout(entry.timerId);
    entry.timerId = undefined;
    const elapsed = Date.now() - entry.startedAt;
    entry.remainingMs = Math.max(0, entry.remainingMs - elapsed);
    this.toasts.update((list) =>
      list.map((item) => (item.id === id ? { ...item, paused: true } : item))
    );
  }

  resumeToast(id: number): void {
    const entry = this.toastTimers.get(id);
    if (!entry || entry.timerId !== undefined) return;
    this.toasts.update((list) =>
      list.map((item) => (item.id === id ? { ...item, paused: false } : item))
    );
    if (entry.remainingMs <= 0) {
      this.dismissToast(id);
      return;
    }
    this.startToastTimer(id, entry.remainingMs);
  }

  dismissToast(id: number): void {
    const entry = this.toastTimers.get(id);
    if (entry?.timerId !== undefined) {
      clearTimeout(entry.timerId);
    }
    this.toastTimers.delete(id);
    this.toasts.update((list) => list.filter((item) => item.id !== id));
  }

  ngOnDestroy(): void {
    for (const entry of this.toastTimers.values()) {
      if (entry.timerId !== undefined) {
        clearTimeout(entry.timerId);
      }
    }
    this.toastTimers.clear();
    this.toasts.set([]);
    this.dismissDialog();
  }

  private openDialog<T extends string>(
    config: Omit<AlertDialogState, "id">,
    dismissValue: T
  ): Promise<T> {
    if (this.pendingDialog) {
      this.dismissDialog();
    }

    const id = ++this.dialogSeq;
    return new Promise<T>((resolve) => {
      this.pendingDialog = {
        id,
        dismissValue,
        resolve: (value: string) => resolve(value as T)
      };
      this.activeDialog.set({
        id,
        ...config
      });
    });
  }

  private enqueueToast(
    tone: ToastTone,
    message: string,
    durationMs = DEFAULT_TOAST_DURATION_MS
  ): number {
    const id = ++this.toastSeq;
    const current = this.toasts();
    if (current.length >= MAX_VISIBLE_TOASTS) {
      const overflow = current.slice(0, current.length - MAX_VISIBLE_TOASTS + 1);
      for (const old of overflow) {
        this.dismissToast(old.id);
      }
    }

    const toast: ToastItem = {
      id,
      tone,
      message,
      durationMs,
      paused: false
    };
    this.toasts.update((list) => [...list, toast]);
    this.startToastTimer(id, durationMs);
    return id;
  }

  private startToastTimer(id: number, delayMs: number): void {
    const startedAt = Date.now();
    const timerId = setTimeout(() => {
      this.dismissToast(id);
    }, delayMs);
    this.toastTimers.set(id, {
      timerId,
      startedAt,
      remainingMs: delayMs
    });
  }
}
