import { describe, expect, it } from "vitest";
import {
  CustomHostEntry,
  formatCustomHostsAsText,
  mergeCustomHostEntries,
  normalizeHostDomainInput,
  splitIpListInput
} from "./custom-hosts.service";

describe("custom-hosts helpers", () => {
  it("normalizes domain input and deduplicates IP lists", () => {
    expect(normalizeHostDomainInput("  GitLab.Corp.Local. ")).toBe("gitlab.corp.local");
    expect(splitIpListInput("100.64.0.12, fd7a::12; 100.64.0.12\n10.0.0.5")).toEqual([
      "100.64.0.12",
      "fd7a::12",
      "10.0.0.5"
    ]);
  });

  it("merges imported host entries by domain without losing existing IDs", () => {
    const existing: CustomHostEntry[] = [
      {
        id: "host-1",
        enabled: true,
        domain: "gitlab.corp.local",
        ips: ["100.64.0.12"],
        remark: "Office"
      }
    ];
    const incoming: CustomHostEntry[] = [
      {
        id: "host-new-1",
        enabled: true,
        domain: "GitLab.Corp.Local",
        ips: ["100.64.0.12", "fd7a::12"],
        remark: "Imported"
      },
      {
        id: "host-new-2",
        enabled: true,
        domain: "db.internal",
        ips: ["10.10.0.5"],
        remark: "DB"
      }
    ];

    const merged = mergeCustomHostEntries(existing, incoming);
    expect(merged).toHaveLength(2);
    expect(merged[0].id).toBe("host-1");
    expect(merged[0].ips).toEqual(["100.64.0.12", "fd7a::12"]);
    expect(merged[0].remark).toBe("Office");
    expect(merged[1].domain).toBe("db.internal");
    expect(merged[1].ips).toEqual(["10.10.0.5"]);
  });

  it("formats enabled and disabled custom host entries as standard hosts text", () => {
    const text = formatCustomHostsAsText([
      {
        id: "1",
        enabled: true,
        domain: "gitlab.internal",
        ips: ["100.64.0.12", "fd7a::12"],
        remark: "GitLab"
      },
      {
        id: "2",
        enabled: false,
        domain: "old.internal",
        ips: ["10.0.0.9"],
        remark: ""
      }
    ]);

    expect(text).toBe(
      [
        "100.64.0.12 gitlab.internal # GitLab",
        "fd7a::12 gitlab.internal # GitLab",
        "# 10.0.0.9 old.internal"
      ].join("\n")
    );
  });
});
