import {
  ChangeDetectionStrategy,
  Component,
  computed,
  effect,
  inject,
  input,
  output,
  signal
} from "@angular/core";
import { TranslationKey } from "src/app/core/i18n/i18n.types";
import { TranslatePipe } from "src/app/core/i18n/translate.pipe";
import {
  EndpointProbeMode,
  EndpointProbeResultDto,
  EndpointsService
} from "src/app/core/service/endpoints.service";
import { UiIconComponent } from "src/app/shared/ui/ui-icon.component";
import { UiModalComponent } from "src/app/shared/ui/ui-modal.component";

const RECENT_STORAGE_PREFIX = "singland:ep-probe-recent:";
const MAX_RECENT_TARGETS = 4;

@Component({
  selector: "app-endpoint-probe-modal",
  standalone: true,
  imports: [UiIconComponent, UiModalComponent, TranslatePipe],
  templateUrl: "./endpoint-probe-modal.component.html",
  styleUrls: ["./endpoint-probe-modal.component.less"],
  changeDetection: ChangeDetectionStrategy.OnPush
})
export class EndpointProbeModalComponent {
  private readonly endpointsService = inject(EndpointsService);

  readonly open = input<boolean>(false);
  readonly endpointTag = input<string>("");
  readonly endpointType = input<string>("");
  readonly enabled = input<boolean>(true);
  readonly coreRunning = input<boolean>(false);
  readonly customHostDomains = input<string[]>([]);

  readonly closed = output<void>();

  readonly modes: readonly EndpointProbeMode[] = ["auto", "tcp", "http", "dns"];

  readonly target = signal("");
  readonly mode = signal<EndpointProbeMode>("auto");
  readonly probing = signal(false);
  readonly result = signal<EndpointProbeResultDto | null>(null);
  readonly localError = signal<string | null>(null);
  readonly recentTargets = signal<string[]>([]);

  readonly quickSuggestions = computed(() => {
    const out: string[] = [];
    const seen = new Set<string>();
    const add = (val: string) => {
      const trimmed = val.trim();
      if (!trimmed) return;
      const key = trimmed.toLowerCase();
      if (seen.has(key)) return;
      seen.add(key);
      out.push(trimmed);
    };

    for (const item of this.recentTargets()) {
      add(item);
    }
    for (const domain of this.customHostDomains().slice(0, 4)) {
      add(domain);
    }
    if (this.endpointType() === "tailscale") {
      add("100.100.100.100:53");
    }
    return out.slice(0, 6);
  });

  readonly canRun = computed(
    () =>
      !this.probing() &&
      this.enabled() &&
      this.coreRunning() &&
      this.target().trim().length > 0
  );

  constructor() {
    effect(() => {
      const isOpen = this.open();
      const tag = this.endpointTag();
      if (!isOpen || !tag) return;
      const recent = this.loadRecentTargets(tag);
      this.recentTargets.set(recent);
      this.target.set(recent[0] ?? "");
      this.mode.set("auto");
      this.result.set(null);
      this.localError.set(null);
    });
  }

  onClose(): void {
    this.closed.emit();
  }

  selectMode(next: EndpointProbeMode): void {
    this.mode.set(next);
    this.localError.set(null);
  }

  applySuggestion(val: string): void {
    this.target.set(val);
    this.localError.set(null);
  }

  modeLabelKey(m: EndpointProbeMode): TranslationKey {
    return `endpoints.probe.modes.${m}`;
  }

  async runProbe(): Promise<void> {
    const rawTarget = this.target().trim();
    const tag = this.endpointTag().trim();
    if (!rawTarget || !tag || this.probing()) return;

    this.probing.set(true);
    this.localError.set(null);
    try {
      const res = await this.endpointsService.probeEndpointTarget(tag, rawTarget, this.mode());
      this.result.set(res);
      this.rememberTarget(tag, rawTarget);
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      this.localError.set(msg);
      this.result.set(null);
    } finally {
      this.probing.set(false);
    }
  }

  private loadRecentTargets(tag: string): string[] {
    try {
      const raw = localStorage.getItem(`${RECENT_STORAGE_PREFIX}${tag}`);
      if (!raw) return [];
      const parsed = JSON.parse(raw);
      return Array.isArray(parsed)
        ? parsed
            .filter((x): x is string => typeof x === "string" && x.trim().length > 0)
            .slice(0, MAX_RECENT_TARGETS)
        : [];
    } catch {
      return [];
    }
  }

  private rememberTarget(tag: string, target: string): void {
    const next = [
      target,
      ...this.recentTargets().filter((item) => item.toLowerCase() !== target.toLowerCase())
    ].slice(0, MAX_RECENT_TARGETS);
    this.recentTargets.set(next);
    try {
      localStorage.setItem(`${RECENT_STORAGE_PREFIX}${tag}`, JSON.stringify(next));
    } catch {
      // ignore storage quota errors
    }
  }
}
