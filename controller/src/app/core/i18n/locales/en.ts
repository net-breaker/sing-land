export const en = {
  common: {
    confirm: "Confirm",
    cancel: "Cancel",
    close: "Close",
    add: "Add",
    update: "Update",
    edit: "Edit",
    delete: "Delete",
    sync: "Sync",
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
    logs: "Logs",
    settings: "Settings",
    about: "About",
    connected: "Connected"
  },
  profiles: {
    title: "Profiles",
    subtitle: "Manage local JSON configs and remote subscriptions",
    actions: {
      localFile: "Local file",
      remote: "Remote"
    },
    drop: {
      title: "Drop JSON profiles here",
      hint: "Release to import local sing-box configuration files"
    },
    empty: {
      title: "No profiles yet",
      hint: "Drop sing-box JSON files anywhere here, or choose an option below to get started.",
      chooseLocal: "Choose local file",
      addRemote: "Add remote subscription"
    },
    item: {
      active: "Active",
      options: "Profile options",
      typeLocalFile: "Local file",
      typeRemoteFile: "Remote file",
      typeRemoteConnection: "Remote connection"
    },
    menu: {
      edit: "Edit",
      openInEditor: "Open in Editor",
      sync: "Sync",
      delete: "Delete"
    },
    deleteModal: {
      title: "Delete profile",
      subtitle: "This action removes the profile and its stored local file.",
      confirmPrefix: "Are you sure you want to delete ",
      confirmSuffix: "?"
    },
    modal: {
      localAddTitle: "Add local profile",
      localUpdateTitle: "Update local profile",
      localSubtitle: "Import a local sing-box JSON configuration file",
      remoteAddTitle: "Add remote profile",
      remoteUpdateTitle: "Update remote profile",
      remoteSubtitle: "Download and sync a sing-box configuration from a URL",
      connectionAddTitle: "Add remote connection",
      connectionUpdateTitle: "Update remote connection",
      connectionSubtitle: "Connect to a remote sing-box API instance"
    },
    form: {
      name: "Name",
      localNamePlaceholder: "My profile",
      remoteNamePlaceholder: "Subscription name",
      connectionNamePlaceholder: "Remote node",
      path: "Path",
      pathPlaceholder: "/path/to/config.json",
      url: "URL",
      urlPlaceholder: "https://example.com/config.json",
      authorization: "Authorization",
      authNone: "None",
      authBasic: "Basic",
      authBearer: "Bearer",
      username: "Username",
      password: "Password",
      token: "Token",
      tokenPlaceholder: "Bearer token",
      host: "Host",
      protocol: "Protocol",
      port: "Port",
      secretTokenPlaceholder: "Secret token",
      validating: "Validating...",
      errorNameExists: "Name already exists",
      errorNameRequired: "Please enter a profile name",
      errorPathRequired: "Please provide a valid file path",
      errorUrlInvalid: "Please enter a valid http(s) URL",
      errorHostRequired: "Please enter a host address",
      errorPortRange: "Please enter a port between 1 and 65535",
      errorAuthRequired: "Please enter an authorization token"
    },
    notify: {
      openEditorFailed: "Open editor failed",
      syncSuccessTitle: "Sync profile success",
      syncSuccessBody: "Profile synced successfully",
      syncFailed: "Sync profile failed",
      deleteFailed: "Delete profile failed",
      changeFailed: "Change profile failed",
      hotReloadFailed: "File profile hot reload failed",
      fileNotExistsTitle: "File not exists",
      fileNotExistsBody: "Can not find file: {{path}}",
      addProfileFailed: "Add profile failed",
      addRemoteFailed: "Add remote profile failed",
      updateRemoteFailed: "Update remote profile failed",
      addConnectionFailed: "Add remote connection failed",
      updateConnectionFailed: "Update remote connection failed"
    },
    error: {
      profileNotFound: "Profile not found",
      fileNotFound: "File not found"
    }
  },
  nodes: {
    title: "Nodes",
    subtitle: "Select proxy nodes and test connection latency",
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
      delayFailed: "Latency test failed"
    }
  },
  logs: {
    title: "Logs",
    subtitle: "Real-time sing-box runtime output",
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
    subtitle: "Customize application preferences",
    general: {
      title: "General",
      languageTitle: "Language",
      languageDesc: "Choose the display language for Singland",
      followSystem: "Follow system ({{language}})"
    }
  },
  about: {
    title: "About",
    subtitle: "Application details and open source acknowledgements",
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
