import {
  ChangeDetectionStrategy,
  Component,
  DestroyRef,
  ElementRef,
  computed,
  effect,
  inject,
  signal,
  viewChild
} from "@angular/core";
import { toSignal } from "@angular/core/rxjs-interop";
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { UiTooltipDirective, UiTooltipService } from "@singland/shared";
import { I18nService } from "src/app/core/i18n/i18n.service";
import { TranslatePipe } from "src/app/core/i18n/translate.pipe";
import { NotificationProvider } from "src/app/core/provider/notification.provider";
import { Profile, ProfilesService } from "src/app/core/service/profiles.service";
import { DurationTimePipe } from "src/app/pipe/duration-time.pipe";
import {
  SubscriptionModalComponent,
  SubscriptionModalResult
} from "src/app/shared/subscription-modal/subscription-modal.component";
import { UiIconComponent } from "src/app/shared/ui/ui-icon.component";
import { UiModalComponent } from "src/app/shared/ui/ui-modal.component";
import { formatTrafficBytes } from "src/app/shared/utils/traffic-format.util";
import {
  ProfileRowGeometry,
  clampDragOffsetY,
  computeDraggedStride,
  computeRowShiftY,
  computeTargetIndex
} from "./profile-reorder.util";

const DRAG_ACTIVATION_THRESHOLD_PX = 4;
const AUTO_SCROLL_EDGE_PX = 44;
const AUTO_SCROLL_MAX_STEP_PX = 10;

interface DragSession {
  pointerId: number;
  profileId: string;
  fromIndex: number;
  idsKey: string;
  startClientX: number;
  startClientY: number;
  lastClientY: number;
  activated: boolean;
  rows: ProfileRowGeometry[];
  stride: number;
  scrollContainer: HTMLElement | null;
  startScrollTop: number;
}

function findScrollContainer(start: HTMLElement | null): HTMLElement | null {
  let current = start?.parentElement ?? null;
  while (current) {
    const overflowY = getComputedStyle(current).overflowY;
    if (overflowY === "auto" || overflowY === "scroll") {
      return current;
    }
    current = current.parentElement;
  }
  return null;
}

@Component({
  selector: "app-profiles",
  standalone: true,
  imports: [
    DurationTimePipe,
    UiIconComponent,
    UiModalComponent,
    SubscriptionModalComponent,
    UiTooltipDirective,
    TranslatePipe
  ],
  templateUrl: "./profiles.component.html",
  styleUrls: ["./profiles.component.less"],
  changeDetection: ChangeDetectionStrategy.OnPush
})
export class ProfilesComponent {
  private readonly destroyRef = inject(DestroyRef);
  private readonly profilesService = inject(ProfilesService);
  private readonly notificationProvider = inject(NotificationProvider);
  private readonly i18n = inject(I18nService);
  private readonly tooltipService = inject(UiTooltipService);
  private readonly renameInput = viewChild<ElementRef<HTMLInputElement>>("renameInput");
  private readonly profilesListEl = viewChild<ElementRef<HTMLElement>>("profilesList");

  readonly profiles = toSignal(this.profilesService.profiles$, {
    initialValue: this.profilesService.getProfiles()
  });
  readonly selectedProfile = toSignal(this.profilesService.profileSelectedChanged$, {
    initialValue: this.profilesService.selectedProfile
  });

  readonly remoteProfiles = computed(() =>
    this.profiles().filter((profile) => profile.type === "remote" && Boolean(profile.url))
  );

  readonly canReorder = computed(() => this.profiles().length > 1);
  readonly draggingId = signal<string | null>(null);
  readonly dragFromIndex = signal(-1);
  readonly dragTargetIndex = signal(-1);
  readonly dragOffsetY = signal(0);
  readonly dragStride = signal(0);

  private dragSession: DragSession | null = null;
  private autoScrollRafId: number | null = null;

  private readonly onWindowPointerMove = (event: PointerEvent): void => {
    const session = this.dragSession;
    if (!session || event.pointerId !== session.pointerId) return;

    session.lastClientY = event.clientY;
    if (!session.activated) {
      const dx = event.clientX - session.startClientX;
      const dy = event.clientY - session.startClientY;
      if (Math.hypot(dx, dy) < DRAG_ACTIVATION_THRESHOLD_PX) {
        return;
      }
      session.activated = true;
      this.tooltipService.hide(true);
      this.draggingId.set(session.profileId);
      this.dragFromIndex.set(session.fromIndex);
      this.dragTargetIndex.set(session.fromIndex);
      this.dragStride.set(session.stride);
    }

    event.preventDefault();
    this.updateDragMetrics(session);
    this.ensureAutoScrollLoop();
  };

