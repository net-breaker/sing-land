import { ChangeDetectionStrategy, Component, input } from "@angular/core";

export type UiIconName =
  | "home"
  | "profiles"
  | "nodes"
  | "endpoints"
  | "rules"
  | "connections"
  | "logs"
  | "settings"
  | "about"
  | "activity"
  | "sliders"
  | "plus"
  | "edit"
  | "code"
  | "refresh"
  | "trash"
  | "more"
  | "grip"
  | "upload"
  | "download"
  | "clear"
  | "close"
  | "external"
  | "check"
  | "warning"
  | "bolt"
  | "search"
  | "chevron-down"
  | "pause"
  | "play"
  | "copy"
  | "key"
  | "eye"
  | "eye-off"
  | "shield"
  | "globe"
  | "ban"
  | "arrow-up"
  | "arrow-down"
  | "terminal"
  | "qrcode"
  | "wifi"
  | "keyboard"
  | "folder"
  | "win-minimize"
  | "win-maximize"
  | "win-restore"
  | "win-close";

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
        @case ("home") {
          <path d="M3.25 9.25 10 3.5l6.75 5.75" />
          <path d="M5.25 8v7.25a1.5 1.5 0 0 0 1.5 1.5h6.5a1.5 1.5 0 0 0 1.5-1.5V8" />
          <path d="M8.25 16.75v-4.25a1 1 0 0 1 1-1h1.5a1 1 0 0 1 1 1v4.25" />
        }
        @case ("activity") {
          <path d="M2.75 10.5h3.25l2-5.5 3.25 10 2.25-4.5h3.75" />
        }
        @case ("sliders") {
          <path d="M3.5 5.75h13M3.5 10h13M3.5 14.25h13" />
          <circle cx="7.25" cy="5.75" r="1.75" fill="var(--base)" />
          <circle cx="12.75" cy="10" r="1.75" fill="var(--base)" />
          <circle cx="8.75" cy="14.25" r="1.75" fill="var(--base)" />
        }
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
        @case ("endpoints") {
          <circle cx="10" cy="10" r="2.25" />
          <circle cx="4.5" cy="5" r="1.5" />
          <circle cx="15.5" cy="5" r="1.5" />
          <circle cx="4.5" cy="15" r="1.5" />
          <circle cx="15.5" cy="15" r="1.5" />
          <path d="M5.75 6.1 8.3 8.4M14.25 6.1 11.7 8.4M5.75 13.9 8.3 11.6M14.25 13.9 11.7 11.6" />
        }
        @case ("rules") {
          <path d="M3.75 5.5h4.5c1.5 0 2.5 1 3 2.5l1 4c.5 1.5 1.5 2.5 3 2.5h1" />
          <path d="M3.75 14.5h4.5c1.5 0 2.5-1 3-2.5l1-4c.5-1.5 1.5-2.5 3-2.5h1" />
          <path d="M14.25 3.5 16.5 5.5 14.25 7.5M14.25 12.5 16.5 14.5 14.25 16.5" />
        }
        @case ("connections") {
          <path d="M4.25 7h11.5M12.5 3.75 15.75 7 12.5 10.25" />
          <path d="M15.75 13H4.25M7.5 9.75 4.25 13 7.5 16.25" />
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
        @case ("edit") {
          <path d="M13.5 3.5a1.77 1.77 0 0 1 2.5 2.5L7.25 14.75l-3.5.75.75-3.5L13.5 3.5Z" />
        }
        @case ("code") {
          <path d="M7.25 6.25 3.5 10l3.75 3.75M12.75 6.25 16.5 10l-3.75 3.75M11 4.75 9 15.25" />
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
        @case ("grip") {
          <circle cx="7.25" cy="5.25" r="1.15" fill="currentColor" stroke="none" />
          <circle cx="12.75" cy="5.25" r="1.15" fill="currentColor" stroke="none" />
          <circle cx="7.25" cy="10" r="1.15" fill="currentColor" stroke="none" />
          <circle cx="12.75" cy="10" r="1.15" fill="currentColor" stroke="none" />
          <circle cx="7.25" cy="14.75" r="1.15" fill="currentColor" stroke="none" />
          <circle cx="12.75" cy="14.75" r="1.15" fill="currentColor" stroke="none" />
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
        @case ("pause") {
          <rect x="5" y="4.25" width="3.5" height="11.5" rx="1" />
          <rect x="11.5" y="4.25" width="3.5" height="11.5" rx="1" />
        }
        @case ("play") {
          <path d="M6.25 4.5 15.5 10l-9.25 5.5V4.5Z" />
        }
        @case ("copy") {
          <rect x="7" y="7" width="9.25" height="9.25" rx="1.75" />
          <path d="M13 7V5.25a1.5 1.5 0 0 0-1.5-1.5H5.25a1.5 1.5 0 0 0-1.5 1.5v6.25a1.5 1.5 0 0 0 1.5 1.5H7" />
        }
        @case ("key") {
          <circle cx="7" cy="12.5" r="3.25" />
          <path d="m9.4 10.1 6.35-6.35M13.5 6l2 2M11.5 8l1.75 1.75" />
        }
        @case ("eye") {
          <path d="M2.75 10s2.75-4.75 7.25-4.75S17.25 10 17.25 10s-2.75 4.75-7.25 4.75S2.75 10 2.75 10Z" />
          <circle cx="10" cy="10" r="2.25" />
        }
        @case ("eye-off") {
          <path d="M3.25 3.25 16.75 16.75" />
          <path d="M8.4 5.45A7.4 7.4 0 0 1 10 5.25c4.5 0 7.25 4.75 7.25 4.75a12.8 12.8 0 0 1-2.5 2.95" />
          <path d="M11.6 14.55A7.4 7.4 0 0 1 10 14.75c-4.5 0-7.25-4.75-7.25-4.75a12.8 12.8 0 0 1 3.1-3.4" />
        }
        @case ("shield") {
          <path d="M10 2.75 16 5.25v4.5c0 3.7-2.55 6.45-6 7.5-3.45-1.05-6-3.8-6-7.5v-4.5L10 2.75Z" />
          <path d="m7.5 10.25 1.75 1.75 3.5-3.75" />
        }
        @case ("globe") {
          <circle cx="10" cy="10" r="6.75" />
          <path d="M3.5 10h13" />
          <path d="M10 3.25c1.8 1.9 2.75 4.2 2.75 6.75s-.95 4.85-2.75 6.75c-1.8-1.9-2.75-4.2-2.75-6.75S8.2 5.15 10 3.25Z" />
        }
        @case ("ban") {
          <circle cx="10" cy="10" r="6.75" />
          <path d="m5.25 5.25 9.5 9.5" />
        }
        @case ("arrow-up") {
          <path d="M10 15.25V4.75M5.75 9 10 4.75 14.25 9" />
        }
        @case ("arrow-down") {
          <path d="M10 4.75v10.5M5.75 11 10 15.25 14.25 11" />
        }
        @case ("terminal") {
          <rect x="2.75" y="3.75" width="14.5" height="12.5" rx="2.25" />
          <path d="M6.25 8.25 9 10.5 6.25 12.75M10.75 12.75h3" />
        }
        @case ("qrcode") {
          <rect x="3.25" y="3.25" width="5" height="5" rx="1" />
          <rect x="11.75" y="3.25" width="5" height="5" rx="1" />
          <rect x="3.25" y="11.75" width="5" height="5" rx="1" />
          <path d="M11.75 11.75h1.5v1.5h-1.5zM15.25 11.75h1.5v1.5h-1.5zM13.5 13.5h1.5v1.5h-1.5zM11.75 15.25h1.5v1.5h-1.5zM15.25 15.25h1.5v1.5h-1.5z" fill="currentColor" stroke="none" />
        }
        @case ("wifi") {
          <path d="M3.25 7.75a10 10 0 0 1 13.5 0M5.75 10.75a6.5 6.5 0 0 1 8.5 0M8.25 13.75a2.75 2.75 0 0 1 3.5 0" />
          <circle cx="10" cy="16.25" r="0.9" fill="currentColor" stroke="none" />
        }
        @case ("keyboard") {
          <rect x="2.5" y="4.75" width="15" height="10.5" rx="2.25" />
          <path d="M5.5 8.25h1M8.5 8.25h1M11.5 8.25h1M14.5 8.25h0.5M5.5 11h1M8.5 11h1M11.5 11h1M7 13.25h6" />
        }
        @case ("folder") {
          <path d="M2.75 6.25a1.75 1.75 0 0 1 1.75-1.75h3.1l1.55 1.75h6.35a1.75 1.75 0 0 1 1.75 1.75v6.25a1.75 1.75 0 0 1-1.75 1.75h-11a1.75 1.75 0 0 1-1.75-1.75v-8Z" />
        }
        @case ("win-minimize") {
          <path d="M4.5 10h11" />
        }
        @case ("win-maximize") {
          <rect x="4.5" y="4.5" width="11" height="11" rx="1.5" />
        }
        @case ("win-restore") {
          <rect x="4.25" y="6.75" width="9" height="9" rx="1.5" />
          <path d="M6.75 6.75V5.25a1.5 1.5 0 0 1 1.5-1.5h6.5a1.5 1.5 0 0 1 1.5 1.5v6.5a1.5 1.5 0 0 1-1.5 1.5h-1.5" />
        }
        @case ("win-close") {
          <path d="M5 5l10 10M15 5L5 15" />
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
