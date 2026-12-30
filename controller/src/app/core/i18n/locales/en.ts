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
    profiles: "Profiles",
    nodes: "Nodes",
    connections: "Connections",
    logs: "Logs",
    settings: "Settings",
    about: "About",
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
  profiles: {
    title: "Profiles",
    actions: {
      add: "Add"
    },
    drop: {
      title: "Drop JSON profiles here",
      hint: "Release to import sing-box configuration files"
    },
    empty: {
      title: "No profiles yet",
      hint: "Drop sing-box JSON files anywhere here, or click below to add a profile.",
      add: "Add profile"
    },
    item: {
      active: "Active",
      options: "Profile options"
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
    notify: {
      openEditorFailed: "Open editor failed",
      deleteFailed: "Delete profile failed",
      changeFailed: "Change profile failed",
      hotReloadFailed: "Profile hot reload failed",
      addProfileFailed: "Add profile failed",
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
      refresh: "Refresh",
      retry: "Retry"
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
    empty: {
      stoppedTitle: "Proxy service is not running",
      stoppedHint: "Select and activate a profile on the Profiles page first.",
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
      stoppedHint: "Select and activate a profile on the Profiles page first.",
      goProfiles: "Go to Profiles",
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
    actions: {
      resetDefaults: "Reset defaults",
      applying: "Applying...",
      saved: "Applied"
    },
    general: {
      title: "General",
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
    notify: {
      saveFailedTitle: "Failed to save settings",
      applyFailedTitle: "Settings saved, but failed to apply",
      autostartFailedTitle: "Failed to update startup setting",
      systemProxyFailedTitle: "Failed to toggle system proxy"
    }
  },
  about: {
    title: "About",
    description:
      "A lightweight desktop GUI for sing-box, built to keep profile switching, editing, and log monitoring fast and effortless.",
    creditsTitle: "Open Source Acknowledgements",
    credits: {
      singbox: "Universal proxy platform core",
      tauri: "Lightweight native desktop runtime",
      angular: "Frontend application framework",
      monaco: "Built-in JSON configuration editor",
      wireit: "Task runner and build orchestration"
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