  private readonly onWindowPointerUp = (event: PointerEvent): void => {
    const session = this.dragSession;
    if (!session || event.pointerId !== session.pointerId) return;

    const wasActivated = session.activated;
    const sourceId = session.profileId;
    const fromIndex = session.fromIndex;
    const targetIndex = this.dragTargetIndex();

    this.teardownDragSession();

    if (wasActivated) {
      this.swallowNextClick();
      if (targetIndex >= 0 && targetIndex !== fromIndex) {
        this.profilesService.moveProfile(sourceId, targetIndex);
      }
    }
  };

  private readonly onWindowPointerCancel = (event: PointerEvent): void => {
    if (this.dragSession && event.pointerId === this.dragSession.pointerId) {
      this.cancelDrag();
    }
  };

  private readonly onWindowKeydown = (event: KeyboardEvent): void => {
    if (event.key === "Escape" && this.dragSession) {
      event.preventDefault();
      this.cancelDrag();
    }
  };

  private readonly onWindowBlur = (): void => {
    if (this.dragSession) {
      this.cancelDrag();
    }
  };

  readonly selectingId = signal<string | null>(null);
  readonly updatingAll = signal(false);
  readonly importingFiles = this.profilesService.importingFiles;
  readonly importingRemote = this.profilesService.importingRemote;
  readonly hasUpdatingSubscriptions = this.profilesService.hasUpdatingSubscriptions;

  readonly renameTarget = signal<Profile | null>(null);
  readonly renameValue = signal("");
  readonly renameTouched = signal(false);

  readonly renameError = computed<string | null>(() => {
    const target = this.renameTarget();
    if (!target) return null;
    const trimmed = this.renameValue().trim();
    if (!trimmed) return this.i18n.t("profiles.form.errorNameRequired");
    if (this.profilesService.existsName(trimmed, target.id)) {
      return this.i18n.t("profiles.form.errorNameExists");
    }
    return null;
  });

  readonly showRenameError = computed<boolean>(
    () => this.renameTouched() && this.renameError() !== null
  );

  readonly deleteTarget = signal<Profile | null>(null);
  readonly deleting = signal(false);

  readonly subscriptionModalOpen = signal(false);
  readonly subscriptionModalMode = signal<"create" | "edit">("create");
  readonly subscriptionEditTarget = signal<Profile | null>(null);
  readonly subscriptionSubmitting = signal(false);
  readonly subscriptionError = signal<string | null>(null);

  constructor() {
    this.destroyRef.onDestroy(() => {
      this.teardownDragSession();
    });

    effect(() => {
      const idsKey = this.profiles()
        .map((profile) => profile.id)
        .join("\0");
      if (this.dragSession && this.dragSession.idsKey !== idsKey) {
        this.cancelDrag();
      }
    });

    effect(() => {
      const target = this.renameTarget();
      const input = this.renameInput()?.nativeElement;
      if (target && input) {
        requestAnimationFrame(() => {
          if (this.renameTarget()?.id === target.id) {
            input.focus();
            input.select();
          }
        });
      }
    });
  }

  async selectProfileFiles(): Promise<void> {
    const selected = await open({
      multiple: true,
      filters: [
        { name: "sing-box / clash", extensions: ["json", "yaml", "yml"] },
        { name: "sing-box", extensions: ["json"] },
        { name: "clash", extensions: ["yaml", "yml"] }
      ]
    });
    if (!selected) return;
    const paths = Array.isArray(selected) ? selected : [selected];
    await this.profilesService.addProfileFiles(paths);
  }

  async onUpdateAllSubscriptions(): Promise<void> {
    if (this.updatingAll()) return;
    const remotes = this.remoteProfiles();
    if (remotes.length === 0) return;

    this.updatingAll.set(true);
    let succeeded = 0;
    let failed = 0;
    try {
      await Promise.all(
        remotes.map(async (profile) => {
          try {
            await this.profilesService.updateRemoteProfile(profile.id);
            succeeded += 1;
          } catch {
            failed += 1;
          }
        })
      );

      if (failed === 0) {
        await this.notificationProvider.notification(
          this.i18n.t("profiles.subscription.updateAllSuccessTitle"),
          this.i18n.t("profiles.subscription.updateAllSuccessBody", { count: succeeded })
        );
      } else {
        await this.notificationProvider.notification(
          this.i18n.t("profiles.subscription.updateAllPartialTitle"),
          this.i18n.t("profiles.subscription.updateAllPartialBody", {
            succeeded,
            failed
          })
        );
      }
    } finally {
      this.updatingAll.set(false);
    }
  }

