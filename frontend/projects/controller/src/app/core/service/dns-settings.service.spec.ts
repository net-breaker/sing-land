import { describe, expect, it } from "vitest";
import {
  DEFAULT_DNS_SETTINGS,
  areDnsSettingsEqual,
  cloneDnsSettings,
  isDnsSettingsValid,
  isValidDnsUpstreamUrl
} from "./dns-settings.service";

describe("dns-settings helpers", () => {
  it("validates supported DoH/DoT/DoQ/H3/UDP/TCP upstream URLs", () => {
    expect(isValidDnsUpstreamUrl("https://1.1.1.1/dns-query")).toBe(true);
    expect(isValidDnsUpstreamUrl("https://dns.google:8443/dns-query")).toBe(true);
    expect(isValidDnsUpstreamUrl("h3://dns.alidns.com/dns-query")).toBe(true);
    expect(isValidDnsUpstreamUrl("tls://8.8.8.8:853")).toBe(true);
    expect(isValidDnsUpstreamUrl("quic://dns.adguard-dns.com:853")).toBe(true);
    expect(isValidDnsUpstreamUrl("udp://223.5.5.5:53")).toBe(true);
    expect(isValidDnsUpstreamUrl("tcp://223.5.5.5")).toBe(true);

    expect(isValidDnsUpstreamUrl("")).toBe(false);
    expect(isValidDnsUpstreamUrl("1.1.1.1")).toBe(false);
    expect(isValidDnsUpstreamUrl("http://1.1.1.1/dns-query")).toBe(false);
    expect(isValidDnsUpstreamUrl("tls://8.8.8.8/dns-query")).toBe(false);
    expect(isValidDnsUpstreamUrl("https://user:pass@1.1.1.1/dns-query")).toBe(false);
    expect(isValidDnsUpstreamUrl("https://1.1.1.1 /dns-query")).toBe(false);
  });

  it("validates DnsSettings combinations", () => {
    expect(isDnsSettingsValid(DEFAULT_DNS_SETTINGS)).toBe(true);

    // Disabled custom upstream ignores draft server fields
    expect(
      isDnsSettingsValid({
        ...DEFAULT_DNS_SETTINGS,
        customUpstreamEnabled: false,
        remoteServer: "not-a-url"
      })
    ).toBe(true);

    // Enabled custom upstream requires at least one valid server
    expect(
      isDnsSettingsValid({
        ...DEFAULT_DNS_SETTINGS,
        customUpstreamEnabled: true,
        remoteServer: "",
        directServer: ""
      })
    ).toBe(false);

    expect(
      isDnsSettingsValid({
        ...DEFAULT_DNS_SETTINGS,
        customUpstreamEnabled: true,
        remoteServer: "https://1.1.1.1/dns-query",
        directServer: ""
      })
    ).toBe(true);

    expect(
      isDnsSettingsValid({
        ...DEFAULT_DNS_SETTINGS,
        customUpstreamEnabled: true,
        remoteServer: "https://1.1.1.1/dns-query",
        directServer: "bad-url"
      })
    ).toBe(false);
  });

  it("clones and compares DnsSettings safely", () => {
    const cloned = cloneDnsSettings({
      disableIpv6: true,
      disableCache: false,
      fakeipMode: "enabled",
      customUpstreamEnabled: true,
      remoteServer: "  https://1.1.1.1/dns-query ",
      directServer: " https://dns.alidns.com/dns-query "
    });

    expect(cloned.remoteServer).toBe("https://1.1.1.1/dns-query");
    expect(cloned.directServer).toBe("https://dns.alidns.com/dns-query");
    expect(
      areDnsSettingsEqual(cloned, {
        ...cloned,
        remoteServer: "https://1.1.1.1/dns-query  "
      })
    ).toBe(true);
    expect(areDnsSettingsEqual(cloned, DEFAULT_DNS_SETTINGS)).toBe(false);
  });
});
