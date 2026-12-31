import { ConnectionRecord } from "src/app/core/service/connections.service";
import {
  buildConnectionGroups,
  mergeActiveAndClosedConnections
} from "./connection-group.util";

function makeConn(
  id: string,
  opts: {
    host?: string;
    destIp?: string;
    processName?: string;
    processPath?: string;
    download?: number;
    upload?: number;
    downloadSpeed?: number;
    uploadSpeed?: number;
    chainText?: string;
    active?: boolean;
    startMs?: number;
  }
): ConnectionRecord {
  const host = opts.host ?? "";
  const destIp = opts.destIp ?? "1.2.3.4";
  const processName = opts.processName ?? "";
  const processPath = opts.processPath ?? processName;
  return {
    id,
    metadata: {
      network: "tcp",
      type: "tun",
      sourceIP: "172.19.0.1",
      sourcePort: "50000",
      destinationIP: destIp,
      destinationPort: "443",
      host,
      dnsMode: "normal",
      processPath,
      specialProxy: ""
    },
    upload: opts.upload ?? 0,
    download: opts.download ?? 0,
    uploadSpeed: opts.uploadSpeed ?? 0,
    downloadSpeed: opts.downloadSpeed ?? 0,
    start: "2026-12-31T00:00:00Z",
    startMs: opts.startMs ?? 1700000000000,
    chains: [],
    displayChains: [],
    chainText: opts.chainText ?? "Proxy → HK-01",
    rule: "",
    rulePayload: "",
    ruleText: "",
    hostDisplay: host ? `${host}:443` : `${destIp}:443`,
    destinationDisplay: `${destIp}:443`,
    sourceDisplay: "172.19.0.1:50000",
    processName,
    network: "TCP",
    inboundType: "tun",
    active: opts.active ?? true
  };
}

describe("connection-group.util", () => {
  describe("mergeActiveAndClosedConnections", () => {
    it("merges active and closed lists with active connections taking precedence", () => {
      const a1 = makeConn("1", { active: true, download: 500 });
      const a2 = makeConn("2", { active: true, download: 100 });
      const c1Dup = makeConn("1", { active: false, download: 400 });
      const c3 = makeConn("3", { active: false, download: 900 });

      const merged = mergeActiveAndClosedConnections([a1, a2], [c1Dup, c3]);
      expect(merged.map((c) => c.id)).toEqual(["1", "2", "3"]);
      expect(merged[0].active).toBe(true);
      expect(merged[0].download).toBe(500);
    });
  });

  describe("buildConnectionGroups (app mode)", () => {
    it("aggregates traffic, speed, shares, peers, and places empty process into unknown bucket", () => {
      const connections = [
        makeConn("1", {
          host: "rr1.googlevideo.com",
          processName: "chrome.exe",
          processPath: "C:\\Chrome\\chrome.exe",
          download: 700,
          upload: 100,
          downloadSpeed: 50,
          uploadSpeed: 10
        }),
        makeConn("2", {
          host: "github.com",
          processName: "Chrome.exe",
          processPath: "C:\\Chrome\\chrome.exe",
          download: 100,
          upload: 0,
          downloadSpeed: 20,
          uploadSpeed: 0
        }),
        makeConn("3", {
          host: "update.example.com",
          processName: "",
          download: 100,
          upload: 0,
          downloadSpeed: 30,
          uploadSpeed: 0,
          active: false
        })
      ];

      const groups = buildConnectionGroups(connections, "app", "total");
      expect(groups).toHaveLength(2);

      const chrome = groups[0];
      expect(chrome.label).toBe("chrome.exe");
      expect(chrome.isUnknown).toBe(false);
      expect(chrome.connectionCount).toBe(2);
      expect(chrome.activeCount).toBe(2);
      expect(chrome.totalTraffic).toBe(900);
      expect(chrome.totalSpeed).toBe(80);
      expect(chrome.trafficSharePercent).toBeCloseTo(90, 5);
      expect(chrome.speedSharePercent).toBeCloseTo(72.727, 2);
      expect(chrome.peers).toEqual(["rr1.googlevideo.com", "github.com"]);
      expect(chrome.quickRuleTarget).toEqual({
        ruleType: "process_name",
        value: "chrome.exe",
        kind: "process"
      });

      const unknown = groups[1];
      expect(unknown.isUnknown).toBe(true);
      expect(unknown.quickRuleTarget).toBeNull();
      expect(unknown.trafficSharePercent).toBeCloseTo(10, 5);
    });
  });

  describe("buildConnectionGroups (domain mode)", () => {
    it("groups by exact host by default and merges subdomains when mergeSubdomains is enabled", () => {
      const connections = [
        makeConn("1", { host: "rr1.googlevideo.com", processName: "chrome.exe", download: 400 }),
        makeConn("2", { host: "rr2.googlevideo.com", processName: "chrome.exe", download: 300 }),
        makeConn("3", { host: "", destIp: "8.8.8.8", processName: "dns.exe", download: 300 })
      ];

      const exact = buildConnectionGroups(connections, "domain", "total", {
        mergeSubdomains: false
      });
      expect(exact.map((g) => g.label)).toEqual([
        "rr1.googlevideo.com",
        "8.8.8.8",
        "rr2.googlevideo.com"
      ]);
      expect(exact[1].isIp).toBe(true);
      expect(exact[1].quickRuleTarget).toEqual({
        ruleType: "ip_cidr",
        value: "8.8.8.8/32",
        kind: "ip"
      });

      const merged = buildConnectionGroups(connections, "domain", "total", {
        mergeSubdomains: true
      });
      expect(merged).toHaveLength(2);
      expect(merged[0].label).toBe("googlevideo.com");
      expect(merged[0].totalTraffic).toBe(700);
      expect(merged[0].subdomainsCount).toBe(2);
      expect(merged[0].quickRuleTarget).toEqual({
        ruleType: "domain_suffix",
        value: "googlevideo.com",
        kind: "domain"
      });
    });

    it("supports sorting by count, speed, upload, and name", () => {
      const connections = [
        makeConn("1", { host: "b.com", download: 100, upload: 500, downloadSpeed: 10 }),
        makeConn("2", { host: "a.com", download: 50, upload: 10, downloadSpeed: 200 }),
        makeConn("3", { host: "a.com", download: 50, upload: 10, downloadSpeed: 100 })
      ];

      expect(buildConnectionGroups(connections, "domain", "count").map((g) => g.label)).toEqual([
        "a.com",
        "b.com"
      ]);
      expect(buildConnectionGroups(connections, "domain", "speed").map((g) => g.label)).toEqual([
        "a.com",
        "b.com"
      ]);
      expect(buildConnectionGroups(connections, "domain", "upload").map((g) => g.label)).toEqual([
        "b.com",
        "a.com"
      ]);
      expect(buildConnectionGroups(connections, "domain", "name").map((g) => g.label)).toEqual([
        "a.com",
        "b.com"
      ]);
    });
  });
});
