import { ChangeDetectionStrategy, Component, ElementRef, OnDestroy, OnInit, ViewChild, signal } from "@angular/core";
import { UnlistenFn } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { open } from "@tauri-apps/plugin-dialog";
import { TranslatePipe } from "src/app/core/i18n/translate.pipe";
import { ProfilesService } from "src/app/core/service/profiles.service";
import { UiIconComponent } from "src/app/shared/ui/ui-icon.component";
import { ProfilesListComponent } from "./profiles-list/profiles-list.component";

@Component({
  selector: "app-profiles",
  imports: [ProfilesListComponent, UiIconComponent, TranslatePipe],
  templateUrl: "./profiles.component.html",
  styleUrls: ["./profiles.component.less"],
  changeDetection: ChangeDetectionStrategy.OnPush
})
export class ProfilesComponent implements OnInit, OnDestroy {
  @ViewChild("list", { static: true })
  listElement!: ElementRef<HTMLElement>;

  readonly dragging = signal(false);
  private draggingForOrder = false;
  private unlistenDragDrop?: UnlistenFn;

  private readonly onDragStart = () => {
    this.draggingForOrder = true;
  };

  private readonly onDragEnd = () => {
    if (this.draggingForOrder) {
      this.draggingForOrder = false;
    }
  };

  constructor(private profilesService: ProfilesService) {}

  ngOnInit(): void {
    this.bindDragEvent();
  }

  async selectFiles(): Promise<void> {
    const selected = await open({
      multiple: true,
      filters: [{ name: "JSON", extensions: ["json"] }]
    });
    if (!selected) return;
    const paths = Array.isArray(selected) ? selected : [selected];
    await this.profilesService.addProfileFiles(paths);
  }

  /**
   * for
   * 1. order
   * 2. add profile via OS file drag-and-drop
   */
  bindDragEvent(): void {
    this.listElement.nativeElement.addEventListener("dragstart", this.onDragStart, false);
    this.listElement.nativeElement.addEventListener("dragend", this.onDragEnd, false);

    getCurrentWebview()
      .onDragDropEvent((event) => {
        if (event.payload.type === "enter" || event.payload.type === "over") {
          if (!this.draggingForOrder) this.dragging.set(true);
        } else if (event.payload.type === "drop") {
          this.dragging.set(false);
          if (event.payload.paths.length > 0) {
            void this.profilesService.addProfileFiles(event.payload.paths);
          }
        } else {
          this.dragging.set(false);
        }
      })
      .then((unlisten) => {
        this.unlistenDragDrop = unlisten;
      })
      .catch(() => {
        // ignore outside Tauri webview
      });
  }

  ngOnDestroy(): void {
    this.listElement.nativeElement.removeEventListener("dragstart", this.onDragStart, false);
    this.listElement.nativeElement.removeEventListener("dragend", this.onDragEnd, false);
    this.unlistenDragDrop?.();
  }
}
