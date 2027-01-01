import { TranslationSchema } from "../i18n.types";

export const zhTW: TranslationSchema = {
  common: {
    confirm: "確認",
    cancel: "取消",
    close: "關閉",
    add: "新增",
    update: "更新",
    edit: "編輯",
    delete: "刪除",
    export: "匯出",
    clear: "清除",
    loading: "載入中",
    error: "錯誤",
    unknown: "未知",
    language: "語言"
  },
  nav: {
    ariaLabel: "主導覽",
    home: "概覽",
    profiles: "設定檔",
    nodes: "節點",
    rules: "規則",
    connections: "連線",
    logs: "日誌",
    dns: "DNS",
    endpoints: "組網",
    settings: "設定",
    singboxStart: "啟動 sing-box",
    singboxStop: "停止 sing-box",
    singboxRestart: "重新啟動 sing-box",
    singboxNoProfile: "請先選擇一個設定檔",
    singboxStartFailed: "啟動 sing-box 失敗",
    singboxStopFailed: "停止 sing-box 失敗",
    singboxRestartFailed: "重新啟動 sing-box 失敗"
  },
  window: {
    minimize: "最小化",
    maximize: "最大化",
    restore: "還原",
    close: "關閉"
  },
  home: {
    title: "概覽",
    status: {
      running: "執行中",
      starting: "啟動中...",
      restarting: "重新啟動中...",
      stopping: "停止中...",
      stopped: "已停止"
    },
    traffic: {
      title: "即時流量",
      ariaLabel: "即時下載與上傳速率曲線",
      idle: "未執行",
      idleHint: "啟動 sing-box 後將在此顯示即時流量"
    },
    metrics: {
      downloadTotal: "累計下載",
      uploadTotal: "累計上傳",
      activeConnections: "活躍連線",
      viewConnections: "檢視連線詳情",
      memory: "記憶體佔用",
      coreMemory: "sing-box 核心"
    },
    summary: {
      currentProfile: "目前設定檔",
      noProfile: "未選擇設定檔",
      manageProfiles: "管理",
      currentNode: "目前節點",
      directMode: "直連模式",
      switchNode: "切換"
    },
    settings: {
      title: "代理設定",
      moreSettings: "全部代理設定",
      openSystemProxySettings: "系統代理與繞過設定",
      openTunSettings: "TUN 進階設定",
      systemProxyShort: "自動設定系統代理",
      tunShort: "透過虛擬網卡接管全部流量",
      portShort: "本機 HTTP / SOCKS 連接埠",
      allowLanShort: "允許同區域網路裝置連線"
    },
    devTools: {
      shellAriaLabel: "終端機命令格式",
      copyProxyCmd: "複製終端機代理命令",
      copied: "已複製"
    },
    lanShare: {
      inlineLabel: "區域網路代理位址",
      copy: "複製",
      openGuide: "QR Code 與引導",
      modalTitle: "區域網路共享引導",
      modalSubtitle: "讓同一區域網路內的手機、平板或遊戲機連線至本機代理。",
      coreStoppedWarning: "sing-box 核心目前未執行，請先啟動核心再從其他裝置連線。",
      recommended: "推薦",
      ipLabel: "伺服器 / IP 位址",
      portLabel: "連接埠",
      formats: {
        http: "HTTP",
        socks5: "SOCKS5",
        hostPort: "IP:連接埠"
      },
      stepsTitle: "設定步驟",
      stepsIos: "設定 → Wi-Fi → 點擊目前網路旁的 (i) → 設定代理伺服器 → 手動，填入伺服器與連接埠。",
      stepsAndroid: "Wi-Fi → 網路詳細資料 → 編輯 → Proxy → 手動，填入主機名稱與連接埠。",
      stepsConsole: "網路設定 → 代理伺服器 → 開啟，填入 IP 位址與連接埠。",
      firewallHint: "若區網裝置無法連線，請確認系統防火牆已允許此連接埠的連入流量。",
      noAddressFound: "未偵測到可用的區域網路 IPv4 位址。"
    },
    profiles: {
      title: "設定檔"
    },
    bookmarks: {
      ariaLabel: "首頁分區書籤"
    }
  },
  profiles: {
    title: "設定檔",
    actions: {
      add: "新增",
      importLocal: "匯入本機檔案"
    },
    status: {
      importing: "匯入中...",
      updating: "更新中..."
    },
    drop: {
      title: "將設定檔拖放至此",
      hint: "放開即可匯入 sing-box 或自動轉換 clash 設定"
    },
    empty: {
      title: "尚無設定檔",
      hint: "支援拖放 sing-box、clash 設定檔，或點擊下方按鈕匯入本機設定與訂閱。",
      add: "新增設定檔"
    },
    item: {
      active: "使用中",
      options: "設定檔選項",
      clashBadge: "Clash",
      clashConvertedTooltip: "由 Clash YAML 轉換而來",
      dragToReorder: "拖動排序"
    },
    menu: {
      rename: "重新命名",
      openInEditor: "在編輯器中開啟",
      delete: "刪除"
    },
    renameModal: {
      title: "重新命名設定檔"
    },
    deleteModal: {
      title: "刪除設定檔",
      subtitle: "此操作將移除該設定檔及其儲存的檔案。",
      confirmPrefix: "確定要刪除 ",
      confirmSuffix: " 嗎？"
    },
    form: {
      name: "名稱",
      namePlaceholder: "我的設定檔",
      errorNameExists: "名稱已存在",
      errorNameRequired: "請輸入設定檔名稱"
    },
    subscription: {
      badge: "訂閱",
      addAction: "匯入訂閱",
      addTitle: "匯入訂閱連結",
      editTitle: "訂閱設定",
      deepLinkSubtitle: "來自瀏覽器連結的匯入請求，請確認訂閱網址後再匯入。",
      importAction: "匯入",
      importingStatus: "正在下載並轉換訂閱設定...",
      urlLabel: "訂閱連結",
      urlPlaceholder: "https://example.com/subscription",
      namePlaceholderOptional: "選填（留空自動辨識）",
      autoUpdateLabel: "自動更新",
      autoUpdateHint: "依設定的時間間隔在背景自動更新設定檔",
      intervalLabel: "更新間隔",
      hoursUnit: "小時",
      updateNow: "立即更新",
      updateAll: "全部更新",
      editSettings: "訂閱設定",
      expireLabel: "到期 {{date}}",
      errorUrlRequired: "請輸入訂閱連結",
      errorInvalidUrl: "訂閱連結必須以 http:// 或 https:// 開頭",
      errorIntervalRange: "更新間隔須介於 1 至 720 小時之間",
      importSuccessTitle: "訂閱匯入成功",
      updateSuccessTitle: "訂閱更新成功",
      updateFailedTitle: "訂閱更新失敗",
      updateAllSuccessTitle: "訂閱已全部更新",
      updateAllSuccessBody: "已成功更新 {{count}} 個訂閱。",
      updateAllPartialTitle: "部分訂閱更新失敗",
      updateAllPartialBody: "{{succeeded}} 個更新成功，{{failed}} 個失敗。"
    },
    notify: {
      openEditorFailed: "開啟編輯器失敗",
      deleteFailed: "刪除設定檔失敗",
      changeFailed: "切換設定檔失敗",
      hotReloadFailed: "設定檔熱重載失敗",
      addProfileFailed: "新增設定檔失敗",
      clashConvertedTitle: "Clash 設定檔已轉換",
      clashConvertedBody: "已將 {{name}} 轉換為 sing-box 設定檔。",
      clashConvertedWithWarnings: "已轉換 {{name}}（略過 {{count}} 項不相容設定）。",
      privilegeRequiredTitle: "需要管理員權限",
      privilegeRequiredBody:
        "目前設定檔啟用了 TUN 或特權網路功能，請允許系統權限授權以完成背景服務啟動。"
    },
    error: {
      profileNotFound: "找不到設定檔",
      fileNotFound: "找不到檔案"
    }
  },
  nodes: {
    title: "代理節點",
    searchPlaceholder: "搜尋節點...",
    selected: "已選取",
    countOne: "{{count}} 個節點",
    countOther: "{{count}} 個節點",
    actions: {
      testAll: "全部測速",
      test: "測速",
      testGroup: "測試分組延遲",
      testNode: "測試節點延遲",
      hideTimeout: "隱藏逾時",
      hideTimeoutTooltip: "隱藏測速逾時的節點（保留目前選取節點）",
      collapseAll: "全部摺疊",
      expandAll: "全部展開",
      refresh: "重新整理",
      retry: "重試"
    },
    sort: {
      ariaLabel: "節點排序方式",
      default: "預設",
      latency: "延遲"
    },
    groupTabs: {
      ariaLabel: "節點分組書籤"
    },
    mode: {
      ariaLabel: "代理模式",
      rule: "規則",
      global: "全域",
      direct: "直連",
      directNotice: "目前處於直連模式，所有網路流量將略過代理節點直接連線。",
      globalBadge: "全域出口"
    },
    delay: {
      timeout: "逾時"
    },
    empty: {
      stoppedTitle: "代理服務未執行",
      stoppedHint: "請先在設定檔頁面匯入並選擇一個設定檔。",
      stoppedHintReady: "目前設定檔已就緒，點擊下方按鈕即可直接啟動核心並切換節點。",
      goHome: "前往首頁",
      goProfiles: "前往設定檔",
      connectingTitle: "正在連線至 sing-box...",
      connectingHint: "正在取得代理分組與可用節點清單。",
      errorTitle: "無法載入節點清單",
      errorHint: "無法連線至 sing-box Clash API 控制器。",
      noGroupsTitle: "尚無可選節點分組",
      noGroupsHint: "目前啟用的設定檔未定義 selector 或 urltest 節點分組。",
      noSearchResultsTitle: "找不到符合的節點",
      noSearchResultsHint: "請嘗試調整或清除搜尋關鍵字。"
    },
    notify: {
      selectFailed: "切換節點失敗",
      delayFailed: "延遲測試失敗",
      modeSwitchFailed: "切換代理模式失敗"
    }
  },
  rules: {
    title: "分流規則",
    searchPlaceholder: {
      active: "搜尋規則條件、類型或出口...",
      custom: "搜尋自訂規則內容、出口或備註...",
      ruleSets: "搜尋規則集標籤、URL 或路徑..."
    },
    tabs: {
      ariaLabel: "規則檢視切換",
      active: "生效規則",
      custom: "自訂規則",
      ruleSets: "規則集"
    },
    stats: {
      activeRules: "生效規則",
      customRules: "自訂規則",
      ruleSets: "規則集",
      finalPrefix: "預設出口: {{target}}"
    },
    filter: {
      targetAriaLabel: "依出口篩選",
      allTargets: "全部出口",
      ruleSetTypeAriaLabel: "依規則集類型篩選",
      allTypes: "全部類型"
    },
    actions: {
      add: "新增規則",
      refresh: "重新整理",
      retry: "重試",
      edit: "編輯",
      delete: "刪除",
      moveUp: "上移",
      moveDown: "下移",
      dragToReorder: "拖動調整優先順序",
      toggleEnable: "啟用或停用規則",
      copy: "複製",
      copied: "已複製",
      applying: "套用中...",
      saved: "已套用"
    },
    types: {
      domain: "完整網域",
      domain_suffix: "網域後綴",
      domain_keyword: "網域關鍵字",
      domain_regex: "網域正規表示式",
      ip_cidr: "目標 IP/CIDR",
      source_ip_cidr: "來源 IP/CIDR",
      port: "目標連接埠",
      process_name: "處理程序名稱",
      process_path: "處理程序路徑",
      rule_set: "規則集"
    },
    ruleAction: {
      route: "路由",
      reject: "拒絕"
    },
    badges: {
      final: "FINAL",
      invert: "反轉",
      disabled: "已停用",
      missingTarget: "目前設定檔無此目標",
      builtinGeoip: "內建 GeoIP",
      builtinGeosite: "內建 Geosite",
      inlineRulesCount: "{{count}} 條規則",
      noCondition: "符合全部"
    },
    ruleSetTypes: {
      remote: "遠端",
      local: "本機",
      inline: "內嵌"
    },
    form: {
      addTitle: "新增自訂規則",
      editTitle: "編輯自訂規則",
      subtitle: "在規則模式下優先於設定檔規則生效，不會修改原始設定檔。",
      typeLabel: "符合類型",
      appTypeLabel: "應用程式",
      processMatchByLabel: "符合方式",
      processMatchScopes: {
        process_name: "依處理程序名（推薦）",
        process_path: "依完整路徑"
      },
      processTips: {
        process_name: "依處理程序名符合，軟體更新後依然有效（推薦）；支援使用逗號分隔多個。",
        process_path: "僅符合該具體路徑，適合區分多版本軟體或 node/python 等同名程式；支援使用逗號分隔多個。"
      },
      valueLabel: "符合內容",
      valueTip: "支援使用逗號分隔多個項目。",
      actionLabel: "命中動作",
      outboundLabel: "目標出口",
      outboundPlaceholder: "例如 direct、Proxy",
      outboundCustomOption: "自訂標籤...",
      invertLabel: "反轉符合",
      invertDesc: "僅符合不滿足上述條件的流量",
      enabledLabel: "啟用此規則",
      remarkLabel: "備註（選填）",
      remarkPlaceholder: "例如 公司內網直連",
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
        valueRequired: "請輸入至少一個符合值",
        invalidPort: "連接埠必須為 1 至 65535 之間的整數",
        invalidCidr: "請輸入有效的 IP 或 CIDR（如 1.1.1.1 或 10.0.0.0/8）",
        invalidRegex: "正規表示式語法無效",
        outboundRequired: "請選擇或輸入目標出口"
      }
    },
    appPicker: {
      tabsAriaLabel: "本機應用清單篩選",
      tabs: {
        apps: "應用",
        recent: "最近使用",
        all: "全部處理程序"
      },
      searchPlaceholder: "搜尋應用名稱、處理程序名或路徑...",
      browse: "瀏覽...",
      browseTooltip: "直接從本機選擇可執行檔",
      browseDialogTitle: "選擇本機應用程式",
      browseFallback: "瀏覽本機檔案...",
      exeFilterName: "可執行檔",
      appFilterName: "應用程式",
      loading: "正在掃描執行中的應用...",
      emptySearch: "找不到符合的應用",
      emptyRecent: "尚無最近使用紀錄",
      emptyList: "未偵測到執行中的處理程序",
      badges: {
        active: "作用中連線",
        running: "執行中",
        hasRule: "已有規則",
        hasRuleTooltip: "已有生效規則 → {{target}}"
      }
    },
    detail: {
      title: "規則詳情",
      order: "優先順序",
      type: "規則類型",
      matcher: "符合維度",
      payload: "符合條件",
      action: "執行動作",
      target: "目標出口",
      rawProxy: "核心目標"
    },
    empty: {
      stoppedTitle: "代理服務未執行",
      stoppedHint: "請先在設定檔頁面匯入並選擇一個設定檔。",
      stoppedHintReady: "目前設定檔已就緒，點擊下方按鈕即可直接啟動核心並檢視生效規則。",
      goHome: "前往首頁",
      goProfiles: "前往設定檔",
      connectingTitle: "正在連線至 sing-box...",
      connectingHint: "正在取得目前執行中的分流規則清單。",
      errorTitle: "無法載入生效規則",
      errorHint: "無法連線至 sing-box Clash API 控制器。",
      noActiveTitle: "尚無生效規則",
      noActiveHint: "目前啟用的設定檔未定義任何路由規則。",
      noCustomTitle: "尚無自訂規則",
      noCustomHint: "新增自訂規則即可針對特定網域、IP、連接埠或處理程序覆寫分流策略，無需修改原始設定檔。",
      noRuleSetsTitle: "尚無規則集",
      noRuleSetsHint: "目前設定檔未在 route.rule_set 中定義任何規則集。",
      noProfileTitle: "尚未選擇設定檔",
      noProfileHint: "請先在設定檔頁面選擇一個設定檔以檢視其中的規則集。",
      noSearchResultsTitle: "找不到符合項目",
      noSearchResultsHint: "請嘗試調整篩選條件或清除搜尋關鍵字。"
    },
    deleteModal: {
      title: "刪除自訂規則",
      subtitle: "移除該自訂規則並立即熱重載生效分流策略。",
      confirmPrefix: "確定要刪除規則 ",
      confirmSuffix: " 嗎？"
    },
    notify: {
      saveFailed: "儲存自訂規則失敗",
      applyFailed: "自訂規則已儲存，但熱重載失敗"
    }
  },
  connections: {
    title: "網路連線",
    searchPlaceholder: "搜尋主機、IP、規則、鏈路或處理程序...",
    tabs: {
      ariaLabel: "連線狀態篩選",
      active: "活躍",
      closed: "已關閉",
      all: "全部"
    },
    views: {
      ariaLabel: "連線檢視模式",
      list: "清單",
      app: "依應用",
      domain: "依網域"
    },
    filters: {
      button: "篩選",
      ariaLabel: "連線篩選",
      status: "連線狀態",
      network: "網路協定",
      reset: "重設篩選"
    },
    network: {
      ariaLabel: "網路協定篩選",
      all: "全部",
      allOption: "全部協定",
      tcp: "TCP",
      udp: "UDP"
    },
    sort: {
      ariaLabel: "連線排序方式",
      latest: "最新",
      download: "下載量",
      upload: "上傳量",
      speed: "目前速率",
      host: "主機"
    },
    groupSort: {
      total: "總流量",
      speed: "目前速率",
      download: "下載量",
      upload: "上傳量",
      count: "連線數",
      name: "名稱"
    },
    groups: {
      unknownApp: "未知處理程序",
      unknownDomain: "未知主機",
      countOne: "1 條連線",
      countOther: "{{count}} 條連線",
      subdomainsCount: "{{count}} 個子網域",
      closeGroup: "中斷此分組的全部活躍連線"
    },
    quickRule: {
      menuTooltip: "快捷分流規則",
      sectionTitle: "快捷分流規則",
      proxyTarget: "代理出口",
      targetDomain: "網域",
      targetIp: "目標 IP",
      targetProcess: "處理程序",
      scopeDomainSuffix: "網域後綴",
      scopeExactDomain: "完整網域",
      scopeRootDomain: "主網域後綴",
      scopeProcessName: "程序名稱",
      scopeProcessPath: "完整路徑",
      direct: "設為直連",
      proxy: "設為走代理",
      reject: "設為攔截",
      directShort: "直連",
      proxyShort: "代理",
      rejectShort: "攔截",
      setProxyWithTarget: "設為走代理（{{outbound}}）",
      noProxyOutbound: "目前設定檔中沒有可用的代理出口",
      addedFeedback: "已寫入自訂規則並熱重載：{{value}} → {{target}}",
      updatedFeedback: "已更新自訂規則並熱重載：{{value}} → {{target}}",
      viewRules: "檢視規則",
      nonRuleModeHint: "目前非規則模式，自訂分流規則僅在「規則模式」下生效。",
      nonRuleModeShort: "僅規則模式生效"
    },
    stats: {
      active: "活躍連線",
      upload: "上傳",
      download: "下載",
      paused: "已暫停"
    },
    actions: {
      pause: "暫停",
      resume: "繼續",
      closeAll: "全部中斷",
      closeOne: "中斷連線",
      clearClosed: "清除",
      refresh: "重新整理",
      retry: "重試",
      copy: "複製",
      copied: "已複製"
    },
    status: {
      active: "活躍",
      closed: "已關閉"
    },
    detail: {
      title: "連線詳情",
      id: "連線 ID",
      status: "狀態",
      host: "目標主機",
      destination: "目標位址",
      source: "來源位址",
      network: "網路協定",
      inboundType: "入站類型",
      dnsMode: "DNS 模式",
      process: "處理程序路徑",
      rule: "命中規則",
      chain: "代理鏈路",
      upload: "上傳流量",
      download: "下載流量",
      startTime: "開始時間",
      duration: "持續時間"
    },
    closeAllModal: {
      title: "中斷全部活躍連線",
      subtitle: "正在經由 sing-box 傳輸的下載、SSH 工作階段或通話將會立即中斷。",
      body: "確定要立即中斷目前全部 {{count}} 條活躍連線嗎？"
    },
    empty: {
      stoppedTitle: "代理服務未執行",
      stoppedHint: "請先在設定檔頁面匯入並選擇一個設定檔。",
      stoppedHintReady: "目前設定檔已就緒，點擊下方按鈕即可直接啟動核心並監控即時連線。",
      goHome: "前往首頁",
      goProfiles: "前往設定檔",
      connectingTitle: "正在連線至 sing-box...",
      connectingHint: "正在取得即時網路連線清單。",
      errorTitle: "無法載入連線清單",
      errorHint: "無法連線至 sing-box Clash API 控制器。",
      noActiveTitle: "尚無活躍連線",
      noActiveHint: "經過 sing-box 路由的即時網路連線將在此自動顯示。",
      noClosedTitle: "尚無已關閉連線",
      noClosedHint: "在此頁面開啟期間結束的連線將會記錄於此。",
      noAllTitle: "尚無連線記錄",
      noAllHint: "經過 sing-box 路由的活躍與已關閉連線將在此彙總顯示。",
      noSearchResultsTitle: "找不到符合的連線",
      noSearchResultsHint: "請嘗試調整篩選條件或清除搜尋關鍵字。"
    },
    notify: {
      closeFailed: "中斷連線失敗",
      closeAllFailed: "中斷全部連線失敗"
    }
  },
  logs: {
    title: "執行日誌",
    searchPlaceholder: "搜尋日誌關鍵字、網域或錯誤訊息...",
    entryCountOne: "{{count}} 筆日誌",
    entryCountOther: "{{count}} 筆日誌",
    filterAriaLabel: "日誌層級篩選",
    levelAll: "全部",
    levelAllOption: "全部層級",
    paused: "已暫停",
    actions: {
      pause: "暫停",
      resume: "繼續",
      copy: "複製此行日誌",
      copied: "已複製"
    },
    emptyTitle: "尚無日誌",
    emptySearchTitle: "找不到符合的日誌",
    emptyFilteredTitle: "尚無 {{level}} 層級的日誌",
    emptyHint: "啟動或切換設定檔後，執行日誌將在此即時顯示。",
    emptyFilteredHint: "請嘗試調整搜尋關鍵字或日誌層級篩選。",
    exportDialogTitle: "匯出日誌",
    exportFilterName: "日誌檔案",
    notify: {
      exportSuccessTitle: "匯出日誌成功",
      exportSuccessBody: "日誌已儲存至 {{path}}",
      exportFailed: "匯出日誌失敗"
    }
  },
  settings: {
    title: "設定",
    appDescription: "輕量級 sing-box 桌面用戶端，讓設定檔切換、編輯與日誌監控更快速、更輕鬆。",
    actions: {
      resetDefaults: "還原預設",
      applying: "套用中...",
      saved: "已套用"
    },
    general: {
      title: "一般",
      themeTitle: "外觀",
      themeDesc: "選擇淺色模式、深色模式或跟隨系統外觀",
      themeAriaLabel: "外觀主題",
      themes: {
        system: "跟隨系統",
        light: "淺色",
        dark: "深色"
      },
      languageTitle: "語言",
      languageDesc: "選擇 Singland 的介面顯示語言",
      followSystem: "跟隨系統（{{language}}）",
      autostartTitle: "開機自動啟動",
      autostartDesc: "登入系統時自動在背景啟動 Singland",
      trayStyleTitle: "托盤右鍵樣式",
      trayStyleDesc: "右鍵點擊托盤圖示時開啟自繪快捷面板，或切換回系統原生選單",
      trayStyleAriaLabel: "托盤右鍵選單樣式",
      trayStyles: {
        panel: "快捷面板",
        native: "系統選單"
      },
      trayHoverCardTitle: "托盤懸停卡片",
      trayHoverCardDesc: "游標停留在托盤圖示上時顯示精簡的即時狀態與流量卡片，取代系統預設提示",
      cliTitle: "命令列工具",
      cliDesc: "一鍵將 singland-ctl 安裝到 PATH，方便整合 Raycast、Alfred、Waybar、SketchyBar 與腳本",
      cliInstalled: "已安裝",
      cliNotInstalled: "未安裝",
      cliNeedsUpdate: "需要更新連結",
      cliInstall: "安裝命令列工具",
      cliUpdate: "更新連結",
      cliUninstall: "解除安裝",
      cliInstalling: "安裝中...",
      cliRemoving: "移除中...",
      cliBinaryMissing: "目前建置中找不到 singland-ctl 執行檔"
    },
    proxy: {
      title: "代理",
      modeTitle: "代理模式",
      modeDesc: "控制流量的路由方式：依規則分流、全部走全域代理或全部直連",
      modeAriaLabel: "代理模式",
      modes: {
        rule: "規則",
        global: "全域",
        direct: "直連"
      },
      portTitle: "本機代理連接埠",
      portDesc: "用於本機 HTTP 與 SOCKS 代理監聽的連接埠號",
      portError: "請輸入 1 至 65535 之間的有效連接埠號",
      allowLanTitle: "允許區域網路連線",
      allowLanDesc: "允許同一區域網路內的其他裝置透過本機代理連接埠連線",
      systemProxyTitle: "系統代理",
      systemProxyDesc: "自動將系統代理設為本機代理連接埠，並自動略過本機與區域網路位址"
    },
    systemProxy: {
      title: "系統代理",
      enabledTitle: "啟用系統代理",
      bypassTitle: "自訂略過清單",
      bypassDesc: "在內建本機/私網略過規則之外，追加不經由系統代理的自訂網域或 IP。",
      viewBuiltin: "檢視內建規則",
      hideBuiltin: "隱藏內建規則",
      builtinLabel: "一律自動略過的位址：",
      bypassPlaceholder: "*.corp.internal\ngitlab.example.com\n100.64.*",
      bypassHint: "每行輸入一個網域、萬用字元或 IP（亦支援逗號或分號分隔）。儲存後立即生效，無需重啟 sing-box 核心。"
    },
    shortcuts: {
      title: "全域快速鍵",
      recording: "請按下快速鍵...",
      notSet: "未設定",
      actions: {
        toggleSystemProxy: "切換系統代理",
        toggleTun: "切換 TUN 模式",
        toggleMode: "切換規則 / 全域模式",
        toggleCore: "啟動 / 停止核心"
      },
      descriptions: {
        toggleSystemProxy: "在任意視窗快速開啟或關閉系統代理。",
        toggleTun: "快速開啟或關閉 TUN 虛擬網卡模式。",
        toggleMode: "在規則模式與全域模式之間快速切換。",
        toggleCore: "快速啟動或停止 sing-box 核心。"
      }
    },
    tun: {
      title: "TUN 模式",
      enabledTitle: "啟用 TUN 模式",
      enabledDesc: "透過虛擬網路卡接管系統全部網路流量，涵蓋不支援代理設定的應用程式",
      stackTitle: "協定堆疊",
      stackDesc: "選擇虛擬網路卡處理網路封包的方式",
      stackAriaLabel: "TUN 協定堆疊",
      stacks: {
        mixed: "Mixed",
        system: "System",
        gvisor: "gVisor"
      },
      strictRouteTitle: "嚴格路由",
      strictRouteDesc: "防止部分流量略過虛擬網路卡導致外洩",
      mtuTitle: "MTU",
      mtuDesc: "虛擬網路卡的最大傳輸單位大小",
      mtuError: "請輸入 1280 至 65535 之間的有效 MTU 值"
    },
    dns: {
      title: "DNS 與快取管理",
      status: {
        strategy: "解析策略",
        fakeip: "FakeIP",
        cacheDb: "cache.db",
        enabled: "已啟用",
        disabled: "未啟用",
        cacheEmpty: "尚未產生",
        overridden: "已覆寫",
        noProfile: "請先在首頁選擇一個設定檔，以檢視目前生效的 DNS 與 FakeIP 狀態。"
      },
      strategies: {
        ipv4_only: "僅 IPv4",
        prefer_ipv4: "優先 IPv4",
        prefer_ipv6: "優先 IPv6",
        ipv6_only: "僅 IPv6",
        default: "跟隨設定"
      },
      roles: {
        remote: "遠端",
        direct: "直連",
        fakeip: "FakeIP",
        bootstrap: "引導",
        special: "內建",
        other: "DNS"
      },
      fakeipTunHint:
        "目前已啟用 FakeIP 但尚未開啟 TUN 模式。建議開啟 TUN 模式以讓系統應用程式完整使用 FakeIP 解析。",
      disableIpv6Title: "停用 IPv6 解析",
      disableIpv6Desc: "執行期強制僅解析 IPv4（ipv4_only），不修改磁碟上的原始設定檔",
      fakeipModeTitle: "FakeIP 模式",
      fakeipModeDesc: "在執行期覆寫 FakeIP 行為：跟隨設定、強制啟用或強制停用",
      fakeipModeAriaLabel: "FakeIP 執行模式",
      fakeipModes: {
        profile: "跟隨設定",
        enabled: "強制啟用",
        disabled: "強制停用"
      },
      disableCacheTitle: "停用 DNS 記憶體快取",
      disableCacheDesc: "關閉 sing-box 記憶體 DNS 快取，便於排查 DNS 污染或過期解析記錄",
      customUpstreamTitle: "自訂 DoH / DoT 上游",
      customUpstreamDesc: "在執行期覆寫上游 DNS 伺服器，不修改原始設定檔，切換設定不遺失",
      remoteServerLabel: "遠端 / 代理 DNS 上游",
      directServerLabel: "直連 / 國內 DNS 上游（選填）",
      directServerPlaceholder: "留空則沿用原設定的直連 DNS（如 https://dns.alidns.com/dns-query）",
      invalidUrlError:
        "請輸入有效的 DNS 位址，支援 https://、tls://、quic://、h3://、udp:// 或 tcp://",
      upstreamRequiredError: "請至少填寫遠端或直連 DNS 上游中的一項",
      upstreamHint:
        "支援 DoH（https://）、DoH3（h3://）、DoT（tls://）、DoQ（quic://）、UDP 與 TCP。網域上游會自動補齊引導解析器，避免死循環。",
      cacheActionsTitle: "FakeIP 與 cache.db 維護",
      cacheActionsDesc:
        "即時重新整理記憶體 FakeIP 對應，或一鍵清理 cache.db（FakeIP / 已選節點 / 規則集快取）以修復快取錯亂",
      actions: {
        refresh: "重新整理",
        flushFakeip: "重新整理 FakeIP",
        clearCache: "清理 cache.db",
        clearCacheWithSize: "清理 cache.db ({{size}})"
      },
      feedback: {
        fakeipFlushed: "FakeIP 快取已清除",
        cacheCleared: "cache.db 已清理",
        cacheClearedRestarted: "cache.db 已清理並重新啟動核心"
      },
      clearModal: {
        title: "清理 sing-box cache.db",
        subtitle: "將重設持久化的 FakeIP 對應、策略組已選節點記憶與遠端規則集快取。",
        body: "此操作會同時刪除本機與特權服務執行目錄中的 cache.db 檔案。如果 sing-box 目前正在執行，將先安全停止並自動重新啟動。",
        confirm: "確認清理"
      },
      notify: {
        flushFakeipFailedTitle: "清除 FakeIP 快取失敗",
        clearCacheFailedTitle: "清理 cache.db 失敗"
      }
    },
    proxySection: {
      title: "代理與系統代理"
    },
    tools: {
      title: "快捷鍵與工具"
    },
    about: {
      title: "更新與關於",
      coreVersion: "sing-box v{{version}}"
    },
    resetModal: {
      proxyTitle: "還原代理與系統代理預設設定",
      proxySubtitle: "僅重設代理模式、連接埠、區網共享、系統代理與自訂繞過清單。",
      proxyBody: "不會影響 TUN 模式、外觀、快捷鍵或更新設定。確定要還原預設嗎？",
      tunTitle: "還原 TUN 模式預設設定",
      tunSubtitle: "僅重設 TUN 開關、協定堆疊、嚴格路由與 MTU。",
      tunBody: "不會影響代理連接埠、系統代理、繞過清單或其他設定。確定要還原預設嗎？"
    },
    updates: {
      title: "更新",
      autoCheckTitle: "自動檢查更新",
      autoCheckDesc: "啟動應用程式時及背景定期從 GitHub Releases 檢查新版本",
      autoDownloadTitle: "自動背景下載更新",
      autoDownloadDesc: "發現新版本時於背景自動下載並驗證簽章，就緒後由您決定何時重新啟動安裝",
      includePrereleaseTitle: "接收預覽版更新",
      includePrereleaseDesc: "包含發佈於 GitHub Pre-releases 中的測試版與預覽版本"
    },
    bookmarks: {
      ariaLabel: "系統設定分區書籤"
    },
    notify: {
      saveFailedTitle: "儲存設定失敗",
      applyFailedTitle: "設定已儲存，但套用失敗",
      autostartFailedTitle: "更新開機自動啟動設定失敗",
      systemProxyFailedTitle: "切換系統代理失敗",
      updaterFailedTitle: "儲存更新設定失敗"
    }
  },
  endpoints: {
    title: "內網組網",
    subtitle: "原生管理 sing-box 的 Tailscale 與 WireGuard 端點，與代理分流無衝突共存。",
    searchPlaceholder: "搜尋標籤、對端位址、主機名稱、控制伺服器或備註...",
    tabs: {
      ariaLabel: "依端點類型篩選",
      all: "全部",
      tailscale: "Tailscale",
      wireguard: "WireGuard"
    },
    stats: {
      active: "生效端點",
      tailscale: "Tailscale",
      wireguard: "WireGuard"
    },
    actions: {
      addTailscale: "新增 Tailscale",
      more: "更多操作",
      addWireGuard: "新增 WireGuard",
      importWgConf: "匯入 .conf",
      exportWg: "匯出",
      diagnose: "診斷",
      refresh: "重新整理",
      edit: "編輯",
      delete: "刪除",
      resetState: "重設登入",
      openAuthUrl: "開啟登入授權",
      copyAuthUrl: "複製連結",
      copied: "已複製",
      applying: "套用中...",
      saved: "已套用",
      generateKeypair: "產生金鑰對",
      addPeer: "新增對端",
      removePeer: "移除",
      openProfileEditor: "在設定檔中編輯"
    },
    badges: {
      profile: "來自設定檔",
      overridden: "已被託管覆寫",
      systemInterface: "系統網路卡",
      needsAuth: "等待授權登入",
      connected: "已連線",
      error: "異常"
    },
    card: {
      controlUrl: "控制伺服器",
      hostname: "裝置名稱",
      exitNode: "出口節點",
      addresses: "本機位址",
      peers: "對端節點",
      peerCountOne: "1 個對端",
      peerCountOther: "{{count}} 個對端",
      routeCidrs: "自動分流網段",
      detour: "前置代理",
      mtu: "MTU",
      authBannerTitle: "Tailscale 需要瀏覽器授權登入",
      authBannerHint: "點擊下方按鈕於瀏覽器中完成裝置認證，認證後將自動接入您的 Tailnet。",
      overriddenHint: "目前存在相同標籤的託管端點，執行期以託管設定為準。"
    },
    empty: {
      title: "尚無組網端點",
      hint: "新增 Tailscale 或 WireGuard 端點，無需切換外部用戶端即可在同一 sing-box 核心下實現內網組網與代理分流共存。",
      noMatchTitle: "找不到符合的端點",
      noMatchHint: "請嘗試清除搜尋關鍵字或切換類型篩選。"
    },
    tunGuide: {
      title: "建議開啟 TUN 模式以存取組網端點",
      desc: "目前有啟用中的使用者態組網端點。開啟 TUN 模式後，本機應用程式即可直接存取組網網段與 MagicDNS，無需開啟系統代理。",
      descWithSystemProxy: "目前僅開啟了系統代理，但系統代理會略過多數私網/組網位址且不涵蓋 SSH、遠端桌面等非 HTTP 應用。建議開啟 TUN 模式以完整存取組網端點。",
      enableAction: "一鍵開啟 TUN 模式",
      enablingAction: "正在開啟 TUN...",
      openSettings: "TUN 設定",
      dismiss: "暫不提示"
    },
    form: {
      addTitle: "新增端點",
      editTitle: "編輯端點",
      subtitle: "執行時自動注入 sing-box 設定中，不會修改磁碟上的原始設定檔。",
      typeLabel: "端點類型",
      tagLabel: "端點標籤 (Tag)",
      tagPlaceholder: "例如 ts-home 或 wg-office",
      tagTip: "自動產生的 sing-box 唯一識別碼，供分流規則參照或覆寫設定檔同名端點，一般無需修改。",
      remarkLabel: "名稱（選填）",
      remarkPlaceholder: "例如 家庭 Tailnet 或 公司內網",
      enabledLabel: "啟用此端點",
      detourLabel: "前置代理 Detour（選填）",
      detourNone: "直連（不使用前置代理）",
      detourCustom: "自訂標籤...",
      autoRouteLabel: "自動注入路由分流規則",
      autoRouteDesc: "自動將下方網段流量路由至該端點，無需手動修改設定檔的 route.rules。",
      routeCidrsLabel: "自動分流網段 (CIDR)",
      routeCidrsPlaceholder: "100.64.0.0/10, fd7a:115c:a1e0::/48",
      routeCidrsTip: "多個 IPv4/IPv6 網段請以逗號分隔。",
      tunHint: "目前未開啟 TUN 模式：使用者態端點儲存後，建議開啟 TUN 模式以便本機應用程式直接存取組網位址與 MagicDNS。",
      advancedTitle: "進階選項",
      tailscale: {
        sectionTitle: "Tailscale / Headscale 連線",
        controlUrlLabel: "控制伺服器位址 (Control URL)",
        controlUrlPlaceholder: "https://controlplane.tailscale.com",
        controlUrlTip: "官方 Tailscale 維持預設即可；自建 Headscale 請填寫您的伺服器位址。",
        authKeyLabel: "預先認證金鑰 Auth Key（選填）",
        authKeyPlaceholder: "tskey-auth-...",
        authKeyTip: "可留空。留空時啟動 sing-box 後會自動擷取瀏覽器登入連結並顯示於端點卡片上。",
        hostnameLabel: "裝置主機名稱（選填）",
        hostnamePlaceholder: "singland-desktop",
        magicDnsLabel: "啟用 MagicDNS",
        magicDnsDesc: "自動注入 Tailscale DNS 伺服器並將 Tailnet 網域後綴交由其解析。",
        magicDnsDomainsLabel: "MagicDNS 網域後綴",
        magicDnsDomainsPlaceholder: ".ts.net",
        acceptRoutesLabel: "接收子網路由 (Accept Routes)",
        acceptRoutesDesc: "接收 Tailnet 中其他節點通告的內網子網路由。",
        exitNodeLabel: "出口節點 Exit Node（選填）",
        exitNodePlaceholder: "節點名稱或 Tailscale IP",
        exitNodeAllowLanLabel: "使用出口節點時允許存取區域網路",
        advertiseRoutesLabel: "通告本機子網路由（選填）",
        advertiseRoutesPlaceholder: "192.168.1.0/24",
        advertiseExitNodeLabel: "作為出口節點通告",
        ephemeralLabel: "暫時節點 (Ephemeral)",
        ephemeralDesc: "離線後控制伺服器自動清理該裝置記錄。",
        systemInterfaceLabel: "使用系統虛擬網路卡",
        systemInterfaceDesc: "建立原生系統網路卡（需要管理員權限）。建議保持關閉以使用零衝突使用者空間模式。",
        systemInterfaceNameLabel: "網路卡名稱（選填）",
        systemInterfaceMtuLabel: "網路卡 MTU（0 表示自動）",
        acceptDefaultResolversLabel: "接收預設 DNS 解析器",
        udpTimeoutLabel: "UDP 逾時（選填）"
      },
      wireguard: {
        sectionTitle: "本機介面設定",
        addressLabel: "本機介面位址 (CIDR)",
        addressPlaceholder: "10.0.0.2/32, fd00::2/128",
        privateKeyLabel: "私鑰 (Private Key)",
        privateKeyPlaceholder: "Base64 格式 WireGuard 私鑰",
        generatedPublicKeyLabel: "對應公鑰（可複製到伺服器端 Peer 設定）",
        mtuLabel: "MTU",
        listenPortLabel: "監聽連接埠（0 表示自動）",
        peersTitle: "對端節點 (Peers)",
        peerIndex: "對端 #{{index}}",
        peerAddressLabel: "伺服器位址",
        peerAddressPlaceholder: "203.0.113.1 或 vpn.example.com",
        peerPortLabel: "連接埠",
        peerPublicKeyLabel: "對端公鑰 (Public Key)",
        peerPublicKeyPlaceholder: "Base64 格式對端公鑰",
        peerPskLabel: "預先共用金鑰 Pre-Shared Key（選填）",
        peerAllowedIpsLabel: "允許路由 IP (Allowed IPs)",
        peerAllowedIpsPlaceholder: "0.0.0.0/0, ::/0",
        peerKeepaliveLabel: "心跳保活間隔（秒）",
        peerReservedLabel: "Reserved 保留位元組（選填，如 1, 2, 3）",
        systemLabel: "使用系統虛擬網路卡",
        systemDesc: "使用系統原生 WireGuard 網路卡（需要管理員權限）。建議保持關閉以使用使用者空間模式。",
        interfaceNameLabel: "網路卡名稱（選填）",
        udpTimeoutLabel: "UDP 逾時（選填）"
      },
      errors: {
        tagRequired: "請輸入不含空格的唯一端點標籤",
        tagDuplicate: "已存在相同標籤的端點",
        controlUrlInvalid: "請輸入有效的 http:// 或 https:// 控制伺服器位址",
        wgAddressRequired: "請至少輸入一個有效的本機 IP/CIDR 位址",
        wgPrivateKeyRequired: "請填寫 WireGuard 私鑰",
        wgPeerRequired: "至少需要設定一個對端節點",
        wgPeerInvalid: "每個對端都需要有效的伺服器位址、連接埠（1-65535）及公鑰",
        wgMtuInvalid: "MTU 必須在 1280 至 65535 之間",
        wgReservedInvalid: "Reserved 需留空或填寫 3 個以逗號分隔的位元組值（0-255）"
      }
    },
    deleteModal: {
      title: "刪除端點",
      subtitle: "此操作將從 Singland 設定中移除該託管端點。",
      confirmPrefix: "確定要刪除端點 ",
      confirmSuffix: " 嗎？"
    },
    resetModal: {
      title: "重設 Tailscale 登入狀態",
      subtitle: "將清除本機快取的 Tailscale 節點憑證，以便重新認證或切換帳號。",
      confirmPrefix: "確定要重設 ",
      confirmSuffix: " 的已儲存登入狀態嗎？"
    },
    probe: {
      title: "快捷網路診斷",
      placeholder: "100.64.0.10:22、nas.ts.net 或 http://10.0.0.1:8080",
      test: "測試",
      coreStopped: "請先啟動 sing-box 核心後再測試該端點連線能力。",
      endpointDisabled: "請先啟用該端點後再測試連線能力。",
      reachable: "可達",
      unreachable: "不可達",
      dnsResolved: "DNS 解析成功",
      failed: "測試失敗",
      resolvedTo: "解析結果：",
      modes: {
        auto: "自動",
        tcp: "TCP",
        http: "HTTP",
        dns: "DNS"
      }
    },
    exportModal: {
      title: "匯出 WireGuard 設定",
      subtitle: "儲存為標準 wg-quick .conf 檔案，或使用行動端 WireGuard 用戶端掃碼匯入。",
      secretWarning: "匯出的設定與 QR Code 包含您的 WireGuard 私鑰，請妥善保管切勿外洩。",
      qrAriaLabel: "WireGuard 設定 QR Code",
      qrHint: "使用 WireGuard 手機用戶端直接掃描即可匯入。",
      showKey: "顯示私鑰",
      hideKey: "隱藏私鑰",
      saveFile: "儲存為 .conf 檔案",
      copyText: "複製 .conf",
      notifySuccessTitle: "已匯出 WireGuard 設定",
      notifySuccessBody: ".conf 設定檔已成功儲存。",
      notifyFailedTitle: "匯出 WireGuard 設定失敗"
    },
    notify: {
      saveFailedTitle: "儲存端點失敗",
      keypairFailedTitle: "產生 WireGuard 金鑰對失敗",
      importFailedTitle: "解析 WireGuard 設定失敗",
      importSuccessTitle: "已匯入 WireGuard 設定",
      importSuccessBody: "介面與對端節點欄位已自動填入。",
      resetStateSuccessTitle: "已清除 Tailscale 狀態",
      resetStateSuccessBody: "請使用預先認證金鑰或瀏覽器登入連結重新認證。",
      resetStateFailedTitle: "清除 Tailscale 狀態失敗"
    }
  },
  dns: {
    title: "DNS",
    stats: {
      servers: "DNS 伺服器"
    },
    sections: {
      effective: "目前生效 DNS",
      overrides: "執行期覆寫",
      maintenance: "快取維護"
    },
    tabs: {
      ariaLabel: "DNS 分區切換",
      settings: "DNS 設定",
      hosts: "自訂 Hosts"
    },
    hosts: {
      searchPlaceholder: "搜尋網域、IP 位址或備註...",
      bannerTitle: "執行期自訂 Hosts 對應",
      bannerDesc: "無需修改系統 hosts 檔案，執行時直接注入 sing-box DNS 與路由解析規則，優先級高於 MagicDNS 與 FakeIP，在 TUN 與系統代理模式下皆可生效。",
      actions: {
        add: "新增對應",
        batchImport: "批次匯入",
        copyText: "複製為 hosts"
      },
      empty: {
        title: "尚無自訂 Hosts 對應",
        hint: "將內網網域（如 gitlab.corp.local）對應至 Tailscale、WireGuard 或區域網路 IP，無需修改系統 hosts 檔案。"
      },
      modal: {
        addTitle: "新增 Hosts 對應",
        editTitle: "編輯 Hosts 對應",
        subtitle: "執行時自動注入 sing-box hosts DNS 伺服器，不更動系統與原始設定檔。",
        domainLabel: "網域 (Hostname)",
        domainPlaceholder: "例如 gitlab.corp.local",
        ipsLabel: "目標 IP 位址",
        ipsPlaceholder: "例如 100.64.0.12, fd7a:115c:a1e0::12",
        ipsHint: "支援多個 IPv4 / IPv6 位址，以逗號或空格分隔。",
        remarkLabel: "備註（選填）",
        remarkPlaceholder: "例如 辦公室 Tailscale GitLab",
        enabledLabel: "啟用此對應"
      },
      importModal: {
        title: "批次匯入 Hosts",
        subtitle: "貼上標準 /etc/hosts 格式文字，自動解析並合併至目前對應清單。",
        textLabel: "Hosts 文字內容",
        placeholder: "# 公司內網 Tailnet\n100.64.0.12 gitlab.corp.local git.corp.local # GitLab\n10.10.0.5   db.internal",
        hint: "支援 # 註解（行尾註解自動保留為備註）、單行多網域以及同網域多行 IPv4/IPv6 自動合併。",
        confirm: "解析並合併"
      },
      deleteModal: {
        title: "刪除 Hosts 對應",
        subtitle: "將從 Singland 設定中移除此執行期 DNS 對應。",
        confirmPrefix: "確定要刪除網域 ",
        confirmSuffix: " 的對應嗎？"
      },
      errors: {
        domainInvalid: "請輸入有效的精確網域（不含空格、萬用字元或通訊協定）",
        domainDuplicate: "此網域的對應已存在",
        ipsRequired: "請至少填寫一個 IPv4 或 IPv6 位址"
      },
      notify: {
        saveFailedTitle: "儲存自訂 Hosts 失敗",
        importSuccessTitle: "已匯入自訂 Hosts",
        importSuccessBody: "已成功解析並合併 {{count}} 筆網域對應。"
      }
    }
  },
  updater: {
    badgeTooltip: "發現新版本 v{{version}}",
    lastChecked: "上次檢查：{{time}}",
    status: {
      upToDate: "已是最新版本",
      ready: "已就緒，可安裝",
      error: "檢查失敗"
    },
    actions: {
      checkForUpdates: "檢查更新",
      updateToVersion: "更新至 v{{version}}",
      restartToVersion: "重新啟動更新至 v{{version}}",
      downloadingProgress: "下載中 {{percent}}%",
      downloadAndInstall: "下載並安裝",
      installAndRestart: "安裝並重新啟動",
      downloading: "下載中...",
      installing: "安裝中...",
      downloadOnGithub: "前往 GitHub 下載",
      viewOnGithub: "在 GitHub 檢視",
      skipVersion: "略過此版本",
      later: "稍後提醒",
      retry: "重試"
    },
    modal: {
      checkingTitle: "正在檢查更新",
      checkingDesc: "正在從 GitHub Releases 取得 Singland 最新版本資訊...",
      upToDateTitle: "已是最新版本",
      upToDateDesc: "目前 Singland v{{version}} 已是最新版本。",
      availableTitle: "發現新版本",
      downloadingTitle: "正在下載更新",
      downloadingDesc: "正在從 GitHub 下載更新套件並驗證簽章...",
      readyTitle: "更新已就緒",
      readyDesc: "更新套件已下載並驗證通過。安裝前會自動停止 sing-box 並重新啟動應用程式。",
      installingTitle: "正在安裝更新",
      installingDesc: "正在停止 sing-box 並啟動安裝程式...",
      errorTitle: "檢查更新失敗",
      errorFallback: "無法連線至 GitHub 取得更新資訊，請檢查網路或代理後重試。",
      manualDownloadHint: "目前版本或系統安裝套件格式暫不支援應用程式內覆寫更新，可點擊下方按鈕前往 GitHub 手動下載。",
      releaseNotes: "更新日誌",
      noReleaseNotes: "該版本暫未提供更新說明。"
    },
    notify: {
      availableTitle: "發現 Singland 新版本",
      availableBody: "GitHub 已發佈新版本 v{{version}}。",
      readyTitle: "Singland 更新已就緒",
      readyBody: "新版本 v{{version}} 已下載完成，開啟應用程式即可安裝並重新啟動。"
    }
  },
  duration: {
    justNow: "剛剛",
    minuteOne: "1 分鐘前",
    minuteOther: "{{count}} 分鐘前",
    hourOne: "1 小時前",
    hourOther: "{{count}} 小時前",
    dayOne: "1 天前",
    dayOther: "{{count}} 天前",
    monthOne: "1 個月前",
    monthOther: "{{count}} 個月前",
    longAgo: "很久以前"
  }
};