  rowShiftY(index: number): number {
    if (this.draggingId() === null) return 0;
    return computeRowShiftY(index, this.dragFromIndex(), this.dragTargetIndex(), this.dragStride());
  }

  onHandlePointerDown(event: PointerEvent, profile: Profile, index: number): void {
    if (event.button !== 0 || !event.isPrimary) return;
    if (!this.canReorder()) return;
    if (
      this.renameTarget() !== null ||
      this.deleteTarget() !== null ||
      this.subscriptionModalOpen()
    ) {
      return;
    }

    event.stopPropagation();

    const listEl = this.profilesListEl()?.nativeElement;
    if (!listEl) return;

    const rowEls = Array.from(listEl.querySelectorAll<HTMLElement>(".profile-row"));
    if (rowEls.length <= 1 || index < 0 || index >= rowEls.length) return;

    const rows: ProfileRowGeometry[] = rowEls.map((el) => {
      const rect = el.getBoundingClientRect();
      return {
        id: el.dataset["profileId"] ?? "",
        top: rect.top,
        height: rect.height,
        midY: rect.top + rect.height / 2
      };
    });

    const scrollContainer = findScrollContainer(listEl);
    this.teardownDragSession();

    this.dragSession = {
      pointerId: event.pointerId,
      profileId: profile.id,
      fromIndex: index,
      idsKey: this.profiles()
        .map((item) => item.id)
        .join("\0"),
      startClientX: event.clientX,
      startClientY: event.clientY,
      lastClientY: event.clientY,
      activated: false,
      rows,
      stride: computeDraggedStride(rows, index),
      scrollContainer,
      startScrollTop: scrollContainer?.scrollTop ?? 0
    };

    window.addEventListener("pointermove", this.onWindowPointerMove, { passive: false });
    window.addEventListener("pointerup", this.onWindowPointerUp);
    window.addEventListener("pointercancel", this.onWindowPointerCancel);
    window.addEventListener("keydown", this.onWindowKeydown, { capture: true });
    window.addEventListener("blur", this.onWindowBlur);
  }

  onRowKeydown(event: KeyboardEvent, profile: Profile, index: number): void {
    if (event.target !== event.currentTarget) return;

    if (event.altKey && (event.key === "ArrowUp" || event.key === "ArrowDown")) {
      if (!this.canReorder()) return;
      const targetIndex = event.key === "ArrowUp" ? index - 1 : index + 1;
      if (targetIndex < 0 || targetIndex >= this.profiles().length) return;
      event.preventDefault();
      if (this.profilesService.moveProfile(profile.id, targetIndex)) {
        requestAnimationFrame(() => {
          const listEl = this.profilesListEl()?.nativeElement;
          const rows = listEl?.querySelectorAll<HTMLElement>(".profile-row");
          const movedEl = rows
            ? Array.from(rows).find((el) => el.dataset["profileId"] === profile.id)
            : undefined;
          movedEl?.focus();
        });
      }
      return;
    }

    if (event.key === "Enter") {
      void this.selectProfile(profile);
    } else if (event.key === " ") {
      event.preventDefault();
      void this.selectProfile(profile);
    }
  }

  private updateDragMetrics(session: DragSession): void {
    const scrollDelta = session.scrollContainer
      ? session.scrollContainer.scrollTop - session.startScrollTop
      : 0;
    const rawOffsetY = session.lastClientY - session.startClientY + scrollDelta;
    const clampedOffsetY = clampDragOffsetY(rawOffsetY, session.fromIndex, session.rows);
    const targetIndex = computeTargetIndex(session.rows, session.fromIndex, clampedOffsetY);

    this.dragOffsetY.set(clampedOffsetY);
    this.dragTargetIndex.set(targetIndex);
  }

