import { Component, ElementRef, NgZone, OnDestroy, OnInit, ViewChild } from "@angular/core";
import { UnlistenFn } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { ProfilesAddProvider } from "./profiles-add/profiles-add.provider";

@Component({
  selector: "app-profiles",
  templateUrl: "./profiles.component.html",
  styleUrls: ["./profiles.component.scss"]
})
export class ProfilesComponent implements OnInit, OnDestroy {
  @ViewChild("list", { static: true })
  listElement!: ElementRef;
  @ViewChild("drag", { static: true })
  dragElement!: ElementRef;

  dragging = false;
  draggingForOrder = false;
  private unlistenDragDrop?: UnlistenFn;

  constructor(private profilesAddProvider: ProfilesAddProvider, private ngZone: NgZone) {}

  ngOnInit(): void {
    this.bindDragEvent();
  }

  /**
   * for
   * 1. order
   * 2. add local profile via OS file drag-and-drop
   */
  bindDragEvent(): void {
    this.listElement.nativeElement.addEventListener(
      "dragstart",
      () => {
        this.draggingForOrder = true;
      },
      false
    );

    this.listElement.nativeElement.addEventListener(
      "dragend",
      () => {
        if (this.draggingForOrder) {
          this.draggingForOrder = false;
        }
      },
      false
    );

    getCurrentWebview()
      .onDragDropEvent((event) => {
        this.ngZone.run(() => {
          if (event.payload.type === "enter" || event.payload.type === "over") {
            if (!this.draggingForOrder) this.dragging = true;
          } else if (event.payload.type === "drop") {
            this.dragging = false;
            if (event.payload.paths.length > 0) {
              this.profilesAddProvider.addLocalProfile(event.payload.paths);
            }
          } else {
            this.dragging = false;
          }
        });
      })
      .then((unlisten) => {
        this.unlistenDragDrop = unlisten;
      })
      .catch(() => {
        // ignore outside Tauri webview
      });
  }

  ngOnDestroy(): void {
    this.unlistenDragDrop?.();
  }
}
