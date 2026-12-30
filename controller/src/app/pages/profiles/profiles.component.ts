import { ChangeDetectionStrategy, Component, ElementRef, OnDestroy, OnInit, ViewChild, signal } from "@angular/core";
import { UnlistenFn } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { TranslatePipe } from "src/app/core/i18n/translate.pipe";
import { UiIconComponent } from "src/app/shared/ui/ui-icon.component";
import { ProfilesAddComponent } from "./profiles-add/profiles-add.component";
import { ProfilesAddProvider } from "./profiles-add/profiles-add.provider";
import { ProfilesListComponent } from "./profiles-list/profiles-list.component";

@Component({
  selector: "app-profiles",
  imports: [ProfilesListComponent, ProfilesAddComponent, UiIconComponent, TranslatePipe],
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

  constructor(private profilesAddProvider: ProfilesAddProvider) {}

  ngOnInit(): void {
    this.bindDragEvent();
  }

  /**
   * for
   * 1. order
   * 2. add local profile via OS file drag-and-drop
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
            this.profilesAddProvider.addLocalProfile(event.payload.paths);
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
