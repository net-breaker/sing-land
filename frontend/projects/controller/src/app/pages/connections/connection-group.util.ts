import type { ConnectionRecord } from "src/app/core/service/connections.service";
import {
  QuickRuleTarget,
  extractConnectionHost,
  extractRootDomain,
  normalizeIpToCidr
} from "./connection-quick-rule.util";

export type ConnectionViewMode = "list" | "app" | "domain";
export type ConnectionGroupSortMode = "total" | "speed" | "download" | "upload" | "count" | "name";

export interface ConnectionGroupSummary {
  key: string;
  kind: "app" | "domain";
  label: string;
  isUnknown: boolean;
  isIp: boolean;
  processPath: string;
  connectionCount: number;
  activeCount: number;
  download: number;
  upload: number;
  totalTraffic: number;
  downloadSpeed: number;
  uploadSpeed: number;
  totalSpeed: number;
  trafficSharePercent: number;
  speedSharePercent: number;
  chains: string[];
  extraChainsCount: number;
  peers: string[];
  extraPeersCount: number;
  subdomainsCount: number;
  connections: ConnectionRecord[];
  quickRuleTarget: QuickRuleTarget | null;
}

const UNKNOWN_GROUP_KEY = "__unknown__";
const MAX_DISPLAY_CHAINS = 2;
const MAX_DISPLAY_PEERS = 3;

export function mergeActiveAndClosedConnections(
  active: readonly ConnectionRecord[],
  closed: readonly ConnectionRecord[]
): ConnectionRecord[] {
  if (closed.length === 0) return [...active];
  if (active.length === 0) return [...closed];

  const activeIds = new Set<string>();
  const merged: ConnectionRecord[] = [];
  for (const conn of active) {
    activeIds.add(conn.id);
    merged.push(conn);
  }
  for (const conn of closed) {
    if (!activeIds.has(conn.id)) {
      merged.push(conn);
    }
  }
  return merged;
}

interface GroupAccumulator {
  key: string;
  kind: "app" | "domain";
  label: string;
  isUnknown: boolean;
  isIp: boolean;
  processPath: string;
  connectionCount: number;
  activeCount: number;
  download: number;
  upload: number;
  downloadSpeed: number;
  uploadSpeed: number;
  chainTraffic: Map<string, number>;
  peerTraffic: Map<string, number>;
  subdomains: Set<string>;
  connections: ConnectionRecord[];
}

function addWeighted(map: Map<string, number>, key: string, weight: number): void {
  const trimmed = key.trim();
  if (!trimmed) return;
  map.set(trimmed, (map.get(trimmed) ?? 0) + Math.max(1, weight));
}

function topKeysByWeight(
  map: Map<string, number>,
  limit: number
): { top: string[]; extra: number } {
  const sorted = [...map.entries()]
    .sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0]))
    .map(([key]) => key);
  return {
    top: sorted.slice(0, limit),
    extra: Math.max(0, sorted.length - limit)
  };
}

function compareGroupConnections(a: ConnectionRecord, b: ConnectionRecord): number {
  const aTotal = a.download + a.upload;
  const bTotal = b.download + b.upload;
  if (bTotal !== aTotal) return bTotal - aTotal;
  const aSpeed = a.downloadSpeed + a.uploadSpeed;
  const bSpeed = b.downloadSpeed + b.uploadSpeed;
  if (bSpeed !== aSpeed) return bSpeed - aSpeed;
  return (b.closedAtMs ?? b.startMs) - (a.closedAtMs ?? a.startMs);
}

function compareGroups(
  a: ConnectionGroupSummary,
  b: ConnectionGroupSummary,
  sortMode: ConnectionGroupSortMode
): number {
  switch (sortMode) {
    case "speed":
      return (
        b.totalSpeed - a.totalSpeed ||
        b.totalTraffic - a.totalTraffic ||
        b.connectionCount - a.connectionCount ||
        a.label.localeCompare(b.label)
      );
    case "download":
      return (
        b.download - a.download ||
        b.totalTraffic - a.totalTraffic ||
        a.label.localeCompare(b.label)
      );
    case "upload":
      return (
        b.upload - a.upload ||
        b.totalTraffic - a.totalTraffic ||
        a.label.localeCompare(b.label)
      );
    case "count":
      return (
        b.connectionCount - a.connectionCount ||
        b.totalTraffic - a.totalTraffic ||
        a.label.localeCompare(b.label)
      );
    case "name":
      if (a.isUnknown !== b.isUnknown) {
        return a.isUnknown ? 1 : -1;
      }
      return a.label.localeCompare(b.label) || b.totalTraffic - a.totalTraffic;
    case "total":
    default:
      return (
        b.totalTraffic - a.totalTraffic ||
        b.totalSpeed - a.totalSpeed ||
        b.connectionCount - a.connectionCount ||
        a.label.localeCompare(b.label)
      );
  }
}

