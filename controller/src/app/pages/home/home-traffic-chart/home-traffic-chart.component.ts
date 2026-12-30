import { ChangeDetectionStrategy, Component, computed, input } from "@angular/core";
import { TranslatePipe } from "src/app/core/i18n/translate.pipe";
import { TrafficSample } from "src/app/core/service/connections.service";
import { formatTrafficSpeed } from "src/app/shared/utils/traffic-format.util";

const CHART_WIDTH = 440;
const CHART_HEIGHT = 112;
const PAD_TOP = 10;
const PAD_BOTTOM = 4;
const MAX_POINTS = 40;
const BASELINE_Y = CHART_HEIGHT - PAD_BOTTOM;
const PLOT_HEIGHT = BASELINE_Y - PAD_TOP;

const NICE_SPEED_STEPS = [
  16 * 1024,
  64 * 1024,
  128 * 1024,
  256 * 1024,
  512 * 1024,
  1024 * 1024,
  2 * 1024 * 1024,
  5 * 1024 * 1024,
  10 * 1024 * 1024,
  25 * 1024 * 1024,
  50 * 1024 * 1024,
  100 * 1024 * 1024,
  250 * 1024 * 1024,
  500 * 1024 * 1024,
  1024 * 1024 * 1024
];

interface Point {
  x: number;
  y: number;
}

function resolveScaleMax(rawMax: number): number {
  const target = rawMax * 1.15;
  for (const step of NICE_SPEED_STEPS) {
    if (target <= step) {
      return step;
    }
  }
  return Math.ceil(target / (100 * 1024 * 1024)) * (100 * 1024 * 1024);
}

function buildSmoothLinePath(points: readonly Point[]): string {
  if (points.length === 0) return "";
  if (points.length === 1) return `M ${points[0].x.toFixed(1)} ${points[0].y.toFixed(1)}`;

  let d = `M ${points[0].x.toFixed(1)} ${points[0].y.toFixed(1)}`;
  for (let i = 1; i < points.length - 1; i++) {
    const midX = (points[i].x + points[i + 1].x) / 2;
    const midY = (points[i].y + points[i + 1].y) / 2;
    d += ` Q ${points[i].x.toFixed(1)} ${points[i].y.toFixed(1)}, ${midX.toFixed(1)} ${midY.toFixed(1)}`;
  }
  const last = points[points.length - 1];
  d += ` L ${last.x.toFixed(1)} ${last.y.toFixed(1)}`;
  return d;
}

function buildAreaPath(linePath: string, points: readonly Point[]): string {
  if (!linePath || points.length === 0) return "";
  const first = points[0];
  const last = points[points.length - 1];
  return `${linePath} L ${last.x.toFixed(1)} ${BASELINE_Y.toFixed(1)} L ${first.x.toFixed(1)} ${BASELINE_Y.toFixed(1)} Z`;
}

@Component({
  selector: "app-home-traffic-chart",
  imports: [TranslatePipe],
  templateUrl: "./home-traffic-chart.component.html",
  styleUrls: ["./home-traffic-chart.component.less"],
  changeDetection: ChangeDetectionStrategy.OnPush
})
export class HomeTrafficChartComponent {
  readonly samples = input<readonly TrafficSample[]>([]);
  readonly downloadSpeed = input<number>(0);
  readonly uploadSpeed = input<number>(0);
  readonly running = input<boolean>(false);

  readonly chartWidth = CHART_WIDTH;
  readonly chartHeight = CHART_HEIGHT;
  readonly padTop = PAD_TOP;
  readonly midY = PAD_TOP + PLOT_HEIGHT / 2;
  readonly baselineY = BASELINE_Y;

  readonly formatSpeed = formatTrafficSpeed;

  private readonly paddedSeries = computed(() => {
    const source = this.samples();
    const padCount = Math.max(0, MAX_POINTS - source.length);
    const downloads: number[] = new Array<number>(padCount).fill(0);
    const uploads: number[] = new Array<number>(padCount).fill(0);
    const sliceStart = Math.max(0, source.length - MAX_POINTS);
    for (let i = sliceStart; i < source.length; i++) {
      downloads.push(source[i].download);
      uploads.push(source[i].upload);
    }
    return { downloads, uploads };
  });

  readonly scaleMax = computed<number>(() => {
    const { downloads, uploads } = this.paddedSeries();
    let maxVal = 0;
    for (let i = 0; i < downloads.length; i++) {
      if (downloads[i] > maxVal) maxVal = downloads[i];
      if (uploads[i] > maxVal) maxVal = uploads[i];
    }
    return resolveScaleMax(maxVal);
  });

  readonly maxScaleLabel = computed<string>(() => formatTrafficSpeed(this.scaleMax()));
  readonly midScaleLabel = computed<string>(() => formatTrafficSpeed(Math.round(this.scaleMax() / 2)));

  private readonly downloadPoints = computed<Point[]>(() => {
    const values = this.paddedSeries().downloads;
    const maxVal = this.scaleMax();
    const stepX = CHART_WIDTH / Math.max(1, values.length - 1);
    return values.map((val, idx) => ({
      x: idx * stepX,
      y: BASELINE_Y - Math.min(1, val / maxVal) * PLOT_HEIGHT
    }));
  });

  private readonly uploadPoints = computed<Point[]>(() => {
    const values = this.paddedSeries().uploads;
    const maxVal = this.scaleMax();
    const stepX = CHART_WIDTH / Math.max(1, values.length - 1);
    return values.map((val, idx) => ({
      x: idx * stepX,
      y: BASELINE_Y - Math.min(1, val / maxVal) * PLOT_HEIGHT
    }));
  });

  readonly downloadLinePath = computed<string>(() => buildSmoothLinePath(this.downloadPoints()));
  readonly downloadAreaPath = computed<string>(() =>
    buildAreaPath(this.downloadLinePath(), this.downloadPoints())
  );

  readonly uploadLinePath = computed<string>(() => buildSmoothLinePath(this.uploadPoints()));
  readonly uploadAreaPath = computed<string>(() =>
    buildAreaPath(this.uploadLinePath(), this.uploadPoints())
  );
}