  private ensureAutoScrollLoop(): void {
    if (this.autoScrollRafId !== null) return;
    const tick = (): void => {
      this.autoScrollRafId = null;
      const session = this.dragSession;
      const container = session?.scrollContainer;
      if (!session || !session.activated || !container) return;

      const rect = container.getBoundingClientRect();
      let step = 0;
      if (session.lastClientY < rect.top + AUTO_SCROLL_EDGE_PX && container.scrollTop > 0) {
        const ratio = Math.min(1, (rect.top + AUTO_SCROLL_EDGE_PX - session.lastClientY) / AUTO_SCROLL_EDGE_PX);
        step = -Math.max(2, Math.round(ratio * AUTO_SCROLL_MAX_STEP_PX));
      } else if (
        session.lastClientY > rect.bottom - AUTO_SCROLL_EDGE_PX &&
        container.scrollTop + container.clientHeight < container.scrollHeight
      ) {
        const ratio = Math.min(
          1,
          (session.lastClientY - (rect.bottom - AUTO_SCROLL_EDGE_PX)) / AUTO_SCROLL_EDGE_PX
        );
        step = Math.max(2, Math.round(ratio * AUTO_SCROLL_MAX_STEP_PX));
      }

      if (step !== 0) {
        const prev = container.scrollTop;
        container.scrollTop += step;
        if (container.scrollTop !== prev) {
          this.updateDragMetrics(session);
          this.autoScrollRafId = requestAnimationFrame(tick);
        }
      }
    };
    this.autoScrollRafId = requestAnimationFrame(tick);
  }

  private cancelDrag(): void {
    const wasActivated = this.dragSession?.activated ?? false;
    this.teardownDragSession();
    if (wasActivated) {
      this.swallowNextClick();
    }
  }

  private teardownDragSession(): void {
    if (this.autoScrollRafId !== null) {
      cancelAnimationFrame(this.autoScrollRafId);
      this.autoScrollRafId = null;
    }
    this.dragSession = null;
    this.draggingId.set(null);
    this.dragFromIndex.set(-1);
    this.dragTargetIndex.set(-1);
    this.dragOffsetY.set(0);
    this.dragStride.set(0);

    window.removeEventListener("pointermove", this.onWindowPointerMove);
    window.removeEventListener("pointerup", this.onWindowPointerUp);
    window.removeEventListener("pointercancel", this.onWindowPointerCancel);
    window.removeEventListener("keydown", this.onWindowKeydown, { capture: true });
    window.removeEventListener("blur", this.onWindowBlur);
  }

  private swallowNextClick(): void {
    const handler = (event: MouseEvent): void => {
      event.preventDefault();
      event.stopPropagation();
    };
    window.addEventListener("click", handler, { capture: true, once: true });
    setTimeout(() => {
      window.removeEventListener("click", handler, { capture: true });
    }, 0);
  }

  isSelected(profile: Profile): boolean {
    return this.selectedProfile()?.id === profile.id;
  }

  profileTimestamp(profile: Profile): number {
    return profile.lastUpdatedAt ?? profile.updateTimestamp ?? profile.createTimestamp;
  }

  isUpdating(profile: Profile): boolean {
    return this.profilesService.isUpdating(profile.id);
  }

  subscriptionDomain(profile: Profile): string {
    const raw = profile.url?.trim();
    if (!raw) return "";
    try {
      return new URL(raw).hostname;
    } catch {
      return "";
    }
  }

  formatTrafficUsage(profile: Profile): string | null {
    const info = profile.subscriptionUserinfo;
    if (!info) return null;
    const used = (info.upload ?? 0) + (info.download ?? 0);
    if (info.total && info.total > 0) {
      return `${formatTrafficBytes(used)} / ${formatTrafficBytes(info.total)}`;
    }
    if (used > 0) {
      return formatTrafficBytes(used);
    }
    return null;
  }

  formatExpireDate(profile: Profile): string | null {
    const expire = profile.subscriptionUserinfo?.expire;
    if (!expire || expire <= 0) return null;
    const ms = expire < 1e12 ? expire * 1000 : expire;
    const date = new Date(ms);
    if (Number.isNaN(date.getTime())) return null;
    return date.toISOString().slice(0, 10);
  }

  openAddSubscription(): void {
    this.subscriptionEditTarget.set(null);
    this.subscriptionModalMode.set("create");
    this.subscriptionError.set(null);
    this.subscriptionModalOpen.set(true);
  }

  onOpenEditSubscription(event: MouseEvent, profile: Profile): void {
    event.stopPropagation();
    this.subscriptionEditTarget.set(profile);
    this.subscriptionModalMode.set("edit");
    this.subscriptionError.set(null);
    this.subscriptionModalOpen.set(true);
  }

  cancelSubscriptionModal(): void {
    if (!this.subscriptionSubmitting()) {
      this.subscriptionModalOpen.set(false);
      this.subscriptionError.set(null);
    }
  }

