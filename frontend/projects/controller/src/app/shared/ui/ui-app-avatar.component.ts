import { ChangeDetectionStrategy, Component, computed, input } from "@angular/core";
import { getAppAvatarVisual } from "src/app/core/service/app-metadata.service";
import { UiIconComponent } from "./ui-icon.component";

export type AppAvatarSize = "xs" | "sm" | "md";

@Component({
  selector: "app-avatar",
  standalone: true,
  imports: [UiIconComponent],
  template: `
    <span [class]="containerClass()" aria-hidden="true">
      @if (iconUrl(); as url) {
        <img
          class="app-avatar-img"
          [src]="url"
          [attr.width]="imgSize()"
          [attr.height]="imgSize()"
          alt=""
        />
      } @else if (unknown()) {
        <app-icon name="connections" [size]="fallbackIconSize()" />
      } @else {
        <span class="app-avatar-letter">{{ visual().initial }}</span>
      }
    </span>
  `,
  styles: [
    `
      :host {
        display: inline-flex;
        flex: none;
        line-height: 0;
      }

      .app-avatar {
        display: inline-flex;
        align-items: center;
        justify-content: center;
        background: var(--pane);
        border: 1px solid var(--line-subtle);
        overflow: hidden;
        user-select: none;

        &.size-xs {
          width: 18px;
          height: 18px;
          border-radius: 5px;

          .app-avatar-img {
            width: 13px;
            height: 13px;
          }

          .app-avatar-letter {
            font-size: 9.5px;
          }
        }

        &.size-sm {
          width: 22px;
          height: 22px;
          border-radius: 6px;

          .app-avatar-img {
            width: 15px;
            height: 15px;
          }

          .app-avatar-letter {
            font-size: 10.5px;
          }
        }

        &.size-md {
          width: 26px;
          height: 26px;
          border-radius: 7px;

          .app-avatar-img {
            width: 18px;
            height: 18px;
          }

          .app-avatar-letter {
            font-size: 12px;
          }
        }

        &.app-avatar-unknown {
          background: var(--fill-on);
          color: var(--muted);
        }

        &.avatar-tone-0 {
          background: rgba(59, 130, 246, 0.16);
          color: var(--info);
        }

        &.avatar-tone-1 {
          background: rgba(34, 197, 94, 0.16);
          color: var(--good);
        }

        &.avatar-tone-2 {
          background: rgba(245, 158, 11, 0.16);
          color: var(--warn);
        }

        &.avatar-tone-3 {
          background: rgba(168, 85, 247, 0.16);
          color: #a855f7;
        }

        &.avatar-tone-4 {
          background: rgba(236, 72, 153, 0.16);
          color: #ec4899;
        }

        &.avatar-tone-5 {
          background: rgba(20, 184, 166, 0.16);
          color: #14b8a6;
        }
      }

      .app-avatar-img {
        object-fit: contain;
        display: block;
      }

      .app-avatar-letter {
        font-weight: 700;
        line-height: 1;
      }
    `
  ],
  changeDetection: ChangeDetectionStrategy.OnPush
})
export class UiAppAvatarComponent {
  readonly iconUrl = input<string | null>(null);
  readonly displayName = input<string>("");
  readonly size = input<AppAvatarSize>("md");
  readonly unknown = input<boolean>(false);

  readonly visual = computed(() => getAppAvatarVisual(this.displayName()));

  readonly imgSize = computed(() => {
    switch (this.size()) {
      case "xs":
        return 13;
      case "sm":
        return 15;
      default:
        return 18;
    }
  });

  readonly fallbackIconSize = computed(() => {
    switch (this.size()) {
      case "xs":
        return 10;
      case "sm":
        return 12;
      default:
        return 14;
    }
  });

  readonly containerClass = computed(() => {
    const base = `app-avatar size-${this.size()}`;
    if (this.iconUrl()) return base;
    if (this.unknown()) return `${base} app-avatar-unknown`;
    return `${base} avatar-tone-${this.visual().toneIndex}`;
  });
}
