import type { TrayStrings } from "./i18n";
import { delayClass, esc, formatSpeed, isCoreBusy, modeLabel, statusLabel } from "./format";
import type { TrayPanelState } from "./types";

function setBrandIconStatus(el: HTMLElement, statusClass: string, ariaLabel: string): void {
  el.setAttribute("aria-label", ariaLabel);
  if (el.dataset.status === statusClass) return;
  el.classList.remove("is-running", "is-busy", "is-stopped");
  el.classList.add(statusClass);
  el.dataset.status = statusClass;
}

export function renderHoverCard(
  root: HTMLElement,
  s: TrayPanelState,
  t: TrayStrings,
  scheduleHeightReport: (force?: boolean) => void
): void {
  root.classList.add("is-hover-card");
  const running = s.coreStatus === "running";
  const busy = isCoreBusy(s.coreStatus);
  const statusClass = running ? "is-running" : busy ? "is-busy" : "is-stopped";
  const statusText = statusLabel(s.coreStatus, t);
  const selectedProfile = s.profiles.find((p) => p.selected);
  const profileLabel = selectedProfile ? selectedProfile.name : t.noProfileSelected;

  const primaryGroup = s.groups[0] ?? null;
  const activeNodeItem = primaryGroup
    ? primaryGroup.nodes.find((n) => n.name === primaryGroup.now) ?? null
    : null;
  const activeNodeName = primaryGroup?.now || "";
  const showNode = running && Boolean(activeNodeName);
  const showMetrics = running && s.liveMetrics !== null;
  const rightHint = s.menuStyle === "native" ? t.hoverHintRightNative : t.hoverHintRightPanel;

  // Build the static hover card DOM shell once, then patch in place on 1s live ticks
  // so the logo and status animations never tear down or flicker.
  if (!root.querySelector('[data-hover-shell="true"]')) {
    root.innerHTML = `
      <header class="hover-header" data-hover-shell="true">
        <div class="hover-brand">
          <div
            class="brand-icon ${statusClass}"
            data-status="${statusClass}"
            data-hover-el="brandIcon"
            role="img"
            aria-label="${esc(statusText)}"
          >
            <span class="brand-icon-ring" aria-hidden="true"></span>
            <span class="brand-icon-core" aria-hidden="true">
              <img src="./logo.svg" alt="Singland" />
            </span>
            <span class="brand-status-dot" aria-hidden="true"></span>
          </div>
          <span class="brand-name">Singland</span>
        </div>
      </header>

      <section class="card hover-card-body">
        <div class="hover-row">
          <span class="hover-profile-name" data-hover-el="profileName"></span>
          <span class="hover-mode-pill" data-hover-el="modePill"></span>
        </div>
        <div class="hover-divider" data-hover-el="nodeDivider" hidden></div>
        <div class="hover-node-row" data-hover-el="nodeRow" hidden>
          <div class="hover-node-text">
            <span class="hover-node-label" data-hover-el="nodeLabel"></span>
            <span class="hover-node-name" data-hover-el="nodeName"></span>
          </div>
          <span class="delay-pill" data-hover-el="nodeDelay" hidden></span>
        </div>
        <div class="hover-divider" data-hover-el="metricsDivider" hidden></div>
        <div class="hover-metrics" data-hover-el="metricsBlock" hidden>
          <div class="hover-speed-grid">
            <div class="hover-speed-cell down">
              <span class="hover-speed-arrow" aria-hidden="true">↓</span>
              <span data-hover-el="downSpeed"></span>
            </div>
            <div class="hover-speed-cell up">
              <span class="hover-speed-arrow" aria-hidden="true">↑</span>
              <span data-hover-el="upSpeed"></span>
            </div>
          </div>
        </div>
      </section>

      <div class="hover-hint">
        <span data-hover-el="hintLeft"></span>
        <span class="hover-hint-sep" aria-hidden="true">·</span>
        <span data-hover-el="hintRight"></span>
      </div>
    `;
  }

  const el = <T extends HTMLElement = HTMLElement>(name: string): T | null =>
    root.querySelector<T>(`[data-hover-el="${name}"]`);

  const brandIcon = el("brandIcon");
  if (brandIcon) {
    setBrandIconStatus(brandIcon, statusClass, statusText);
  }

  const profileEl = el("profileName");
  if (profileEl) {
    profileEl.textContent = profileLabel;
    profileEl.classList.toggle("is-empty", !selectedProfile);
  }

  const modeEl = el("modePill");
  if (modeEl) modeEl.textContent = modeLabel(s.proxyMode, t);

  const nodeDivider = el("nodeDivider");
  const nodeRow = el("nodeRow");
  if (nodeDivider) nodeDivider.hidden = !showNode;
  if (nodeRow) nodeRow.hidden = !showNode;
  if (showNode) {
    const nodeLabelEl = el("nodeLabel");
    if (nodeLabelEl) nodeLabelEl.textContent = t.hoverNodeLabel;
    const nodeNameEl = el("nodeName");
    if (nodeNameEl) nodeNameEl.textContent = activeNodeName;
    const delayEl = el("nodeDelay");
    if (delayEl) {
      const hasDelay =
        activeNodeItem !== null && activeNodeItem.delayMs !== null && activeNodeItem.delayMs > 0;
      delayEl.hidden = !hasDelay;
      if (hasDelay && activeNodeItem?.delayMs) {
        delayEl.className = `delay-pill ${delayClass(activeNodeItem.delayMs)}`;
        delayEl.textContent = `${activeNodeItem.delayMs} ms`;
      }
    }
  }

  const metricsDivider = el("metricsDivider");
  const metricsBlock = el("metricsBlock");
  if (metricsDivider) metricsDivider.hidden = !showMetrics;
  if (metricsBlock) metricsBlock.hidden = !showMetrics;
  if (showMetrics && s.liveMetrics) {
    const downEl = el("downSpeed");
    if (downEl) downEl.textContent = formatSpeed(s.liveMetrics.downloadSpeed);
    const upEl = el("upSpeed");
    if (upEl) upEl.textContent = formatSpeed(s.liveMetrics.uploadSpeed);
  }

  const hintLeftEl = el("hintLeft");
  if (hintLeftEl) hintLeftEl.textContent = t.hoverHintLeft;
  const hintRightEl = el("hintRight");
  if (hintRightEl) hintRightEl.textContent = rightHint;

  scheduleHeightReport();
}
