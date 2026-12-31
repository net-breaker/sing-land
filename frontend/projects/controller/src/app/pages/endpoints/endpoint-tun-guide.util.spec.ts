import {
  ManagedEndpoint,
  ProfileEndpointDto,
  createDefaultTailscaleConfig,
  createDefaultWireGuardConfig
} from "src/app/core/service/endpoints.service";
import {
  hasActiveUserspaceEndpoints,
  isUserspaceManagedEndpoint,
  shouldShowEditorTunHint,
  shouldShowTunGuide
} from "./endpoint-tun-guide.util";

function makeTailscaleEndpoint(overrides?: {
  enabled?: boolean;
  systemInterface?: boolean;
}): ManagedEndpoint {
  const ts = createDefaultTailscaleConfig();
  ts.systemInterface = overrides?.systemInterface ?? false;
  return {
    id: "ep-ts-1",
    enabled: overrides?.enabled ?? true,
    tag: "ts-home",
    endpointType: "tailscale",
    remark: "",
    detour: "",
    autoRoute: true,
    routeCidrs: ["100.64.0.0/10"],
    tailscale: ts
  };
}

function makeWireGuardEndpoint(overrides?: {
  enabled?: boolean;
  system?: boolean;
}): ManagedEndpoint {
  const wg = createDefaultWireGuardConfig();
  wg.system = overrides?.system ?? false;
  return {
    id: "ep-wg-1",
    enabled: overrides?.enabled ?? true,
    tag: "wg-office",
    endpointType: "wireguard",
    remark: "",
    detour: "",
    autoRoute: true,
    routeCidrs: ["10.10.0.0/16"],
    wireguard: wg
  };
}

function makeProfileEndpoint(overrides?: Partial<ProfileEndpointDto>): ProfileEndpointDto {
  return {
    tag: "ts-profile",
    endpointType: "tailscale",
    systemInterface: false,
    detour: "",
    addresses: [],
    peersCount: 0,
    primaryPeer: "",
    controlUrl: "",
    hostname: "",
    acceptRoutes: true,
    exitNode: "",
    overriddenByManaged: false,
    ...overrides
  };
}

describe("endpoint-tun-guide.util", () => {
  describe("isUserspaceManagedEndpoint", () => {
    it("identifies userspace vs system interface Tailscale endpoints", () => {
      expect(isUserspaceManagedEndpoint(makeTailscaleEndpoint({ systemInterface: false }))).toBe(
        true
      );
      expect(isUserspaceManagedEndpoint(makeTailscaleEndpoint({ systemInterface: true }))).toBe(
        false
      );
    });

    it("identifies userspace vs system interface WireGuard endpoints", () => {
      expect(isUserspaceManagedEndpoint(makeWireGuardEndpoint({ system: false }))).toBe(true);
      expect(isUserspaceManagedEndpoint(makeWireGuardEndpoint({ system: true }))).toBe(false);
    });
  });

  describe("hasActiveUserspaceEndpoints", () => {
    it("returns false when there are no endpoints or all are disabled", () => {
      expect(hasActiveUserspaceEndpoints([], [])).toBe(false);
      expect(
        hasActiveUserspaceEndpoints([makeTailscaleEndpoint({ enabled: false })], [])
      ).toBe(false);
    });

    it("returns false when active endpoints all use system interfaces", () => {
      expect(
        hasActiveUserspaceEndpoints(
          [
            makeTailscaleEndpoint({ systemInterface: true }),
            makeWireGuardEndpoint({ system: true })
          ],
          [makeProfileEndpoint({ systemInterface: true })]
        )
      ).toBe(false);
    });

    it("returns true when an enabled managed userspace endpoint exists", () => {
      expect(hasActiveUserspaceEndpoints([makeTailscaleEndpoint()], [])).toBe(true);
      expect(hasActiveUserspaceEndpoints([makeWireGuardEndpoint()], [])).toBe(true);
    });

    it("returns true for non-overridden profile userspace endpoints and ignores overridden ones", () => {
      expect(hasActiveUserspaceEndpoints([], [makeProfileEndpoint()])).toBe(true);
      expect(
        hasActiveUserspaceEndpoints([], [makeProfileEndpoint({ overriddenByManaged: true })])
      ).toBe(false);
    });
  });

  describe("shouldShowTunGuide", () => {
    it("shows only when settings are loaded, TUN is off, active userspace endpoint exists, and not dismissed", () => {
      expect(
        shouldShowTunGuide({
          proxySettingsLoaded: true,
          tunEnabled: false,
          hasActiveUserspaceEndpoint: true,
          dismissed: false
        })
      ).toBe(true);
    });

    it("hides when proxy settings are not loaded yet to prevent initial flash", () => {
      expect(
        shouldShowTunGuide({
          proxySettingsLoaded: false,
          tunEnabled: false,
          hasActiveUserspaceEndpoint: true,
          dismissed: false
        })
      ).toBe(false);
    });

    it("hides when TUN is enabled, no active userspace endpoint exists, or dismissed", () => {
      expect(
        shouldShowTunGuide({
          proxySettingsLoaded: true,
          tunEnabled: true,
          hasActiveUserspaceEndpoint: true,
          dismissed: false
        })
      ).toBe(false);

      expect(
        shouldShowTunGuide({
          proxySettingsLoaded: true,
          tunEnabled: false,
          hasActiveUserspaceEndpoint: false,
          dismissed: false
        })
      ).toBe(false);

      expect(
        shouldShowTunGuide({
          proxySettingsLoaded: true,
          tunEnabled: false,
          hasActiveUserspaceEndpoint: true,
          dismissed: true
        })
      ).toBe(false);
    });
  });

  describe("shouldShowEditorTunHint", () => {
    it("shows only for enabled userspace drafts when settings are loaded and TUN is off", () => {
      expect(
        shouldShowEditorTunHint({
          proxySettingsLoaded: true,
          tunEnabled: false,
          endpointEnabled: true,
          systemInterface: false
        })
      ).toBe(true);

      expect(
        shouldShowEditorTunHint({
          proxySettingsLoaded: false,
          tunEnabled: false,
          endpointEnabled: true,
          systemInterface: false
        })
      ).toBe(false);

      expect(
        shouldShowEditorTunHint({
          proxySettingsLoaded: true,
          tunEnabled: true,
          endpointEnabled: true,
          systemInterface: false
        })
      ).toBe(false);

      expect(
        shouldShowEditorTunHint({
          proxySettingsLoaded: true,
          tunEnabled: false,
          endpointEnabled: false,
          systemInterface: false
        })
      ).toBe(false);

      expect(
        shouldShowEditorTunHint({
          proxySettingsLoaded: true,
          tunEnabled: false,
          endpointEnabled: true,
          systemInterface: true
        })
      ).toBe(false);
    });
  });
});