export function buildConnectionGroups(
  connections: readonly ConnectionRecord[],
  mode: "app" | "domain",
  sortMode: ConnectionGroupSortMode,
  options?: { mergeSubdomains?: boolean }
): ConnectionGroupSummary[] {
  if (connections.length === 0) return [];

  const mergeSubdomains = mode === "domain" && Boolean(options?.mergeSubdomains);
  const buckets = new Map<string, GroupAccumulator>();

  let grandTotalTraffic = 0;
  let grandTotalSpeed = 0;

  for (const conn of connections) {
    const connTraffic = conn.download + conn.upload;
    const connSpeed = conn.downloadSpeed + conn.uploadSpeed;
    grandTotalTraffic += connTraffic;
    grandTotalSpeed += connSpeed;

    let key: string;
    let label: string;
    let isUnknown = false;
    let isIp = false;
    let processPath = "";
    let rawHostForSubdomain: string | null = null;

    if (mode === "app") {
      const name = (conn.processName ?? "").trim();
      if (name) {
        key = `app:${name.toLowerCase()}`;
        label = name;
        processPath = (conn.metadata.processPath ?? "").trim();
      } else {
        key = `app:${UNKNOWN_GROUP_KEY}`;
        label = "";
        isUnknown = true;
      }
    } else {
      const hostInfo = extractConnectionHost(conn);
      if (hostInfo) {
        isIp = hostInfo.isIp;
        rawHostForSubdomain = hostInfo.isIp ? null : hostInfo.value;
        const groupedHost =
          mergeSubdomains && !hostInfo.isIp
            ? (extractRootDomain(hostInfo.value) ?? hostInfo.value)
            : hostInfo.value;
        key = `domain:${groupedHost}`;
        label = groupedHost;
      } else {
        key = `domain:${UNKNOWN_GROUP_KEY}`;
        label = "";
        isUnknown = true;
      }
    }

    let acc = buckets.get(key);
    if (!acc) {
      acc = {
        key,
        kind: mode,
        label,
        isUnknown,
        isIp,
        processPath,
        connectionCount: 0,
        activeCount: 0,
        download: 0,
        upload: 0,
        downloadSpeed: 0,
        uploadSpeed: 0,
        chainTraffic: new Map<string, number>(),
        peerTraffic: new Map<string, number>(),
        subdomains: new Set<string>(),
        connections: []
      };
      buckets.set(key, acc);
    }

    if (!acc.processPath && processPath) {
      acc.processPath = processPath;
    }

    acc.connectionCount += 1;
    if (conn.active) {
      acc.activeCount += 1;
    }
    acc.download += conn.download;
    acc.upload += conn.upload;
    acc.downloadSpeed += conn.downloadSpeed;
    acc.uploadSpeed += conn.uploadSpeed;
    acc.connections.push(conn);

    if (conn.chainText) {
      addWeighted(acc.chainTraffic, conn.chainText, connTraffic);
    }

    if (mode === "app") {
      const hostInfo = extractConnectionHost(conn);
      if (hostInfo) {
        addWeighted(acc.peerTraffic, hostInfo.value, connTraffic);
      }
    } else {
      if (conn.processName) {
        addWeighted(acc.peerTraffic, conn.processName, connTraffic);
      }
      if (rawHostForSubdomain) {
        acc.subdomains.add(rawHostForSubdomain);
      }
    }
  }

  const summaries: ConnectionGroupSummary[] = [];
  for (const acc of buckets.values()) {
    const totalTraffic = acc.download + acc.upload;
    const totalSpeed = acc.downloadSpeed + acc.uploadSpeed;
    const trafficSharePercent =
      grandTotalTraffic > 0 ? Math.min(100, (totalTraffic / grandTotalTraffic) * 100) : 0;
    const speedSharePercent =
      grandTotalSpeed > 0 ? Math.min(100, (totalSpeed / grandTotalSpeed) * 100) : 0;

    const chainsInfo = topKeysByWeight(acc.chainTraffic, MAX_DISPLAY_CHAINS);
    const peersInfo = topKeysByWeight(acc.peerTraffic, MAX_DISPLAY_PEERS);

    let quickRuleTarget: QuickRuleTarget | null = null;
    if (!acc.isUnknown && acc.label) {
      if (acc.kind === "app") {
        quickRuleTarget = {
          ruleType: "process_name",
          value: acc.label,
          kind: "process"
        };
      } else if (acc.isIp) {
        const cidr = normalizeIpToCidr(acc.label);
        if (cidr) {
          quickRuleTarget = {
            ruleType: "ip_cidr",
            value: cidr,
            kind: "ip"
          };
        }
      } else {
        quickRuleTarget = {
          ruleType: "domain_suffix",
          value: acc.label,
          kind: "domain"
        };
      }
    }

    summaries.push({
      key: acc.key,
      kind: acc.kind,
      label: acc.label,
      isUnknown: acc.isUnknown,
      isIp: acc.isIp,
      processPath: acc.processPath,
      connectionCount: acc.connectionCount,
      activeCount: acc.activeCount,
      download: acc.download,
      upload: acc.upload,
      totalTraffic,
      downloadSpeed: acc.downloadSpeed,
      uploadSpeed: acc.uploadSpeed,
      totalSpeed,
      trafficSharePercent,
      speedSharePercent,
      chains: chainsInfo.top,
      extraChainsCount: chainsInfo.extra,
      peers: peersInfo.top,
      extraPeersCount: peersInfo.extra,
      subdomainsCount: acc.subdomains.size,
      connections: acc.connections.sort(compareGroupConnections),
      quickRuleTarget
    });
  }

  return summaries.sort((a, b) => compareGroups(a, b, sortMode));
}