  async onSubscriptionSubmitted(result: SubscriptionModalResult): Promise<void> {
    if (this.subscriptionModalMode() === "edit") {
      const target = this.subscriptionEditTarget();
      if (!target) return;
      this.profilesService.editRemoteProfileSettings(target.id, {
        name: result.name,
        url: result.url,
        autoUpdate: result.autoUpdate,
        updateIntervalHours: result.updateIntervalHours
      });
      this.subscriptionModalOpen.set(false);
      return;
    }

    this.subscriptionSubmitting.set(true);
    this.subscriptionError.set(null);
    try {
      const created = await this.profilesService.addRemoteProfile({
        url: result.url,
        name: result.name || undefined,
        autoUpdate: result.autoUpdate,
        updateIntervalHours: result.updateIntervalHours
      });
      this.subscriptionModalOpen.set(false);
      const warningsCount = created.lastConversionWarnings?.length ?? 0;
      const body =
        created.sourceFormat === "clash" && warningsCount > 0
          ? this.i18n.t("profiles.notify.clashConvertedWithWarnings", {
              name: created.name,
              count: warningsCount
            })
          : created.name;
      await this.notificationProvider.notification(
        this.i18n.t("profiles.subscription.importSuccessTitle"),
        body
      );
    } catch (err: unknown) {
      this.subscriptionError.set(err instanceof Error ? err.message : String(err));
    } finally {
      this.subscriptionSubmitting.set(false);
    }
  }

  async onRefreshSubscription(event: MouseEvent, profile: Profile): Promise<void> {
    event.stopPropagation();
    if (this.isUpdating(profile)) return;
    try {
      const updated = await this.profilesService.updateRemoteProfile(profile.id);
      const warningsCount = updated.lastConversionWarnings?.length ?? 0;
      const body =
        updated.sourceFormat === "clash" && warningsCount > 0
          ? this.i18n.t("profiles.notify.clashConvertedWithWarnings", {
              name: updated.name,
              count: warningsCount
            })
          : updated.name;
      await this.notificationProvider.notification(
        this.i18n.t("profiles.subscription.updateSuccessTitle"),
        body
      );
    } catch (err: unknown) {
      const message = err instanceof Error ? err.message : String(err);
      await this.notificationProvider.notification(
        this.i18n.t("profiles.subscription.updateFailedTitle"),
        message
      );
    }
  }

  async selectProfile(profile: Profile): Promise<void> {
    if (this.draggingId() !== null || this.isSelected(profile) || this.selectingId() !== null) {
      return;
    }
    this.selectingId.set(profile.id);
    try {
      await this.profilesService.selectProfile(profile.id);
    } catch (err: unknown) {
      const message = err instanceof Error ? err.message : String(err);
      await this.notificationProvider.notification(
        this.i18n.t("profiles.notify.changeFailed"),
        message
      );
    } finally {
      this.selectingId.set(null);
    }
  }

  onOpenInEditor(event: MouseEvent, profile: Profile): void {
    event.stopPropagation();
    invoke<void>("open_editor", { filePath: profile.path }).catch((err: unknown) => {
      const message = err instanceof Error ? err.message : String(err);
      void this.notificationProvider.notification(
        this.i18n.t("profiles.notify.openEditorFailed"),
        message
      );
    });
  }

  onOpenRename(event: MouseEvent, profile: Profile): void {
    event.stopPropagation();
    this.renameTarget.set(profile);
    this.renameValue.set(profile.name);
    this.renameTouched.set(false);
  }

  onOpenDelete(event: MouseEvent, profile: Profile): void {
    event.stopPropagation();
    this.deleteTarget.set(profile);
  }

  onRenameInput(event: Event): void {
    const target = event.target as HTMLInputElement;
    this.renameValue.set(target.value);
    this.renameTouched.set(true);
  }

  onRenameSubmit(event: Event): void {
    event.preventDefault();
    this.confirmRename();
  }

  cancelRename(): void {
    this.renameTarget.set(null);
  }

  confirmRename(): void {
    const target = this.renameTarget();
    if (!target) return;
    this.renameTouched.set(true);
    if (this.renameError() !== null) return;
    this.profilesService.renameProfile(target.id, this.renameValue());
    this.renameTarget.set(null);
  }

  cancelDelete(): void {
    if (!this.deleting()) {
      this.deleteTarget.set(null);
    }
  }

  async confirmDelete(): Promise<void> {
    const target = this.deleteTarget();
    if (!target) return;
    this.deleting.set(true);
    try {
      await this.profilesService.deleteProfileById(target.id);
      this.deleteTarget.set(null);
    } catch (err: unknown) {
      const message = err instanceof Error ? err.message : String(err);
      await this.notificationProvider.notification(
        this.i18n.t("profiles.notify.deleteFailed"),
        message
      );
    } finally {
      this.deleting.set(false);
    }
  }
}
