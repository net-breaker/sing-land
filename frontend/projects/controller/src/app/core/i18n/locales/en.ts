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
    home: "Overview",
    profiles: "Profiles",
    nodes: "Nodes",
    rules: "Rules",
    connections: "Connections",
    logs: "Logs",
    dns: "DNS",
    endpoints: "Mesh",
    settings: "Settings",
    singboxStart: "Start sing-box",
    singboxStop: "Stop sing-box",
    singboxRestart: "Restart sing-box",
    singboxNoProfile: "Select a profile first",
    singboxStartFailed: "Failed to start sing-box",
    singboxStopFailed: "Failed to stop sing-box",
    singboxRestartFailed: "Failed to restart sing-box"
  },
  window: {
    minimize: "Minimize",
    maximize: "Maximize",
    restore: "Restore",
    close: "Close"
  },
  home: {
    title: "Overview",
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
    summary: {
      currentProfile: "Active Profile",
      noProfile: "No profile selected",
      manageProfiles: "Manage",
      currentNode: "Active Node",
      directMode: "Direct Mode",
      switchNode: "Nodes"
    },
    settings: {
      title: "Quick Proxy Settings",
      moreSettings: "All Proxy Settings",
      openSystemProxySettings: "System proxy & bypass settings",
      openTunSettings: "TUN advanced settings",
      systemProxyShort: "Route OS traffic via local proxy",
      tunShort: "Capture all traffic via virtual interface",
      portShort: "Local HTTP & SOCKS port",
      allowLanShort: "Allow devices on LAN to connect"
    },
    devTools: {
      shellAriaLabel: "Terminal shell format",
      copyProxyCmd: "Copy Terminal Cmd",
      copied: "Copied"
    },
    lanShare: {
      inlineLabel: "LAN Proxy Endpoint",
      copy: "Copy",
      openGuide: "QR & Guide",
      modalTitle: "LAN Sharing Guide",
      modalSubtitle: "Connect phones, tablets, or consoles on the same local network to Singland.",
      coreStoppedWarning: "sing-box is currently stopped. Start the core before connecting from other devices.",
      recommended: "Primary",
      ipLabel: "Server / IP Address",
      portLabel: "Port",
      formats: {
        http: "HTTP",
        socks5: "SOCKS5",
        hostPort: "IP:Port"
      },
      stepsTitle: "Quick Setup",
      stepsIos: "Settings → Wi-Fi → (i) → Configure Proxy → Manual, then enter Server & Port.",
      stepsAndroid: "Wi-Fi → Network details → Edit → Proxy → Manual, then enter Hostname & Port.",
      stepsConsole: "Network Settings → Proxy Server → On, then enter Address & Port.",
      firewallHint: "If devices cannot connect, ensure your OS firewall allows incoming traffic on this port.",
      noAddressFound: "No active LAN IPv4 address detected."
    },
    profiles: {
      title: "Profiles"
    },
    bookmarks: {
      ariaLabel: "Home section bookmarks"
    }
  },
  profiles: {
    title: "Profiles",
    actions: {
      add: "Add",
      importLocal: "Import File"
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
      updateAll: "Update All",
      editSettings: "Subscription settings",
      expireLabel: "Expires {{date}}",
      errorUrlRequired: "Please enter a subscription URL",
      errorInvalidUrl: "URL must start with http:// or https://",
      errorIntervalRange: "Interval must be between 1 and 720 hours",
      importSuccessTitle: "Subscription imported",
      updateSuccessTitle: "Subscription updated",
      updateFailedTitle: "Subscription update failed",
      updateAllSuccessTitle: "Subscriptions updated",
      updateAllSuccessBody: "Updated {{count}} subscription(s).",
      updateAllPartialTitle: "Subscription update completed with errors",
      updateAllPartialBody: "{{succeeded}} succeeded, {{failed}} failed."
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
    actions: {
      testAll: "Test all",
      test: "Test",
      testGroup: "Test group latency",
      testNode: "Test node latency",
      hideTimeout: "Hide Timeout",
      hideTimeoutTooltip: "Hide nodes that timed out during latency test",
      collapseAll: "Collapse All",
      expandAll: "Expand All",
      refresh: "Refresh",
      retry: "Retry"
    },
    sort: {
      ariaLabel: "Sort nodes",
      default: "Default",
      latency: "Latency"
    },
    groupTabs: {
      ariaLabel: "Proxy group bookmarks"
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
    empty: {
      stoppedTitle: "Proxy service is not running",
      stoppedHint: "Import and select a profile in Profiles first.",
      stoppedHintReady: "Your profile is ready. Start sing-box directly to view and switch proxy nodes.",
      goHome: "Go to Home",
      goProfiles: "Go to Profiles",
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
      modeSwitchFailed: "Switch proxy mode failed"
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
      dragToReorder: "Drag to reorder",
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
      appTypeLabel: "Application",
      processMatchByLabel: "Match by",
      processMatchScopes: {
        process_name: "Process name (Recommended)",
        process_path: "Full path"
      },
      processTips: {
        process_name: "Matches by executable name and stays valid after app updates. Separate multiple entries with commas.",
        process_path: "Matches only this exact file path — useful for distinguishing multiple versions or runtimes like node/python."
      },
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
    appPicker: {
      tabsAriaLabel: "Application list filter",
      tabs: {
        apps: "Apps",
        recent: "Recent",
        all: "All processes"
      },
      searchPlaceholder: "Search app name, process name, or path...",
      browse: "Browse...",
      browseTooltip: "Pick a local executable file directly",
      browseDialogTitle: "Select application executable",
      browseFallback: "Browse executable...",
      exeFilterName: "Executable",
      appFilterName: "Application",
      loading: "Scanning running applications...",
      emptySearch: "No matching applications found",
      emptyRecent: "No recently used applications yet",
      emptyList: "No running processes detected",
      badges: {
        active: "Active",
        running: "Running",
        hasRule: "Ruled",
        hasRuleTooltip: "Existing rule → {{target}}"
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
      stoppedHint: "Import and select a profile in Profiles first.",
      stoppedHintReady: "Your profile is ready. Start sing-box directly to inspect live routing rules.",
      goHome: "Go to Home",
      goProfiles: "Go to Profiles",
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
      noProfileHint: "Select a profile on the Profiles page to view its configured rule sets.",
      noSearchResultsTitle: "No matching results",
      noSearchResultsHint: "Try adjusting or clearing your filter or search keyword."
    },
    deleteModal: {
      title: "Delete Custom Rule",
      subtitle: "Removing this rule will immediately reload active routing rules.",
      confirmPrefix: "Are you sure you want to delete rule ",
      confirmSuffix: "?"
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
      closed: "Closed",
      all: "All"
    },
    views: {
      ariaLabel: "Connection view mode",
      list: "List",
      app: "By App",
      domain: "By Domain"
    },
    filters: {
      button: "Filter",
      ariaLabel: "Filter connections",
      status: "Status",
      network: "Protocol",
      reset: "Reset filters"
    },
    network: {
      ariaLabel: "Network protocol filter",
      all: "ALL",
      allOption: "All Protocols",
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
    groupSort: {
      total: "Total Traffic",
      speed: "Live Speed",
      download: "Download",
      upload: "Upload",
      count: "Connections",
      name: "Name"
    },
    groups: {
      unknownApp: "Unknown process",
      unknownDomain: "Unknown host",
      countOne: "1 conn",
      countOther: "{{count}} conns",
      subdomainsCount: "{{count}} subdomains",
      closeGroup: "Close all active connections in this group"
    },
    quickRule: {
      menuTooltip: "Quick routing rule",
      sectionTitle: "Quick Routing Rule",
      proxyTarget: "Proxy",
      targetDomain: "Domain",
      targetIp: "IP",
      targetProcess: "Process",
      scopeDomainSuffix: "Suffix",
      scopeExactDomain: "Exact",
      scopeRootDomain: "Root domain",
      scopeProcessName: "Name",
      scopeProcessPath: "Full path",
      direct: "Set Direct",
      proxy: "Set Proxy",
      reject: "Block",
      directShort: "Direct",
      proxyShort: "Proxy",
      rejectShort: "Block",
      setProxyWithTarget: "Route via {{outbound}}",
      noProxyOutbound: "No proxy outbound available in active profile",
      addedFeedback: "Rule added & reloaded: {{value}} → {{target}}",
      updatedFeedback: "Rule updated & reloaded: {{value}} → {{target}}",
      viewRules: "View rules",
      nonRuleModeHint: "Current proxy mode is not Rule mode. Custom rules only take effect in Rule mode.",
      nonRuleModeShort: "Rule mode only"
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
    closeAllModal: {
      title: "Close All Connections",
      subtitle: "Active downloads, SSH sessions, or calls routed through sing-box will be interrupted.",
      body: "Close all {{count}} active connection(s) now?"
    },
    empty: {
      stoppedTitle: "Proxy service is not running",
      stoppedHint: "Import and select a profile in Profiles first.",
      stoppedHintReady: "Your profile is ready. Start sing-box directly to monitor live connections.",
      goHome: "Go to Home",
      goProfiles: "Go to Profiles",
      connectingTitle: "Connecting to sing-box...",
      connectingHint: "Loading live network connections.",
      errorTitle: "Unable to load connections",
      errorHint: "Could not reach the sing-box Clash API controller.",
      noActiveTitle: "No active connections",
      noActiveHint: "Live traffic routed through sing-box will appear here automatically.",
      noClosedTitle: "No closed connections",
      noClosedHint: "Connections that finish while this page is open are recorded here.",
      noAllTitle: "No connections recorded",
      noAllHint: "Active and recently closed connections routed through sing-box will appear here.",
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
    searchPlaceholder: "Search logs by keyword, domain, or error...",
    entryCountOne: "{{count}} entry",
    entryCountOther: "{{count}} entries",
    filterAriaLabel: "Log level filter",
    levelAll: "ALL",
    levelAllOption: "All Levels",
    paused: "Paused",
    actions: {
      pause: "Pause",
      resume: "Resume",
      copy: "Copy log line",
      copied: "Copied"
    },
    emptyTitle: "No logs yet",
    emptySearchTitle: "No matching logs",
    emptyFilteredTitle: "No matching {{level}} logs",
    emptyHint: "Start or switch a profile to stream runtime logs here.",
    emptyFilteredHint: "Try adjusting your search keyword or level filter.",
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
      autostartDesc: "Automatically start Singland in the background when you sign in",
      trayStyleTitle: "Tray Right-Click Menu",
      trayStyleDesc: "Show the interactive quick panel or use the classic system context menu",
      trayStyleAriaLabel: "Tray right-click menu style",
      trayStyles: {
        panel: "Quick Panel",
        native: "System Menu"
      },
      trayHoverCardTitle: "Tray Hover Card",
      trayHoverCardDesc: "Show a compact live status and traffic card when hovering over the tray icon",
      cliTitle: "Command-Line Tool",
      cliDesc: "Install singland-ctl into PATH for Raycast, Alfred, Waybar, SketchyBar, and shell scripts",
      cliInstalled: "Installed",
      cliNotInstalled: "Not installed",
      cliNeedsUpdate: "Needs update",
      cliInstall: "Install CLI",
      cliUpdate: "Update Link",
      cliUninstall: "Uninstall",
      cliInstalling: "Installing...",
      cliRemoving: "Removing...",
      cliBinaryMissing: "CLI binary not found in this build"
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
    systemProxy: {
      title: "System Proxy",
      enabledTitle: "Enable System Proxy",
      bypassTitle: "Custom Bypass List",
      bypassDesc: "Append extra domains or IPs that should bypass the OS system proxy. Local and private networks are always bypassed automatically.",
      viewBuiltin: "View built-in rules",
      hideBuiltin: "Hide built-in rules",
      builtinLabel: "Always bypassed automatically:",
      bypassPlaceholder: "*.corp.internal\ngitlab.example.com\n100.64.*",
      bypassHint: "Enter one domain, wildcard, or IP per line (comma or semicolon separated also accepted). Applies immediately without restarting sing-box."
    },
    shortcuts: {
      title: "Global Shortcuts",
      recording: "Press keys...",
      notSet: "Not set",
      actions: {
        toggleSystemProxy: "Toggle System Proxy",
        toggleTun: "Toggle TUN Mode",
        toggleMode: "Switch Rule / Global Mode",
        toggleCore: "Start / Stop Core"
      },
      descriptions: {
        toggleSystemProxy: "Quickly enable or disable the OS system proxy from anywhere.",
        toggleTun: "Quickly enable or disable TUN virtual interface mode.",
        toggleMode: "Toggle between Rule mode and Global mode.",
        toggleCore: "Start or stop the sing-box core."
      }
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
    dns: {
      title: "DNS & Cache",
      status: {
        strategy: "DNS Strategy",
        fakeip: "FakeIP",
        cacheDb: "cache.db",
        enabled: "Enabled",
        disabled: "Disabled",
        cacheEmpty: "Empty",
        overridden: "Overridden",
        noProfile: "Select a profile on Home to inspect its effective DNS & FakeIP configuration."
      },
      strategies: {
        ipv4_only: "IPv4 Only",
        prefer_ipv4: "Prefer IPv4",
        prefer_ipv6: "Prefer IPv6",
        ipv6_only: "IPv6 Only",
        default: "Profile Default"
      },
      roles: {
        remote: "Remote",
        direct: "Direct",
        fakeip: "FakeIP",
        bootstrap: "Bootstrap",
        special: "Special",
        other: "DNS"
      },
      fakeipTunHint:
        "FakeIP is active while TUN mode is off. Enabling TUN mode is recommended so system apps use FakeIP routing seamlessly.",
      disableIpv6Title: "Disable IPv6 Resolution",
      disableIpv6Desc:
        "Force IPv4-only DNS queries (ipv4_only) at runtime without modifying the original profile",
      fakeipModeTitle: "FakeIP Mode",
      fakeipModeDesc:
        "Override FakeIP behavior at runtime: follow profile, force enable, or force disable",
      fakeipModeAriaLabel: "FakeIP runtime mode",
      fakeipModes: {
        profile: "Profile",
        enabled: "Enabled",
        disabled: "Disabled"
      },
      disableCacheTitle: "Disable DNS Cache",
      disableCacheDesc:
        "Bypass sing-box in-memory DNS caching to troubleshoot stale or polluted responses",
      customUpstreamTitle: "Custom DoH / DoT Upstream",
      customUpstreamDesc:
        "Override upstream DNS servers at runtime without modifying the original profile on disk",
      remoteServerLabel: "Remote / Proxy DNS Upstream",
      directServerLabel: "Direct / Domestic DNS Upstream (Optional)",
      directServerPlaceholder: "Leave empty to keep profile direct DNS (e.g. https://dns.alidns.com/dns-query)",
      invalidUrlError:
        "Enter a valid DNS URL starting with https://, tls://, quic://, h3://, udp://, or tcp://",
      upstreamRequiredError: "Enter at least one remote or direct DNS upstream URL",
      upstreamHint:
        "Supports DoH (https://), DoH3 (h3://), DoT (tls://), DoQ (quic://), UDP, and TCP. Domain upstreams automatically get a safe bootstrap resolver.",
      cacheActionsTitle: "FakeIP & cache.db Maintenance",
      cacheActionsDesc:
        "Flush FakeIP memory mappings immediately or delete cache.db to fix DNS pollution and corrupted state",
      actions: {
        refresh: "Refresh",
        flushFakeip: "Flush FakeIP",
        clearCache: "Clear cache.db",
        clearCacheWithSize: "Clear cache.db ({{size}})"
      },
      feedback: {
        fakeipFlushed: "FakeIP cache flushed",
        cacheCleared: "cache.db cleared",
        cacheClearedRestarted: "cache.db cleared & core restarted"
      },
      clearModal: {
        title: "Clear sing-box cache.db",
        subtitle: "Resets persistent FakeIP mappings, selected node state, and cached rule-sets.",
        body: "This removes cache.db from both local and privileged service runtime directories. If sing-box is currently running, it will be stopped and automatically restarted afterwards.",
        confirm: "Clear Cache"
      },
      notify: {
        flushFakeipFailedTitle: "Failed to flush FakeIP cache",
        clearCacheFailedTitle: "Failed to clear cache.db"
      }
    },
    proxySection: {
      title: "Proxy & System Proxy"
    },
    tools: {
      title: "Shortcuts & Tools"
    },
    about: {
      title: "Updates & About",
      coreVersion: "sing-box v{{version}}"
    },
    resetModal: {
      proxyTitle: "Reset Proxy & System Proxy",
      proxySubtitle: "Resets proxy mode, port, LAN sharing, system proxy, and custom bypass list.",
      proxyBody: "TUN mode, appearance, shortcuts, and update preferences will not be affected. Continue?",
      tunTitle: "Reset TUN Mode",
      tunSubtitle: "Resets TUN toggle, network stack, strict route, and MTU.",
      tunBody: "Proxy port, system proxy, bypass list, and other settings will not be affected. Continue?"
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
    bookmarks: {
      ariaLabel: "Settings section bookmarks"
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
    title: "Mesh Network",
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
      more: "More actions",
      addWireGuard: "Add WireGuard",
      importWgConf: "Import .conf",
      exportWg: "Export",
      diagnose: "Diagnose",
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
      profile: "Profile",
      overridden: "Overridden",
      systemInterface: "System NIC",
      needsAuth: "Login Required",
      connected: "Connected",
      error: "Error"
    },
    card: {
      controlUrl: "Control Server",
      hostname: "Hostname",
      exitNode: "Exit Node",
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
      tagLabel: "Endpoint Tag",
      tagPlaceholder: "e.g. ts-home or wg-office",
      tagTip: "Auto-generated sing-box identifier for routing rules or overriding a profile endpoint with the same tag. Usually no need to change.",
      remarkLabel: "Name (optional)",
      remarkPlaceholder: "e.g. Home Tailnet or Office VPN",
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
    probe: {
      title: "Connectivity Diagnostics",
      placeholder: "100.64.0.10:22, nas.ts.net, or http://10.0.0.1:8080",
      test: "Test",
      coreStopped: "Start sing-box first to test connectivity through this endpoint.",
      endpointDisabled: "Enable this endpoint first to test connectivity.",
      reachable: "Reachable",
      unreachable: "Unreachable",
      dnsResolved: "DNS Resolved",
      failed: "Error",
      resolvedTo: "Resolved:",
      modes: {
        auto: "Auto",
        tcp: "TCP",
        http: "HTTP",
        dns: "DNS"
      }
    },
    exportModal: {
      title: "Export WireGuard Config",
      subtitle: "Save as a standard wg-quick .conf file or scan the QR code from a WireGuard client.",
      secretWarning: "This configuration and QR code contain your WireGuard private key. Keep them confidential.",
      qrAriaLabel: "WireGuard configuration QR code",
      qrHint: "Scan with the WireGuard mobile app to import directly.",
      showKey: "Show Key",
      hideKey: "Hide Key",
      saveFile: "Save .conf File",
      copyText: "Copy .conf",
      notifySuccessTitle: "WireGuard config exported",
      notifySuccessBody: "The .conf file has been saved successfully.",
      notifyFailedTitle: "Failed to export WireGuard config"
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
  dns: {
    title: "DNS",
    stats: {
      servers: "DNS Servers"
    },
    sections: {
      effective: "Effective DNS",
      overrides: "Runtime Overrides",
      maintenance: "Cache Maintenance"
    },
    tabs: {
      ariaLabel: "DNS sections",
      settings: "DNS Settings",
      hosts: "Custom Hosts"
    },
    hosts: {
      searchPlaceholder: "Search domain, IP address, or note...",
      bannerTitle: "Runtime Custom Hosts",
      bannerDesc: "Inject local DNS mappings into sing-box without modifying your system hosts file. Takes priority over MagicDNS and FakeIP, and works in both TUN and System Proxy modes.",
      actions: {
        add: "Add Mapping",
        batchImport: "Batch Import",
        copyText: "Copy hosts"
      },
      empty: {
        title: "No custom hosts configured",
        hint: "Map internal domains (e.g. gitlab.corp.local) to Tailscale, WireGuard, or LAN IPs without touching system hosts."
      },
      modal: {
        addTitle: "Add Host Mapping",
        editTitle: "Edit Host Mapping",
        subtitle: "Injected as a sing-box hosts DNS server and route resolver at runtime.",
        domainLabel: "Hostname",
        domainPlaceholder: "e.g. gitlab.corp.local",
        ipsLabel: "Target IP Address(es)",
        ipsPlaceholder: "e.g. 100.64.0.12, fd7a:115c:a1e0::12",
        ipsHint: "Separate multiple IPv4 or IPv6 addresses with commas or spaces.",
        remarkLabel: "Remark (optional)",
        remarkPlaceholder: "e.g. Office GitLab via Tailscale",
        enabledLabel: "Enable mapping"
      },
      importModal: {
        title: "Batch Import Hosts",
        subtitle: "Paste standard /etc/hosts lines to merge into your runtime mappings.",
        textLabel: "Hosts Entries",
        placeholder: "# Office Tailnet\n100.64.0.12 gitlab.corp.local git.corp.local # GitLab\n10.10.0.5   db.internal",
        hint: "Supports comments (#), multiple hostnames per line, and IPv4/IPv6 merging for duplicate domains.",
        confirm: "Import & Merge"
      },
      deleteModal: {
        title: "Delete Host Mapping",
        subtitle: "Removes this runtime DNS mapping from Singland settings.",
        confirmPrefix: "Are you sure you want to delete mapping for ",
        confirmSuffix: "?"
      },
      errors: {
        domainInvalid: "Enter a valid exact hostname without spaces, wildcards, or scheme",
        domainDuplicate: "A mapping for this hostname already exists",
        ipsRequired: "Enter at least one IPv4 or IPv6 address"
      },
      notify: {
        saveFailedTitle: "Failed to save custom hosts",
        importSuccessTitle: "Custom hosts imported",
        importSuccessBody: "Imported and merged {{count}} host mapping(s)."
      }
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
