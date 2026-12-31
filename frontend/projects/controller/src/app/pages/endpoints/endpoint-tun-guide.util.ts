import type {
  ManagedEndpoint,
  ProfileEndpointDto
} from "src/app/core/service/endpoints.service";

export interface TunGuideState {
  proxySettingsLoaded: boolean;
  tunEnabled: boolean;
  hasActiveUserspaceEndpoint: boolean;
  dismissed: boolean;
}

export interface EditorTunHintState {
  proxySettingsLoaded: boolean;
  tunEnabled: boolean;
  endpointEnabled: boolean;
  systemInterface: boolean;
}

export function isUserspaceManagedEndpoint(endpoint: ManagedEndpoint): boolean {
  if (endpoint.endpointType === "tailscale") {
    return !endpoint.tailscale?.systemInterface;
  }
  if (endpoint.endpointType === "wireguard") {
    return !endpoint.wireguard?.system;
  }
  return true;
}

export function hasActiveUserspaceEndpoints(
  managed: readonly ManagedEndpoint[],
  profile: readonly ProfileEndpointDto[]
): boolean {
  const managedUserspace = managed.some(
    (ep) => ep.enabled && isUserspaceManagedEndpoint(ep)
  );
  if (managedUserspace) {
    return true;
  }
  return profile.some((ep) => !ep.overriddenByManaged && !ep.systemInterface);
}

export function shouldShowTunGuide(state: TunGuideState): boolean {
  return (
    state.proxySettingsLoaded &&
    !state.tunEnabled &&
    state.hasActiveUserspaceEndpoint &&
    !state.dismissed
  );
}

export function shouldShowEditorTunHint(state: EditorTunHintState): boolean {
  return (
    state.proxySettingsLoaded &&
    !state.tunEnabled &&
    state.endpointEnabled &&
    !state.systemInterface
  );
}
