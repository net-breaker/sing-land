import type { TrayStrings } from "./i18n";
import { delayClass, esc, formatBytes, formatSpeed, isCoreBusy, modeLabel, statusLabel } from "./format";
import type { TrayPanelState } from "./types";

export function renderHoverCard(
  root: HTMLElement,
  s: TrayPanelState,
  t: TrayStrings,
  scheduleHeightReport: (force?: boolean) => void
): void {
  root.classList.add("is-hover-card");
  const running = s.coreStatus === "running";
  const busy = isCoreBusy(s.coreStatus);
  const statusTone = running ? "running" : busy ? "busy" : "";
  const selectedProfile = s.profiles.find((p) => p.selected);
  const profileLabel = selectedProfile ? selectedProfile.name : t.noProfileSelected;

  const primaryGroup = s.groups[0] ?? null;
  const activeNodeItem = primaryGroup
    ? primaryGroup.nodes.find((n) => n.name === primaryGroup.now) ?? null
    : null;
  const activeNodeName = primaryGroup?.now || "";

  const nodeBlock =
    running && activeNodeName
      ? `<div class="hover-divider"></div>
         <div class="hover-node-row">
           <div class="hover-node-text">
             <span class="hover-node-label">${esc(t.hoverNodeLabel)}</span>
             <span class="hover-node-name">${esc(activeNodeName)}</span>
           </div>
           ${
             activeNodeItem && activeNodeItem.delayMs !== null && activeNodeItem.delayMs > 0
               ? `<span class="delay-pill ${delayClass(activeNodeItem.delayMs)}">${activeNodeItem.delayMs} ms</span>`
               : ""
           }
         </div>`
      : "";

  const metricsBlock =
    running && s.liveMetrics
      ? `<div class="hover-divider"></div>
         <div class="hover-metrics">
           <div class="hover-speed-grid">
             <div class="hover-speed-cell down">
               <span class="hover-speed-arrow" aria-hidden="true">↓</span>
               <span>${esc(formatSpeed(s.liveMetrics.downloadSpeed))}</span>
             </div>
             <div class="hover-speed-cell up">
               <span class="hover-speed-arrow" aria-hidden="true">↑</span>
               <span>${esc(formatSpeed(s.liveMetrics.uploadSpeed))}</span>
             </div>
           </div>
           <div class="hover-meta-line">
             <span>${s.liveMetrics.activeConnections} ${esc(t.hoverConnectionsUnit)}</span>
             <span>${esc(t.hoverMemoryLabel)} ${esc(formatBytes(s.liveMetrics.memoryBytes))}</span>
           </div>
         </div>`
      : "";

  const rightHint = s.menuStyle === "native" ? t.hoverHintRightNative : t.hoverHintRightPanel;

  root.innerHTML = `
    <header class="hover-header">
      <div class="hover-brand">
        <div class="brand-icon" aria-hidden="true">
          <img src="./logo.svg" alt="Singland" />
        </div>
        <span class="brand-name">Singland</span>
        <span class="status-pill ${statusTone}">${esc(statusLabel(s.coreStatus, t))}</span>
      </div>
      ${running ? `<span class="port-badge">:${s.proxyPort}</span>` : ""}
    </header>

    <section class="card hover-card-body">
      <div class="hover-row">
        <span class="hover-profile-name ${selectedProfile ? "" : "is-empty"}">${esc(profileLabel)}</span>
        <span class="hover-mode-pill">${esc(modeLabel(s.proxyMode, t))}</span>
      </div>
      <div class="hover-flags">
        <span class="hover-flag ${s.systemProxy ? "on" : ""}">
          <span class="hover-flag-dot" aria-hidden="true"></span>
          <span>${esc(t.systemProxy)}</span>
        </span>
        <span class="hover-flag ${s.tunEnabled ? "on" : ""}">
          <span class="hover-flag-dot" aria-hidden="true"></span>
          <span>${esc(t.tunMode)}</span>
        </span>
      </div>
      ${nodeBlock}
      ${metricsBlock}
    </section>

    <div class="hover-hint">
      <span>${esc(t.hoverHintLeft)}</span>
      <span class="hover-hint-sep" aria-hidden="true">·</span>
      <span>${esc(rightHint)}</span>
    </div>
  `;

  scheduleHeightReport();
}
