export const en = {
  common: {
    confirm: "Confirm",
    cancel: "Cancel",
    close: "Close",
    add: "Add",
    update: "Update",
    edit: "Edit",
    delete: "Delete",
    export: "Export",
    clear: "Clear",
    loading: "Loading",
    error: "Error",
    unknown: "Unknown",
    language: "Language"
  },
  nav: {
    ariaLabel: "Main navigation",
    home: "Home",
    nodes: "Nodes",
    rules: "Rules",
    connections: "Connections",
    logs: "Logs",
    endpoints: "Endpoints",
    settings: "Settings",
    singboxStart: "Start sing-box",
    singboxStop: "Stop sing-box",
    singboxNoProfile: "Select a profile first",
    singboxStartFailed: "Failed to start sing-box",
    singboxStopFailed: "Failed to stop sing-box"
  },
  window: {
    minimize: "Minimize",
    maximize: "Maximize",
    restore: "Restore",
    close: "Close"
  },
  home: {
    title: "Home",
    status: {
      running: "Running",
      starting: "Starting...",
      restarting: "Restarting...",
      stopping: "Stopping...",
      stopped: "Stopped"
    },
    traffic: {
      title: "Real-time Traffic",
      ariaLabel: "Real-time download and upload speed chart",
      idle: "Idle",
      idleHint: "Start sing-box to monitor live traffic"
    },
    metrics: {
      downloadTotal: "Total Download",
      uploadTotal: "Total Upload",
      activeConnections: "Active Connections",
      viewConnections: "View connections",
      memory: "Memory Usage",
      coreMemory: "sing-box core"
    },
    settings: {
      title: "Quick Proxy Settings",
      systemProxyShort: "Route OS traffic via local proxy",
      tunShort: "Capture all traffic via virtual interface",
      portShort: "Local HTTP & SOCKS port",
      allowLanShort: "Allow devices on LAN to connect"
    },
    profiles: {
      title: "Profiles"
    }
  },
  profiles: {
    title: "Profiles",
    actions: {
      add: "Add"
    },
    status: {
      importing: "Importing...",
      updating: "Updating..."
    },
    drop: {
      title: "Drop configuration files here",
      hint: "Release to import sing-box or auto-convert clash configs"
    },
    empty: {
      title: "No profiles yet",
      hint: "Drop sing-box or clash config files here, or add a local file or subscription below.",
      add: "Add profile"
    },
    item: {
      active: "Active",
      options: "Profile options",
      clashBadge: "Clash",
      clashConvertedTooltip: "Converted from Clash YAML",
      dragToReorder: "Drag to reorder"
    },
    menu: {
      rename: "Rename",
      openInEditor: "Open in Editor",
      delete: "Delete"
    },
    renameModal: {
      title: "Rename profile"
    },
    deleteModal: {
      title: "Delete profile",
      subtitle: "This action removes the profile and its stored file.",
      confirmPrefix: "Are you sure you want to delete ",
      confirmSuffix: "?"
    },
    form: {
      name: "Name",
      namePlaceholder: "My profile",
      errorNameExists: "Name already exists",
      errorNameRequired: "Please enter a profile name"
    },
    subscription: {
      badge: "Remote",
      addAction: "Import URL",
      addTitle: "Import subscription",
      editTitle: "Subscription settings",
      deepLinkSubtitle: "Opened from a browser link. Review the URL before importing.",
      importAction: "Import",
      importingStatus: "Downloading and converting subscription...",
      urlLabel: "Subscription URL",
      urlPlaceholder: "https://example.com/subscription",
      namePlaceholderOptional: "Optional (auto-detected if empty)",
      autoUpdateLabel: "Auto update",
      autoUpdateHint: "Periodically refresh this subscription in the background",
      intervalLabel: "Update interval",
      hoursUnit: "hours",
      updateNow: "Update subscription",
      editSettings: "Subscription settings",
      expireLabel: "Expires {{date}}",
      errorUrlRequired: "Please enter a subscription URL",
      errorInvalidUrl: "URL must start with http:// or https://",
      errorIntervalRange: "Interval must be between 1 and 720 hours",
      importSuccessTitle: "Subscription imported",
      updateSuccessTitle: "Subscription updated",
      updateFailedTitle: "Subscription update failed"
    },
    notify: {
      openEditorFailed: "Open editor failed",
      deleteFailed: "Delete profile failed",
      changeFailed: "Change profile failed",
      hotReloadFailed: "Profile hot reload failed",
      addProfileFailed: "Add profile failed",
      clashConvertedTitle: "Clash config converted",
      clashConvertedBody: "{{name}} was converted to sing-box JSON.",
      clashConvertedWithWarnings: "{{name}} converted ({{count}} incompatible items skipped).",
      privilegeRequiredTitle: "Administrator permission required",
      privilegeRequiredBody:
        "This profile uses TUN or privileged network features. Please approve the system permission prompt to activate it."
    },
    error: {
      profileNotFound: "Profile not found",
      fileNotFound: "File not found"
    }
  },
  nodes: {
    title: "Nodes",
    searchPlaceholder: "Search nodes...",
    selected: "Selected",
    countOne: "{{count}} node",
    countOther: "{{count}} nodes",
    tabs: {
      ariaLabel: "Nodes view",
      runtime: "Node Selection",
      config: "Node Config"
    },
    actions: {
      testAll: "Test all",
      test: "Test",
      testGroup: "Test group latency",
      testNode: "Test node latency",
      refresh: "Refresh",
      retry: "Retry",
      addNode: "Add Node",
      openEditor: "Open Editor",
      editConfig: "Edit node config",
      locateInEditor: "Locate in editor",
      duplicate: "Duplicate"
    },
    sort: {
      ariaLabel: "Sort nodes",
      default: "Default",
      latency: "Latency"
    },
    mode: {
      ariaLabel: "Proxy routing mode",
      rule: "Rule",
      global: "Global",
      direct: "Direct",
      directNotice: "Direct mode is active. All traffic bypasses proxy nodes and connects directly.",
      globalBadge: "Global"
    },
    delay: {
      timeout: "Timeout"
    },
    config: {
      applying: "Saving...",
      saved: "Saved",
      searchPlaceholder: "Search node tag, protocol, server, or group...",
      filterAriaLabel: "Filter node category",
      filterAll: "All",
      filterProxy: "Proxies",
      filterGroup: "Groups",
      filterBuiltin: "Built-in",
      noProfileTitle: "No profile selected",
      noProfileHint: "Select or import a profile on the Home page to manage node configurations.",
      loadErrorTitle: "Failed to load node configurations",
      emptyTitle: "No outbounds configured",
      emptyHint: "Add a proxy node or outbound group to the active profile.",
      remoteWarning: "This is a remote subscription profile. Manual edits may be overwritten on the next subscription update."
    },
    editor: {
      addTitle: "Add Node",
      editTitle: "Edit Node",
      addSubtitle: "Add an outbound node or group to the active profile.",
      modeAriaLabel: "Edit mode",
      modeForm: "Form",
      modeJson: "Raw JSON",
      formatJson: "Format JSON",
      openExternal: "Locate in Editor",
      typeLabel: "Protocol / Type",
      tagLabel: "Tag",
      tagPlaceholder: "e.g. Tokyo-01",
      sectionServer: "Server & Credentials",
      serverLabel: "Server",
      portLabel: "Port",
      securityLabel: "Security",
      methodLabel: "Cipher Method",
      passwordLabel: "Password",
      usernameLabel: "Username",
      congestionLabel: "Congestion Control",
      showSecret: "Show password",
      hideSecret: "Hide password",
      tlsDesc: "Enable TLS encryption for this outbound.",
      tlsInsecureLabel: "Allow insecure",
      tlsInsecureDesc: "Skip TLS server certificate verification.",
      sectionTransport: "Transport",
      transportTypeLabel: "Transport Protocol",
      transportNone: "None (TCP)",
      groupMembersLabel: "Group Members",
      selectAllProxies: "Select all proxies",
      searchMembersPlaceholder: "Filter members...",
      defaultMemberLabel: "Default Selection",
      defaultAuto: "First member (default)",
      testUrlLabel: "Test URL",
      intervalLabel: "Test Interval",
      toleranceLabel: "Tolerance (ms)",
      sectionRouting: "Routing & Groups",
      detourLabel: "Detour (Upstream Outbound)",
      detourNone: "None (Direct)",
      joinGroupsLabel: "Include in Groups",
      joinGroupsHint: "Select which outbound groups should include this node.",
      preserveAdvancedHint: "Advanced fields (Reality, uTLS, Multiplex, Obfs, etc.) are preserved automatically and can be edited under Raw JSON.",
      jsonHint: "Edit the raw sing-box outbound JSON object directly. Saving updates the active profile and reloads sing-box.",
      typeGroupSelector: "Manual Group",
      typeGroupUrltest: "Auto Select",
      typeBuiltinDirect: "Direct",
      typeBuiltinBlock: "Block",
      errors: {
        tagRequired: "Please enter a node tag.",
        tagExists: "An outbound with this tag already exists.",
        typeRequired: "Please select a protocol type.",
        serverRequired: "Please enter a server address.",
        invalidPort: "Port must be an integer between 1 and 65535.",
        uuidRequired: "Please enter a UUID.",
        passwordRequired: "Please enter a password.",
        groupMembersRequired: "Please select at least one member for this group.",
        groupSelfRef: "A group cannot include itself as a member.",
        jsonMustBeObject: "Outbound configuration must be a JSON object.",
        invalidJson: "Invalid JSON: {{message}}"
      }
    },
    deleteModal: {
      title: "Delete Outbound",
      subtitle: "This removes the outbound from the active profile and cleans up group references.",
      confirmPrefix: "Are you sure you want to delete ",
      confirmSuffix: "?"
    },
    empty: {
      stoppedTitle: "Proxy service is not running",
      stoppedHint: "Select and activate a profile on the Home page first.",
      goHome: "Go to Home",
      connectingTitle: "Connecting to sing-box...",
      connectingHint: "Loading proxy groups and available nodes.",
      errorTitle: "Unable to load nodes",
      errorHint: "Could not reach the sing-box Clash API controller.",
      noGroupsTitle: "No selectable node groups",
      noGroupsHint: "The active profile does not define any selector or urltest outbound groups.",
      noSearchResultsTitle: "No matching nodes",
      noSearchResultsHint: "Try adjusting or clearing your search keyword."
    },
    notify: {
      selectFailed: "Switch node failed",
      delayFailed: "Latency test failed",
      modeSwitchFailed: "Switch proxy mode failed",
      deleteFailed: "Delete outbound failed"
    }
  },
  rules: {
    title: "Rules",
    searchPlaceholder: {
      active: "Search rule condition, type, or target...",
      custom: "Search custom rule value, target, or note...",
      ruleSets: "Search rule set tag, URL, or path..."
    },
    tabs: {
      ariaLabel: "Rules view",
      active: "Active Rules",
      custom: "Custom Rules",
      ruleSets: "Rule Sets"
    },
    stats: {
      activeRules: "Active Rules",
      customRules: "Custom Rules",
      ruleSets: "Rule Sets",
      finalPrefix: "Final: {{target}}"
    },
    filter: {
      targetAriaLabel: "Filter by target",
      allTargets: "All targets",
      ruleSetTypeAriaLabel: "Filter by rule set type",
      allTypes: "All types"
    },
    actions: {
      add: "Add rule",
      refresh: "Refresh",
      retry: "Retry",
      edit: "Edit",
      delete: "Delete",
      moveUp: "Move up",
      moveDown: "Move down",
      toggleEnable: "Toggle rule enabled",
      copy: "Copy",
      copied: "Copied",
      applying: "Applying...",
      saved: "Applied"
    },
    types: {
      domain: "Domain",
      domain_suffix: "Domain Suffix",
      domain_keyword: "Domain Keyword",
      domain_regex: "Domain Regex",
      ip_cidr: "IP CIDR",
      source_ip_cidr: "Source IP CIDR",
      port: "Port",
      process_name: "Process Name",
      process_path: "Process Path",
      rule_set: "Rule Set"
    },
    ruleAction: {
      route: "Route",
      reject: "Reject"
    },
    badges: {
      final: "FINAL",
      invert: "Invert",
      disabled: "Disabled",
      missingTarget: "Target not in profile",
      builtinGeoip: "Built-in GeoIP",
      builtinGeosite: "Built-in Geosite",
      inlineRulesCount: "{{count}} rules",
      noCondition: "Match all"
    },
    ruleSetTypes: {
      remote: "Remote",
      local: "Local",
      inline: "Inline"
    },
    form: {
      addTitle: "Add custom rule",
      editTitle: "Edit custom rule",
      subtitle: "Injected before profile rules when running in Rule mode without editing the profile file.",
      typeLabel: "Match type",
      valueLabel: "Match value",
      valueTip: "Separate multiple entries with commas.",
      actionLabel: "Action",
      outboundLabel: "Target outbound",
      outboundPlaceholder: "e.g. direct, Proxy",
      outboundCustomOption: "Custom tag...",
      invertLabel: "Invert match",
      invertDesc: "Match traffic that does NOT satisfy this condition",
      enabledLabel: "Enable rule",
      remarkLabel: "Note (optional)",
      remarkPlaceholder: "e.g. Work domains direct",
      placeholders: {
        domain: "example.com, api.example.com",
        domain_suffix: "google.com, github.com",
        domain_keyword: "openai, anthropic",
        domain_regex: "^ads\\..*\\.example\\.com$",
        ip_cidr: "1.1.1.1/32, 10.0.0.0/8",
        source_ip_cidr: "192.168.1.0/24",
        port: "443, 8443",
        process_name: "chrome.exe, curl",
        process_path: "C:\\Program Files\\App\\app.exe",
        rule_set: "geosite-cn"
      },
      errors: {
        valueRequired: "Please enter at least one match value",
        invalidPort: "Ports must be integers between 1 and 65535",
        invalidCidr: "Enter valid IP or CIDR entries (e.g. 1.1.1.1 or 10.0.0.0/8)",
        invalidRegex: "Invalid regular expression syntax",
        outboundRequired: "Please choose or enter a target outbound"
      }
    },
    detail: {
      title: "Rule details",
      order: "Priority",
      type: "Rule Type",
      matcher: "Matcher",
      payload: "Condition",
      action: "Action",
      target: "Target",
      rawProxy: "Core Target"
    },
    empty: {
      stoppedTitle: "Proxy service is not running",
      stoppedHint: "Start sing-box from Home to inspect live active routing rules.",
      goHome: "Go to Home",
      connectingTitle: "Connecting to sing-box...",
      connectingHint: "Loading active routing rules from sing-box.",
      errorTitle: "Unable to load active rules",
      errorHint: "Could not reach the sing-box Clash API controller.",
      noActiveTitle: "No active routing rules",
      noActiveHint: "The active profile does not define any routing rules.",
      noCustomTitle: "No custom rules yet",
      noCustomHint: "Add custom rules to override routing for specific domains, IPs, ports, or processes without modifying your profile file.",
      noRuleSetsTitle: "No rule sets configured",
      noRuleSetsHint: "The active profile does not define any entries under route.rule_set.",
      noProfileTitle: "No active profile selected",
      noProfileHint: "Select a profile on the Home page to view its configured rule sets.",
      noSearchResultsTitle: "No matching results",
      noSearchResultsHint: "Try adjusting or clearing your filter or search keyword."
    },
    notify: {
      saveFailed: "Save custom rules failed",
      applyFailed: "Custom rules saved, but reload failed"
    }
  },
  connections: {
    title: "Connections",
    searchPlaceholder: "Search host, IP, rule, chain, or process...",
    tabs: {
      ariaLabel: "Connection status filter",
      active: "Active",
      closed: "Closed"
    },
    network: {
      ariaLabel: "Network protocol filter",
      all: "ALL",
      tcp: "TCP",
      udp: "UDP"
    },
    sort: {
      ariaLabel: "Sort connections",
      latest: "Latest",
      download: "Download",
      upload: "Upload",
      speed: "Speed",
      host: "Host"
    },
    stats: {
      active: "Active",
      upload: "Upload",
      download: "Download",
      paused: "Paused"
    },
    actions: {
      pause: "Pause",
      resume: "Resume",
      closeAll: "Close all",
      closeOne: "Close connection",
      clearClosed: "Clear",
      refresh: "Refresh",
      retry: "Retry",
      copy: "Copy",
      copied: "Copied"
    },
    status: {
      active: "Active",
      closed: "Closed"
    },
    detail: {
      title: "Connection details",
      id: "ID",
      status: "Status",
      host: "Host",
      destination: "Destination",
      source: "Source",
      network: "Network",
      inboundType: "Inbound",
      dnsMode: "DNS Mode",
      process: "Process",
      rule: "Rule",
      chain: "Proxy Chain",
      upload: "Upload",
      download: "Download",
      startTime: "Started",
      duration: "Duration"
    },
    empty: {
      stoppedTitle: "Proxy service is not running",
      stoppedHint: "Select and activate a profile on the Home page first.",
      goHome: "Go to Home",
      connectingTitle: "Connecting to sing-box...",
      connectingHint: "Loading live network connections.",
      errorTitle: "Unable to load connections",
      errorHint: "Could not reach the sing-box Clash API controller.",
      noActiveTitle: "No active connections",
      noActiveHint: "Live traffic routed through sing-box will appear here automatically.",
      noClosedTitle: "No closed connections",
      noClosedHint: "Connections that finish while this page is open are recorded here.",
      noSearchResultsTitle: "No matching connections",
      noSearchResultsHint: "Try adjusting or clearing your filter or search keyword."
    },
    notify: {
      closeFailed: "Close connection failed",
      closeAllFailed: "Close all connections failed"
    }
  },
  logs: {
    title: "Logs",
    entryCountOne: "{{count}} entry",
    entryCountOther: "{{count}} entries",
    filterAriaLabel: "Log level filter",
    levelAll: "ALL",
    emptyTitle: "No logs yet",
    emptyFilteredTitle: "No matching {{level}} logs",
    emptyHint: "Start or switch a profile to stream runtime logs here.",
    emptyFilteredHint: "Try selecting another level filter above.",
    exportDialogTitle: "Export logs",
    exportFilterName: "Log file",
    notify: {
      exportSuccessTitle: "Export logs success",
      exportSuccessBody: "Logs saved to {{path}}",
      exportFailed: "Export logs failed"
    }
  },
  settings: {
    title: "Settings",
    appDescription:
      "A lightweight desktop GUI for sing-box, built to keep profile switching, editing, and log monitoring fast and effortless.",
    actions: {
      resetDefaults: "Reset defaults",
      applying: "Applying...",
      saved: "Applied"
    },
    general: {
      title: "General",
      themeTitle: "Appearance",
      themeDesc: "Choose light mode, dark mode, or follow your system appearance",
      themeAriaLabel: "Appearance theme",
      themes: {
        system: "System",
        light: "Light",
        dark: "Dark"
      },
      languageTitle: "Language",
      languageDesc: "Choose the display language for Singland",
      followSystem: "Follow system ({{language}})",
      autostartTitle: "Launch at Startup",
      autostartDesc: "Automatically start Singland in the background when you sign in"
    },
    proxy: {
      title: "Proxy",
      modeTitle: "Proxy Mode",
      modeDesc: "Choose how traffic is routed: by profile rules, through a global proxy, or directly",
      modeAriaLabel: "Proxy routing mode",
      modes: {
        rule: "Rule",
        global: "Global",
        direct: "Direct"
      },
      portTitle: "Local Proxy Port",
      portDesc: "Port used for local HTTP and SOCKS proxy connections",
      portError: "Enter a port number between 1 and 65535",
      allowLanTitle: "Allow LAN",
      allowLanDesc: "Allow other devices on your local network to connect through the proxy port",
      systemProxyTitle: "System Proxy",
      systemProxyDesc: "Automatically configure the system proxy and bypass local and LAN addresses"
    },
    tun: {
      title: "TUN Mode",
      enabledTitle: "Enable TUN Mode",
      enabledDesc: "Route all system network traffic through a virtual network interface",
      stackTitle: "Network Stack",
      stackDesc: "Packet processing mode for the virtual network interface",
      stackAriaLabel: "TUN network stack",
      stacks: {
        mixed: "Mixed",
        system: "System",
        gvisor: "gVisor"
      },
      strictRouteTitle: "Strict Route",
      strictRouteDesc: "Prevent network traffic from bypassing the virtual network interface",
      mtuTitle: "MTU",
      mtuDesc: "Maximum transmission unit for the virtual network interface",
      mtuError: "Enter an MTU value between 1280 and 65535"
    },
    updates: {
      title: "Updates",
      autoCheckTitle: "Automatic Update Checks",
      autoCheckDesc: "Automatically check GitHub Releases for new versions on startup and periodically",
      autoDownloadTitle: "Download Updates Automatically",
      autoDownloadDesc: "Download verified updates in the background and prompt you before restarting",
      includePrereleaseTitle: "Include Pre-releases",
      includePrereleaseDesc: "Receive preview and alpha builds published as GitHub Pre-releases"
    },
    notify: {
      saveFailedTitle: "Failed to save settings",
      applyFailedTitle: "Settings saved, but failed to apply",
      autostartFailedTitle: "Failed to update startup setting",
      systemProxyFailedTitle: "Failed to toggle system proxy",
      updaterFailedTitle: "Failed to save update settings"
    }
  },
  endpoints: {
    title: "Endpoints",
    subtitle: "Native sing-box Tailscale & WireGuard mesh endpoints coexisting cleanly with proxy routing.",
    searchPlaceholder: "Search tag, peer, hostname, control URL, or note...",
    tabs: {
      ariaLabel: "Filter endpoints by type",
      all: "All",
      tailscale: "Tailscale",
      wireguard: "WireGuard"
    },
    stats: {
      active: "Active Endpoints",
      tailscale: "Tailscale",
      wireguard: "WireGuard"
    },
    actions: {
      addTailscale: "Add Tailscale",
      addWireGuard: "Add WireGuard",
      importWgConf: "Import .conf",
      refresh: "Refresh",
      edit: "Edit",
      delete: "Delete",
      resetState: "Reset Login",
      openAuthUrl: "Open Login Page",
      copyAuthUrl: "Copy Link",
      copied: "Copied",
      applying: "Applying...",
      saved: "Applied",
      generateKeypair: "Generate Keypair",
      addPeer: "Add Peer",
      removePeer: "Remove",
      openProfileEditor: "Edit in Profile"
    },
    badges: {
      managed: "Managed",
      profile: "Profile",
      overridden: "Overridden",
      disabled: "Disabled",
      userspace: "Userspace",
      systemInterface: "System NIC",
      magicDns: "MagicDNS",
      acceptRoutes: "Accept Routes",
      exitNode: "Exit Node",
      autoRoute: "Auto Route",
      needsAuth: "Login Required",
      connected: "Connected",
      error: "Error"
    },
    card: {
      controlUrl: "Control Server",
      hostname: "Hostname",
      addresses: "Local Address",
      peers: "Peers",
      peerCountOne: "1 peer",
      peerCountOther: "{{count}} peers",
      routeCidrs: "Routed CIDRs",
      detour: "Detour",
      mtu: "MTU",
      authBannerTitle: "Tailscale authentication required",
      authBannerHint: "Open the authorization URL in your browser to link this device to your tailnet.",
      overriddenHint: "Overridden by a managed endpoint with the same tag."
    },
    empty: {
      title: "No endpoints configured",
      hint: "Add a Tailscale or WireGuard endpoint to seamlessly connect to your tailnet or private VPN alongside sing-box proxy rules.",
      noMatchTitle: "No matching endpoints",
      noMatchHint: "Try clearing the search query or switching the type filter."
    },
    tunGuide: {
      title: "Enable TUN Mode to reach mesh endpoints",
      desc: "Active userspace endpoints run inside sing-box without creating a system NIC. Turn on TUN Mode so local apps can directly reach mesh CIDRs and MagicDNS without System Proxy.",
      descWithSystemProxy: "System Proxy bypasses most private/mesh IPs and does not cover SSH, RDP, or CLI tools. Turn on TUN Mode for full access to your active userspace endpoints.",
      enableAction: "Enable TUN Mode",
      enablingAction: "Enabling TUN...",
      openSettings: "TUN Settings",
      dismiss: "Dismiss for now"
    },
    form: {
      addTitle: "Add Endpoint",
      editTitle: "Edit Endpoint",
      subtitle: "Injected into sing-box runtime without modifying your profile file on disk.",
      typeLabel: "Endpoint Type",
      tagLabel: "Tag",
      tagPlaceholder: "e.g. ts-home or wg-office",
      remarkLabel: "Remark (optional)",
      remarkPlaceholder: "e.g. Home Lab Mesh",
      enabledLabel: "Enable endpoint",
      detourLabel: "Upstream Detour (optional)",
      detourNone: "Direct (no detour)",
      detourCustom: "Custom tag...",
      autoRouteLabel: "Auto-inject route rules",
      autoRouteDesc: "Automatically route matching CIDRs to this endpoint without editing profile rules.",
      routeCidrsLabel: "Route CIDRs",
      routeCidrsPlaceholder: "100.64.0.0/10, fd7a:115c:a1e0::/48",
      routeCidrsTip: "Comma-separated IPv4/IPv6 CIDR blocks routed through this endpoint.",
      tunHint: "TUN Mode is currently off: after saving this userspace endpoint, enable TUN Mode so local apps can directly reach mesh addresses and MagicDNS.",
      advancedTitle: "Advanced Options",
      tailscale: {
        sectionTitle: "Tailscale / Headscale Connection",
        controlUrlLabel: "Control Server URL",
        controlUrlPlaceholder: "https://controlplane.tailscale.com",
        controlUrlTip: "Leave default for official Tailscale, or enter your self-hosted Headscale URL.",
        authKeyLabel: "Auth Key (optional)",
        authKeyPlaceholder: "tskey-auth-...",
        authKeyTip: "Optional. Leave blank to authenticate interactively via the login link shown after starting sing-box.",
        hostnameLabel: "Device Hostname (optional)",
        hostnamePlaceholder: "singland-desktop",
        magicDnsLabel: "Enable MagicDNS",
        magicDnsDesc: "Inject a Tailscale DNS server and route tailnet domain suffixes through it.",
        magicDnsDomainsLabel: "MagicDNS Domain Suffixes",
        magicDnsDomainsPlaceholder: ".ts.net",
        acceptRoutesLabel: "Accept Subnet Routes",
        acceptRoutesDesc: "Accept subnet routes advertised by other nodes on your tailnet.",
        exitNodeLabel: "Exit Node (optional)",
        exitNodePlaceholder: "Node name or Tailscale IP",
        exitNodeAllowLanLabel: "Allow LAN Access with Exit Node",
        advertiseRoutesLabel: "Advertise Subnet Routes (optional)",
        advertiseRoutesPlaceholder: "192.168.1.0/24",
        advertiseExitNodeLabel: "Advertise as Exit Node",
        ephemeralLabel: "Ephemeral Node",
        ephemeralDesc: "Automatically remove this device from the tailnet when offline.",
        systemInterfaceLabel: "Use System Network Interface",
        systemInterfaceDesc: "Creates a native OS interface (requires administrator privileges). Leave off for zero-conflict userspace mode.",
        systemInterfaceNameLabel: "Interface Name (optional)",
        systemInterfaceMtuLabel: "Interface MTU (0 = auto)",
        acceptDefaultResolversLabel: "Accept Default DNS Resolvers",
        udpTimeoutLabel: "UDP Timeout (optional)"
      },
      wireguard: {
        sectionTitle: "Local Interface",
        importConfTitle: "Import WireGuard .conf",
        importConfHint: "Paste a standard wg-quick .conf or load from file to fill interface and peers automatically.",
        importConfPlaceholder: "[Interface]\nPrivateKey = ...\nAddress = 10.0.0.2/32\n\n[Peer]\nPublicKey = ...\nEndpoint = 203.0.113.1:51820",
        importConfFile: "Load .conf File",
        importConfApply: "Parse & Fill",
        addressLabel: "Local Interface Address(es)",
        addressPlaceholder: "10.0.0.2/32, fd00::2/128",
        privateKeyLabel: "Private Key",
        privateKeyPlaceholder: "Base64 WireGuard private key",
        generatedPublicKeyLabel: "Derived Public Key (share with peer)",
        mtuLabel: "MTU",
        listenPortLabel: "Listen Port (0 = auto)",
        peersTitle: "Peers",
        peerIndex: "Peer #{{index}}",
        peerAddressLabel: "Server Address",
        peerAddressPlaceholder: "203.0.113.1 or vpn.example.com",
        peerPortLabel: "Port",
        peerPublicKeyLabel: "Public Key",
        peerPublicKeyPlaceholder: "Base64 peer public key",
        peerPskLabel: "Pre-Shared Key (optional)",
        peerAllowedIpsLabel: "Allowed IPs",
        peerAllowedIpsPlaceholder: "0.0.0.0/0, ::/0",
        peerKeepaliveLabel: "Persistent Keepalive (sec)",
        peerReservedLabel: "Reserved Bytes (optional, e.g. 1, 2, 3)",
        systemLabel: "Use System Network Interface",
        systemDesc: "Use native OS WireGuard interface (requires administrator privileges). Leave off for userspace mode.",
        interfaceNameLabel: "Interface Name (optional)",
        udpTimeoutLabel: "UDP Timeout (optional)"
      },
      errors: {
        tagRequired: "Please enter a unique endpoint tag without spaces",
        tagDuplicate: "An endpoint with this tag already exists",
        controlUrlInvalid: "Enter a valid http:// or https:// control server URL",
        wgAddressRequired: "Enter at least one valid local IP/CIDR address",
        wgPrivateKeyRequired: "WireGuard private key is required",
        wgPeerRequired: "At least one peer is required",
        wgPeerInvalid: "Each peer requires a server address, valid port (1-65535), and public key",
        wgMtuInvalid: "MTU must be between 1280 and 65535",
        wgReservedInvalid: "Reserved must be empty or 3 comma-separated bytes (0-255)"
      }
    },
    deleteModal: {
      title: "Delete Endpoint",
      subtitle: "This removes the managed endpoint from Singland settings.",
      confirmPrefix: "Are you sure you want to delete endpoint ",
      confirmSuffix: "?"
    },
    resetModal: {
      title: "Reset Tailscale State",
      subtitle: "Clears cached Tailscale node credentials so this device can re-authenticate or switch accounts.",
      confirmPrefix: "Reset saved login state for ",
      confirmSuffix: "?"
    },
    notify: {
      saveFailedTitle: "Failed to save endpoints",
      keypairFailedTitle: "Failed to generate WireGuard keypair",
      importFailedTitle: "Failed to parse WireGuard config",
      importSuccessTitle: "WireGuard config imported",
      importSuccessBody: "Interface and peer fields have been populated.",
      resetStateSuccessTitle: "Tailscale state cleared",
      resetStateSuccessBody: "Re-authenticate using your auth key or browser login link.",
      resetStateFailedTitle: "Failed to clear Tailscale state"
    }
  },
  updater: {
    badgeTooltip: "Update v{{version}} available",
    lastChecked: "Checked {{time}}",
    status: {
      upToDate: "Up to date",
      ready: "Ready to install",
      error: "Check failed"
    },
    actions: {
      checkForUpdates: "Check for Updates",
      updateToVersion: "Update to v{{version}}",
      restartToVersion: "Restart to v{{version}}",
      downloadingProgress: "Downloading {{percent}}%",
      downloadAndInstall: "Download & Install",
      installAndRestart: "Install & Restart",
      downloading: "Downloading...",
      installing: "Installing...",
      downloadOnGithub: "Download on GitHub",
      viewOnGithub: "View on GitHub",
      skipVersion: "Skip this version",
      later: "Later",
      retry: "Retry"
    },
    modal: {
      checkingTitle: "Checking for Updates",
      checkingDesc: "Contacting GitHub Releases to check for the latest Singland version...",
      upToDateTitle: "You're Up to Date",
      upToDateDesc: "Singland v{{version}} is the latest version available.",
      availableTitle: "Update Available",
      downloadingTitle: "Downloading Update",
      downloadingDesc: "Downloading and verifying update package from GitHub...",
      readyTitle: "Update Ready",
      readyDesc: "Update verified and ready. Singland will stop sing-box and restart to finish installing.",
      installingTitle: "Installing Update",
      installingDesc: "Stopping sing-box and applying the update...",
      errorTitle: "Update Check Failed",
      errorFallback: "Unable to check for updates from GitHub. Please check your network and try again.",
      manualDownloadHint: "Automatic in-app install is not available for this release or package format. You can download the installer directly from GitHub.",
      releaseNotes: "Release Notes",
      noReleaseNotes: "No release notes were provided for this version."
    },
    notify: {
      availableTitle: "Singland Update Available",
      availableBody: "Version v{{version}} is available on GitHub.",
      readyTitle: "Singland Update Ready",
      readyBody: "Version v{{version}} has been downloaded. Open Singland to install and restart."
    }
  },
  duration: {
    justNow: "less than a minute",
    minuteOne: "1 minute ago",
    minuteOther: "{{count}} minutes ago",
    hourOne: "1 hour ago",
    hourOther: "{{count}} hours ago",
    dayOne: "1 day ago",
    dayOther: "{{count}} days ago",
    monthOne: "1 month ago",
    monthOther: "{{count}} months ago",
    longAgo: "long long ago"
  }
} as const;
