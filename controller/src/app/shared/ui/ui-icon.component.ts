import { ChangeDetectionStrategy, Component, input } from "@angular/core";

export type UiIconName =
  | "profiles"
  | "nodes"
  | "logs"
  | "settings"
  | "about"
  | "plus"
  | "file"
  | "globe"
  | "server"
  | "edit"
  | "code"
  | "sync"
  | "refresh"
  | "trash"
  | "more"
  | "upload"
  | "download"
  | "clear"
  | "close"
  | "external"
  | "check"
  | "warning"
  | "bolt"
  | "search"
  | "chevron-down";

@Component({
  selector: "app-icon",
  standalone: true,
  template: `
    <svg
      [attr.width]="size()"
      [attr.height]="size()"
      viewBox="0 0 20 20"
      fill="none"
      stroke="currentColor"
      stroke-width="1.65"
      stroke-linecap="round"
      stroke-linejoin="round"
      aria-hidden="true"
    >
      @switch (name()) {
        @case ("profiles") {
          <rect x="2.75" y="2.75" width="6.25" height="6.25" rx="1.75" />
          <rect x="11" y="2.75" width="6.25" height="6.25" rx="1.75" />
          <rect x="2.75" y="11" width="6.25" height="6.25" rx="1.75" />
          <rect x="11" y="11" width="6.25" height="6.25" rx="1.75" />
        }
        @case ("nodes") {
          <circle cx="5.25" cy="5.5" r="2.25" />
          <circle cx="14.75" cy="5.5" r="2.25" />
          <circle cx="10" cy="14.75" r="2.25" />
          <path d="M7.5 5.5h5M6.35 7.45l2.55 5.35M13.65 7.45l-2.55 5.35" />
        }
        @case ("logs") {
          <rect x="2.75" y="3.5" width="14.5" height="13" rx="2.5" />
          <path d="M6.25 8l2.5 2.25-2.5 2.25M10.75 12.5h3" />
        }
        @case ("settings") {
          <circle cx="10" cy="10" r="2.75" />
          <path d="M10 3v1.5M10 15.5V17M3 10h1.5M15.5 10H17M5.05 5.05l1.06 1.06M13.89 13.89l1.06 1.06M14.95 5.05l-1.06 1.06M6.11 13.89l-1.06 1.06" />
        }
        @case ("about") {
          <circle cx="10" cy="10" r="7.25" />
          <path d="M10 9.25v4.25M10 6.5h.01" />
        }
        @case ("plus") {
          <path d="M10 4.25v11.5M4.25 10h11.5" />
        }
        @case ("file") {
          <path d="M5.5 2.75h6l3.75 3.75v10.75a1.5 1.5 0 0 1-1.5 1.5h-8.25a1.5 1.5 0 0 1-1.5-1.5V4.25a1.5 1.5 0 0 1 1.5-1.5Z" />
          <path d="M11.25 2.75v4h4M7.25 10.5h5.5M7.25 13.5h3.5" />
        }
        @case ("globe") {
          <circle cx="10" cy="10" r="7.25" />
          <ellipse cx="10" cy="10" rx="3.25" ry="7.25" />
          <path d="M3.25 7.5h13.5M3.25 12.5h13.5" />
        }
        @case ("server") {
          <rect x="3" y="3.5" width="14" height="5.25" rx="1.75" />
          <rect x="3" y="11.25" width="14" height="5.25" rx="1.75" />
          <path d="M6.25 6.12h.01M6.25 13.88h.01" />
        }
        @case ("edit") {
          <path d="M13.5 3.5a1.77 1.77 0 0 1 2.5 2.5L7.25 14.75l-3.5.75.75-3.5L13.5 3.5Z" />
        }
        @case ("code") {
          <path d="M7.25 6.25 3.5 10l3.75 3.75M12.75 6.25 16.5 10l-3.75 3.75M11 4.75 9 15.25" />
        }
        @case ("sync") {
          <path d="M16.25 9.75A6.25 6.25 0 0 0 5.6 5.45L3.75 7.25M3.75 4.25v3h3" />
          <path d="M3.75 10.25a6.25 6.25 0 0 0 10.65 4.3l1.85-1.8M16.25 15.75v-3h-3" />
        }
        @case ("refresh") {
          <path d="M16.25 9.75A6.25 6.25 0 0 0 5.6 5.45L3.75 7.25M3.75 4.25v3h3" />
          <path d="M3.75 10.25a6.25 6.25 0 0 0 10.65 4.3l1.85-1.8M16.25 15.75v-3h-3" />
        }
        @case ("trash") {
          <path d="M3.75 5.75h12.5M7.5 5.75V4.25a1.25 1.25 0 0 1 1.25-1.25h2.5a1.25 1.25 0 0 1 1.25 1.25v1.5" />
          <path d="M5.5 5.75l.75 10.25a1.5 1.5 0 0 0 1.5 1.5h4.5a1.5 1.5 0 0 0 1.5-1.5l.75-10.25" />
          <path d="M8.5 9.25v4.5M11.5 9.25v4.5" />
        }
        @case ("more") {
          <circle cx="5" cy="10" r="1.2" fill="currentColor" stroke="none" />
          <circle cx="10" cy="10" r="1.2" fill="currentColor" stroke="none" />
          <circle cx="15" cy="10" r="1.2" fill="currentColor" stroke="none" />
        }
        @case ("upload") {
          <path d="M10 13.25V3.75M6.25 7.25 10 3.5l3.75 3.75M3.75 12v3.25a1.5 1.5 0 0 0 1.5 1.5h9.5a1.5 1.5 0 0 0 1.5-1.5V12" />
        }
        @case ("download") {
          <path d="M10 3.75v9.5M6.25 9.5 10 13.25l3.75-3.75M3.75 12v3.25a1.5 1.5 0 0 0 1.5 1.5h9.5a1.5 1.5 0 0 0 1.5-1.5V12" />
        }
        @case ("clear") {
          <path d="M3.75 16.25h12.5M5.5 12.75l7.25-7.25a1.77 1.77 0 0 1 2.5 2.5l-4.75 4.75H5.5Z" />
          <path d="M9.75 8.5 13 11.75" />
        }
        @case ("close") {
          <path d="M5.25 5.25 14.75 14.75M14.75 5.25 5.25 14.75" />
        }
        @case ("external") {
          <path d="M11.25 3.75h5v5M16.25 3.75l-7 7M14.25 11.5v3.25a1.5 1.5 0 0 1-1.5 1.5h-7.5a1.5 1.5 0 0 1-1.5-1.5v-7.5a1.5 1.5 0 0 1 1.5-1.5H8.5" />
        }
        @case ("check") {
          <path d="M4.5 10.5 8.25 14.25 15.5 6.25" />
        }
        @case ("warning") {
          <path d="M10 3.5 17 15.75H3L10 3.5Z" />
          <path d="M10 8.5v3.25M10 13.75h.01" />
        }
        @case ("bolt") {
          <path d="M11 2.75 4.75 11h4.75L8.75 17.25 15.25 9h-4.75L11 2.75Z" />
        }
        @case ("search") {
          <circle cx="9" cy="9" r="5.25" />
          <path d="m13 13 3.5 3.5" />
        }
        @case ("chevron-down") {
          <path d="m5.5 7.75 4.5 4.5 4.5-4.5" />
        }
      }
    </svg>
  `,
  styles: [
    `
      :host {
        display: inline-flex;
        align-items: center;
        justify-content: center;
        flex: none;
        line-height: 0;
      }
      svg {
        display: block;
      }
    `
  ],
  changeDetection: ChangeDetectionStrategy.OnPush
})
export class UiIconComponent {
  readonly name = input.required<UiIconName>();
  readonly size = input<number>(16);
}
