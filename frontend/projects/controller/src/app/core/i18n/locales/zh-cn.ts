import { TranslationSchema } from "../i18n.types";

export const zhCN: TranslationSchema = {
  common: {
    confirm: "确认",
    cancel: "取消",
    close: "关闭",
    add: "新增",
    update: "更新",
    edit: "编辑",
    delete: "删除",
    export: "导出",
    clear: "清空",
    loading: "加载中",
    error: "错误",
    unknown: "未知",
    language: "语言"
  },
  nav: {
    ariaLabel: "主导航",
    home: "概览",
    profiles: "配置",
    nodes: "节点",
    rules: "规则",
    connections: "连接",
    logs: "日志",
    dns: "DNS",
    endpoints: "组网",
    settings: "设置",
    singboxStart: "启动 sing-box",
    singboxStop: "停止 sing-box",
    singboxRestart: "重启 sing-box",
    singboxNoProfile: "请先选择一个配置",
    singboxStartFailed: "启动 sing-box 失败",
    singboxStopFailed: "停止 sing-box 失败",
    singboxRestartFailed: "重启 sing-box 失败"
  },
  window: {
    minimize: "最小化",
    maximize: "最大化",
    restore: "还原",
    close: "关闭"
  },
  home: {
    title: "概览",
    status: {
      running: "运行中",
      starting: "启动中...",
      restarting: "重启中...",
      stopping: "停止中...",
      stopped: "已停止"
    },
    traffic: {
      title: "实时流量",
      ariaLabel: "实时下载与上传速率曲线",
      idle: "未运行",
      idleHint: "启动 sing-box 后将在此显示实时流量"
    },
    metrics: {
      downloadTotal: "累计下载",
      uploadTotal: "累计上传",
      activeConnections: "活跃连接",
      viewConnections: "查看连接详情",
      memory: "内存占用",
      coreMemory: "sing-box 内核"
    },
    summary: {
      currentProfile: "当前配置",
      noProfile: "未选择配置",
      manageProfiles: "管理",
      currentNode: "当前节点",
      directMode: "直连模式",
      switchNode: "切换"
    },
    settings: {
      title: "代理设置",
      moreSettings: "全部代理设置",
      openSystemProxySettings: "系统代理与绕过设置",
      openTunSettings: "TUN 高级设置",
      systemProxyShort: "自动配置系统代理",
      tunShort: "通过虚拟网卡接管全部流量",
      portShort: "本地 HTTP / SOCKS 端口",
      allowLanShort: "允许同局域网设备连接"
    },
    devTools: {
      shellAriaLabel: "终端命令格式",
      copyProxyCmd: "复制终端代理命令",
      copied: "已复制"
    },
    lanShare: {
      inlineLabel: "局域网代理地址",
      copy: "复制",
      openGuide: "二维码与引导",
      modalTitle: "局域网共享引导",
      modalSubtitle: "将同一局域网内的手机、平板或游戏机接入本机代理。",
      coreStoppedWarning: "sing-box 内核尚未运行，请先启动内核后再从其他设备连接。",
      recommended: "推荐",
      ipLabel: "服务器 / IP 地址",
      portLabel: "端口",
      formats: {
        http: "HTTP",
        socks5: "SOCKS5",
        hostPort: "IP:端口"
      },
      stepsTitle: "配置步骤",
      stepsIos: "设置 → 无线局域网 → 点击当前 Wi-Fi 右侧 (i) → 配置代理 → 手动，填写服务器与端口。",
      stepsAndroid: "WLAN → 当前网络详情 → 编辑 → 代理 → 手动，填写主机名与端口。",
      stepsConsole: "网络设置 → 代理服务器 → 开启，填写 IP 地址与端口。",
      firewallHint: "如果局域网设备无法连接，请检查系统防火墙是否放行该监听端口。",
      noAddressFound: "未检测到可用的局域网 IPv4 地址。"
    },
    profiles: {
      title: "配置文件"
    },
    bookmarks: {
      ariaLabel: "首页分区书签"
    }
  },
  profiles: {
    title: "配置管理",
    actions: {
      add: "新增",
      importLocal: "导入本地文件"
    },
    status: {
      importing: "导入中...",
      updating: "更新中..."
    },
    drop: {
      title: "拖放配置文件到此处",
      hint: "松开即可导入 sing-box 或自动转换 clash 配置"
    },
    empty: {
      title: "暂无配置",
      hint: "支持拖放 sing-box、clash 配置文件，或点击下方按钮导入本地配置与订阅。",
      add: "新增配置"
    },
    item: {
      active: "使用中",
      options: "配置选项",
      clashBadge: "Clash",
      clashConvertedTooltip: "由 Clash YAML 转换而来",
      dragToReorder: "拖动排序"
    },
    menu: {
      rename: "重命名",
      openInEditor: "在编辑器中打开",
      delete: "删除"
    },
    renameModal: {
      title: "重命名配置"
    },
    deleteModal: {
      title: "删除配置",
      subtitle: "此操作将移除该配置及其存储的文件。",
      confirmPrefix: "确定要删除 ",
      confirmSuffix: " 吗？"
    },
    form: {
      name: "名称",
      namePlaceholder: "我的配置",
      errorNameExists: "名称已存在",
      errorNameRequired: "请输入配置名称"
    },
    subscription: {
      badge: "订阅",
      addAction: "导入订阅",
      addTitle: "导入订阅链接",
      editTitle: "订阅设置",
      deepLinkSubtitle: "来自浏览器链接的导入请求，请确认订阅地址后再导入。",
      importAction: "导入",
      importingStatus: "正在下载并转换订阅配置...",
      urlLabel: "订阅链接",
      urlPlaceholder: "https://example.com/subscription",
      namePlaceholderOptional: "可选（留空自动识别）",
      autoUpdateLabel: "自动更新",
      autoUpdateHint: "按设定的时间间隔在后台自动拉取最新配置",
      intervalLabel: "更新间隔",
      hoursUnit: "小时",
      updateNow: "立即更新",
      updateAll: "全部更新",
      editSettings: "订阅设置",
      expireLabel: "到期 {{date}}",
      errorUrlRequired: "请输入订阅链接",
      errorInvalidUrl: "订阅链接必须以 http:// 或 https:// 开头",
      errorIntervalRange: "更新间隔须在 1 到 720 小时之间",
      importSuccessTitle: "订阅导入成功",
      updateSuccessTitle: "订阅更新成功",
      updateFailedTitle: "订阅更新失败",
      updateAllSuccessTitle: "订阅已全部更新",
      updateAllSuccessBody: "已成功更新 {{count}} 个订阅。",
      updateAllPartialTitle: "部分订阅更新失败",
      updateAllPartialBody: "{{succeeded}} 个更新成功，{{failed}} 个失败。"
    },
    notify: {
      openEditorFailed: "打开编辑器失败",
      deleteFailed: "删除配置失败",
      changeFailed: "切换配置失败",
      hotReloadFailed: "配置文件热重载失败",
      addProfileFailed: "新增配置失败",
      clashConvertedTitle: "Clash 配置已转换",
      clashConvertedBody: "已将 {{name}} 转换为 sing-box 配置。",
      clashConvertedWithWarnings: "已转换 {{name}}（跳过 {{count}} 项不兼容配置）。",
      privilegeRequiredTitle: "需要管理员权限",
      privilegeRequiredBody:
        "当前配置启用了 TUN 或特权网络能力，请允许系统权限授权以完成后台服务启动。"
    },
    error: {
      profileNotFound: "未找到配置",
      fileNotFound: "未找到配置文件"
    }
  },
  nodes: {
    title: "代理节点",
    searchPlaceholder: "搜索节点...",
    selected: "已选中",
    countOne: "{{count}} 个节点",
    countOther: "{{count}} 个节点",
    actions: {
      testAll: "全部测速",
      test: "测速",
      testGroup: "测试分组延迟",
      testNode: "测试节点延迟",
      hideTimeout: "隐藏超时",
      hideTimeoutTooltip: "隐藏测速超时的节点（保留当前已选节点）",
      collapseAll: "全部折叠",
      expandAll: "全部展开",
      refresh: "刷新",
      retry: "重试"
    },
    sort: {
      ariaLabel: "节点排序方式",
      default: "默认",
      latency: "延迟"
    },
    groupTabs: {
      ariaLabel: "节点分组书签"
    },
    mode: {
      ariaLabel: "代理模式",
      rule: "规则",
      global: "全局",
      direct: "直连",
      directNotice: "当前处于直连模式，所有网络流量将绕过代理节点直接连接。",
      globalBadge: "全局出口"
    },
    delay: {
      timeout: "超时"
    },
    empty: {
      stoppedTitle: "代理服务未运行",
      stoppedHint: "请先在配置页面导入并选择一个配置文件。",
      stoppedHintReady: "当前配置已就绪，点击下方按钮即可直接启动内核并切换节点。",
      goHome: "前往首页",
      goProfiles: "前往配置文件",
      connectingTitle: "正在连接 sing-box...",
      connectingHint: "正在获取代理分组与可用节点列表。",
      errorTitle: "无法加载节点列表",
      errorHint: "无法连接到 sing-box Clash API 控制器。",
      noGroupsTitle: "暂无可选节点分组",
      noGroupsHint: "当前启用的配置未定义 selector 或 urltest 节点分组。",
      noSearchResultsTitle: "未找到匹配的节点",
      noSearchResultsHint: "请尝试调整或清空搜索关键词。"
    },
    notify: {
      selectFailed: "切换节点失败",
      delayFailed: "延迟测试失败",
      modeSwitchFailed: "切换代理模式失败"
    }
  },
  rules: {
    title: "分流规则",
    searchPlaceholder: {
      active: "搜索规则条件、类型或出口...",
      custom: "搜索自定义规则内容、出口或备注...",
      ruleSets: "搜索规则集标签、URL 或路径..."
    },
    tabs: {
      ariaLabel: "规则视图切换",
      active: "生效规则",
      custom: "自定义规则",
      ruleSets: "规则集"
    },
    stats: {
      activeRules: "生效规则",
      customRules: "自定义规则",
      ruleSets: "规则集",
      finalPrefix: "默认出口: {{target}}"
    },
    filter: {
      targetAriaLabel: "按出口筛选",
      allTargets: "全部出口",
      ruleSetTypeAriaLabel: "按规则集类型筛选",
      allTypes: "全部类型"
    },
    actions: {
      add: "新增规则",
      refresh: "刷新",
      retry: "重试",
      edit: "编辑",
      delete: "删除",
      moveUp: "上移",
      moveDown: "下移",
      dragToReorder: "拖动调整优先级",
      toggleEnable: "启用或禁用规则",
      copy: "复制",
      copied: "已复制",
      applying: "应用中...",
      saved: "已应用"
    },
    types: {
      domain: "完整域名",
      domain_suffix: "域名后缀",
      domain_keyword: "域名关键词",
      domain_regex: "域名正则",
      ip_cidr: "目标 IP/CIDR",
      source_ip_cidr: "源 IP/CIDR",
      port: "目标端口",
      process_name: "进程名称",
      process_path: "进程路径",
      rule_set: "规则集"
    },
    ruleAction: {
      route: "路由",
      reject: "拒绝"
    },
    badges: {
      final: "兜底",
      invert: "反转",
      disabled: "已禁用",
      missingTarget: "当前配置无此目标",
      builtinGeoip: "内置 GeoIP",
      builtinGeosite: "内置 Geosite",
      inlineRulesCount: "{{count}} 条规则",
      noCondition: "匹配全部"
    },
    ruleSetTypes: {
      remote: "远程",
      local: "本地",
      inline: "内联"
    },
    form: {
      addTitle: "新增自定义规则",
      editTitle: "编辑自定义规则",
      subtitle: "在规则模式下优先于配置文件规则生效，不会修改原始配置文件。",
      typeLabel: "匹配类型",
      appTypeLabel: "应用程序",
      processMatchByLabel: "匹配方式",
      processMatchScopes: {
        process_name: "按进程名（推荐）",
        process_path: "按完整路径"
      },
      processTips: {
        process_name: "按进程名匹配，软件更新后依然有效（推荐）；支持使用逗号分隔多个。",
        process_path: "仅匹配该具体路径，适合区分多版本软件或 node/python 等同名程序；支持使用逗号分隔多个。"
      },
      valueLabel: "匹配内容",
      valueTip: "支持使用逗号分隔多个匹配项。",
      actionLabel: "命中动作",
      outboundLabel: "目标出口",
      outboundPlaceholder: "例如 direct、Proxy",
      outboundCustomOption: "自定义标签...",
      invertLabel: "反转匹配",
      invertDesc: "仅匹配不符合上述条件的流量",
      enabledLabel: "启用该规则",
      remarkLabel: "备注（可选）",
      remarkPlaceholder: "例如 公司内网直连",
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
        valueRequired: "请输入至少一个匹配值",
        invalidPort: "端口必须为 1 至 65535 之间的整数",
        invalidCidr: "请输入有效的 IP 或 CIDR（如 1.1.1.1 或 10.0.0.0/8）",
        invalidRegex: "正则表达式语法无效",
        outboundRequired: "请选择或输入目标出口"
      }
    },
    appPicker: {
      tabsAriaLabel: "本机应用列表筛选",
      tabs: {
        apps: "应用",
        recent: "最近使用",
        all: "全部进程"
      },
      searchPlaceholder: "搜索应用名称、进程名或路径...",
      browse: "浏览...",
      browseTooltip: "直接从本机选择可执行文件",
      browseDialogTitle: "选择本机应用程序",
      browseFallback: "浏览本地文件...",
      exeFilterName: "可执行文件",
      appFilterName: "应用程序",
      loading: "正在扫描运行中的应用...",
      emptySearch: "未找到匹配的应用",
      emptyRecent: "暂无最近使用记录",
      emptyList: "未检测到运行中的进程",
      badges: {
        active: "活跃连接",
        running: "运行中",
        hasRule: "已有规则",
        hasRuleTooltip: "已有生效规则 → {{target}}"
      }
    },
    detail: {
      title: "规则详情",
      order: "匹配顺序",
      type: "规则类型",
      matcher: "匹配维度",
      payload: "匹配条件",
      action: "执行动作",
      target: "目标出口",
      rawProxy: "内核目标"
    },
    empty: {
      stoppedTitle: "代理服务未运行",
      stoppedHint: "请先在配置页面导入并选择一个配置文件。",
      stoppedHintReady: "当前配置已就绪，点击下方按钮即可直接启动内核并查看生效规则。",
      goHome: "前往首页",
      goProfiles: "前往配置文件",
      connectingTitle: "正在连接 sing-box...",
      connectingHint: "正在获取当前运行中的分流规则列表。",
      errorTitle: "无法加载生效规则",
      errorHint: "无法连接到 sing-box Clash API 控制器。",
      noActiveTitle: "暂无生效规则",
      noActiveHint: "当前启用的配置未定义任何路由规则。",
      noCustomTitle: "暂无自定义规则",
      noCustomHint: "添加自定义规则即可针对特定域名、IP、端口或进程覆盖分流策略，无需修改原始配置文件。",
      noRuleSetsTitle: "暂无规则集",
      noRuleSetsHint: "当前配置未在 route.rule_set 中定义任何规则集。",
      noProfileTitle: "未选择配置",
      noProfileHint: "请先在配置文件中选择一个配置以查看其中的规则集。",
      noSearchResultsTitle: "未找到匹配项",
      noSearchResultsHint: "请尝试调整筛选条件或清空搜索关键词。"
    },
    deleteModal: {
      title: "删除自定义规则",
      subtitle: "移除该自定义规则并立即热重载生效分流策略。",
      confirmPrefix: "确定要删除规则 ",
      confirmSuffix: " 吗？"
    },
    notify: {
      saveFailed: "保存自定义规则失败",
      applyFailed: "自定义规则已保存，但热重载失败"
    }
  },
  connections: {
    title: "网络连接",
    searchPlaceholder: "搜索域名、IP、规则、链路或进程...",
    tabs: {
      ariaLabel: "连接状态筛选",
      active: "活跃",
      closed: "已关闭",
      all: "全部"
    },
    views: {
      ariaLabel: "连接视图模式",
      list: "列表",
      app: "按应用",
      domain: "按域名"
    },
    filters: {
      button: "筛选",
      ariaLabel: "连接筛选",
      status: "连接状态",
      network: "网络协议",
      reset: "重置筛选"
    },
    network: {
      ariaLabel: "网络协议筛选",
      all: "全部",
      allOption: "全部协议",
      tcp: "TCP",
      udp: "UDP"
    },
    sort: {
      ariaLabel: "连接排序方式",
      latest: "最新",
      download: "下载量",
      upload: "上传量",
      speed: "当前速率",
      host: "主机"
    },
    groupSort: {
      total: "总流量",
      speed: "当前速率",
      download: "下载量",
      upload: "上传量",
      count: "连接数",
      name: "名称"
    },
    groups: {
      unknownApp: "未知进程",
      unknownDomain: "未知主机",
      countOne: "1 条连接",
      countOther: "{{count}} 条连接",
      subdomainsCount: "{{count}} 个子域名",
      closeGroup: "断开该分组的全部活跃连接"
    },
    quickRule: {
      menuTooltip: "快捷分流规则",
      sectionTitle: "快捷分流规则",
      proxyTarget: "代理出口",
      targetDomain: "域名",
      targetIp: "目标 IP",
      targetProcess: "进程",
      scopeDomainSuffix: "域名后缀",
      scopeExactDomain: "完整域名",
      scopeRootDomain: "主域名后缀",
      scopeProcessName: "进程名",
      scopeProcessPath: "完整路径",
      direct: "设为直连",
      proxy: "设为走代理",
      reject: "设为拦截",
      directShort: "直连",
      proxyShort: "代理",
      rejectShort: "拦截",
      setProxyWithTarget: "设为走代理（{{outbound}}）",
      noProxyOutbound: "当前配置中没有可用的代理出口",
      addedFeedback: "已写入自定义规则并热重载：{{value}} → {{target}}",
      updatedFeedback: "已更新自定义规则并热重载：{{value}} → {{target}}",
      viewRules: "查看规则",
      nonRuleModeHint: "当前非规则模式，自定义分流规则仅在「规则模式」下生效。",
      nonRuleModeShort: "仅规则模式生效"
    },
    stats: {
      active: "活跃连接",
      upload: "上传",
      download: "下载",
      paused: "已暂停"
    },
    actions: {
      pause: "暂停",
      resume: "继续",
      closeAll: "全部断开",
      closeOne: "断开连接",
      clearClosed: "清空",
      refresh: "刷新",
      retry: "重试",
      copy: "复制",
      copied: "已复制"
    },
    status: {
      active: "活跃",
      closed: "已关闭"
    },
    detail: {
      title: "连接详情",
      id: "连接 ID",
      status: "状态",
      host: "目标主机",
      destination: "目标地址",
      source: "来源地址",
      network: "网络协议",
      inboundType: "入站类型",
      dnsMode: "DNS 模式",
      process: "进程路径",
      rule: "命中规则",
      chain: "代理链路",
      upload: "上传流量",
      download: "下载流量",
      startTime: "开始时间",
      duration: "持续时间"
    },
    closeAllModal: {
      title: "断开全部活跃连接",
      subtitle: "正在经由 sing-box 传输的下载、SSH 会话或通话将被立即中断。",
      body: "确定要立即断开当前全部 {{count}} 条活跃连接吗？"
    },
    empty: {
      stoppedTitle: "代理服务未运行",
      stoppedHint: "请先在配置页面导入并选择一个配置文件。",
      stoppedHintReady: "当前配置已就绪，点击下方按钮即可直接启动内核并监控实时连接。",
      goHome: "前往首页",
      goProfiles: "前往配置文件",
      connectingTitle: "正在连接 sing-box...",
      connectingHint: "正在获取实时网络连接列表。",
      errorTitle: "无法加载连接列表",
      errorHint: "无法连接到 sing-box Clash API 控制器。",
      noActiveTitle: "暂无活跃连接",
      noActiveHint: "经过 sing-box 路由的实时网络连接将在此自动显示。",
      noClosedTitle: "暂无已关闭连接",
      noClosedHint: "在此页面打开期间结束的连接将会记录在这里。",
      noAllTitle: "暂无连接记录",
      noAllHint: "经过 sing-box 路由的活跃与已关闭连接将在此汇总显示。",
      noSearchResultsTitle: "未找到匹配的连接",
      noSearchResultsHint: "请尝试调整筛选条件或清空搜索关键词。"
    },
    notify: {
      closeFailed: "断开连接失败",
      closeAllFailed: "断开全部连接失败"
    }
  },
  logs: {
    title: "运行日志",
    searchPlaceholder: "搜索日志关键字、域名或报错信息...",
    entryCountOne: "{{count}} 条日志",
    entryCountOther: "{{count}} 条日志",
    filterAriaLabel: "日志级别筛选",
    levelAll: "全部",
    levelAllOption: "全部级别",
    paused: "已暂停",
    actions: {
      pause: "暂停",
      resume: "继续",
      copy: "复制该行日志",
      copied: "已复制"
    },
    emptyTitle: "暂无日志",
    emptySearchTitle: "未找到匹配的日志",
    emptyFilteredTitle: "暂无 {{level}} 级别的日志",
    emptyHint: "启动或切换配置后，运行日志将在此实时显示。",
    emptyFilteredHint: "请尝试调整搜索关键词或日志级别筛选。",
    exportDialogTitle: "导出日志",
    exportFilterName: "日志文件",
    notify: {
      exportSuccessTitle: "导出日志成功",
      exportSuccessBody: "日志已保存至 {{path}}",
      exportFailed: "导出日志失败"
    }
  },
  settings: {
    title: "设置",
    appDescription: "轻量级 sing-box 桌面客户端，让配置切换、编辑与日志监控更快速、更轻松。",
    actions: {
      resetDefaults: "恢复默认",
      applying: "应用中...",
      saved: "已应用"
    },
    general: {
      title: "通用",
      themeTitle: "外观",
      themeDesc: "选择浅色模式、深色模式或跟随系统外观",
      themeAriaLabel: "外观主题",
      themes: {
        system: "跟随系统",
        light: "浅色",
        dark: "深色"
      },
      languageTitle: "语言",
      languageDesc: "选择 Singland 的界面显示语言",
      followSystem: "跟随系统（{{language}}）",
      autostartTitle: "开机自启动",
      autostartDesc: "登录系统时自动在后台启动 Singland",
      trayStyleTitle: "托盘右键样式",
      trayStyleDesc: "右键托盘图标时打开自绘快捷面板，或切换回系统原生菜单",
      trayStyleAriaLabel: "托盘右键菜单样式",
      trayStyles: {
        panel: "快捷面板",
        native: "系统菜单"
      },
      trayHoverCardTitle: "托盘悬停卡片",
      trayHoverCardDesc: "鼠标悬停在托盘图标上时显示紧凑的实时状态与流量卡片，替代系统默认提示",
      cliTitle: "命令行工具",
      cliDesc: "一键将 singland-ctl 安装到 PATH，方便接入 Raycast、Alfred、Waybar、SketchyBar 与脚本",
      cliInstalled: "已安装",
      cliNotInstalled: "未安装",
      cliNeedsUpdate: "需更新链接",
      cliInstall: "安装命令行工具",
      cliUpdate: "更新链接",
      cliUninstall: "卸载",
      cliInstalling: "安装中...",
      cliRemoving: "卸载中...",
      cliBinaryMissing: "当前构建中未找到 singland-ctl 二进制文件"
    },
    proxy: {
      title: "代理",
      modeTitle: "代理模式",
      modeDesc: "控制流量的路由方式：按规则分流、全部走全局代理或全部直连",
      modeAriaLabel: "代理模式",
      modes: {
        rule: "规则",
        global: "全局",
        direct: "直连"
      },
      portTitle: "本地代理端口",
      portDesc: "用于本地 HTTP 与 SOCKS 代理监听的端口号",
      portError: "请输入 1 至 65535 之间的有效端口号",
      allowLanTitle: "允许局域网连接",
      allowLanDesc: "允许同一局域网内的其他设备通过本地代理端口连接",
      systemProxyTitle: "系统代理",
      systemProxyDesc: "自动将系统代理设置为本地代理端口，并自动忽略本地与局域网地址"
    },
    systemProxy: {
      title: "系统代理",
      enabledTitle: "启用系统代理",
      bypassTitle: "自定义绕过列表",
      bypassDesc: "在内置本地/私网绕过规则的基础上，追加不走系统代理的自定义域名或 IP。",
      viewBuiltin: "查看内置规则",
      hideBuiltin: "收起内置规则",
      builtinLabel: "始终自动绕过的地址：",
      bypassPlaceholder: "*.corp.internal\ngitlab.example.com\n100.64.*",
      bypassHint: "每行填写一个域名、通配符或 IP（也支持逗号或分号分隔）。保存后实时生效，无需重启 sing-box 内核。"
    },
    shortcuts: {
      title: "全局快捷键",
      recording: "请按下快捷键...",
      notSet: "未设置",
      actions: {
        toggleSystemProxy: "切换系统代理",
        toggleTun: "切换 TUN 模式",
        toggleMode: "切换规则 / 全局模式",
        toggleCore: "启停 sing-box 内核"
      },
      descriptions: {
        toggleSystemProxy: "在任意窗口快速开启或关闭系统代理。",
        toggleTun: "快速开启或关闭 TUN 虚拟网卡模式。",
        toggleMode: "在规则模式与全局模式之间快速切换。",
        toggleCore: "快速启动或停止 sing-box 内核。"
      }
    },
    tun: {
      title: "TUN 模式",
      enabledTitle: "启用 TUN 模式",
      enabledDesc: "通过虚拟网卡接管系统全部网络流量，覆盖不支持代理设置的应用",
      stackTitle: "协议栈",
      stackDesc: "选择虚拟网卡处理网络数据包的方式",
      stackAriaLabel: "TUN 协议栈",
      stacks: {
        mixed: "Mixed",
        system: "System",
        gvisor: "gVisor"
      },
      strictRouteTitle: "严格路由",
      strictRouteDesc: "防止部分流量绕过虚拟网卡导致泄漏",
      mtuTitle: "MTU",
      mtuDesc: "虚拟网卡的最大传输单元大小",
      mtuError: "请输入 1280 至 65535 之间的有效 MTU 值"
    },
    dns: {
      title: "DNS 与缓存管理",
      status: {
        strategy: "解析策略",
        fakeip: "FakeIP",
        cacheDb: "cache.db",
        enabled: "已启用",
        disabled: "未启用",
        cacheEmpty: "尚未生成",
        overridden: "已覆写",
        noProfile: "请先在首页选择一个配置，以查看当前生效的 DNS 与 FakeIP 状态。"
      },
      strategies: {
        ipv4_only: "仅 IPv4",
        prefer_ipv4: "优先 IPv4",
        prefer_ipv6: "优先 IPv6",
        ipv6_only: "仅 IPv6",
        default: "跟随配置"
      },
      roles: {
        remote: "远程",
        direct: "直连",
        fakeip: "FakeIP",
        bootstrap: "引导",
        special: "内置",
        other: "DNS"
      },
      fakeipTunHint:
        "当前已启用 FakeIP 但尚未开启 TUN 模式。建议开启 TUN 模式以让系统应用完整接入 FakeIP 解析。",
      disableIpv6Title: "禁用 IPv6 解析",
      disableIpv6Desc: "运行时强制仅解析 IPv4（ipv4_only），不修改磁盘上的原始配置文件",
      fakeipModeTitle: "FakeIP 模式",
      fakeipModeDesc: "在运行时覆写 FakeIP 行为：跟随配置、强制启用或强制禁用",
      fakeipModeAriaLabel: "FakeIP 运行模式",
      fakeipModes: {
        profile: "跟随配置",
        enabled: "强制启用",
        disabled: "强制禁用"
      },
      disableCacheTitle: "禁用 DNS 内存缓存",
      disableCacheDesc: "关闭 sing-box 内存 DNS 缓存，便于排查 DNS 污染或陈旧解析记录",
      customUpstreamTitle: "自定义 DoH / DoT 上游",
      customUpstreamDesc: "在运行时覆写上游 DNS 服务器，不修改原始配置文件，切换配置不丢失",
      remoteServerLabel: "远程 / 代理 DNS 上游",
      directServerLabel: "直连 / 国内 DNS 上游（可选）",
      directServerPlaceholder: "留空则沿用原配置的直连 DNS（如 https://dns.alidns.com/dns-query）",
      invalidUrlError:
        "请输入有效的 DNS 地址，支持 https://、tls://、quic://、h3://、udp:// 或 tcp://",
      upstreamRequiredError: "请至少填写远程或直连 DNS 上游中的一项",
      upstreamHint:
        "支持 DoH（https://）、DoH3（h3://）、DoT（tls://）、DoQ（quic://）、UDP 与 TCP。域名上游会自动补全引导解析器，避免死循环。",
      cacheActionsTitle: "FakeIP 与 cache.db 维护",
      cacheActionsDesc:
        "实时刷新内存 FakeIP 映射，或一键清理 cache.db（FakeIP / 已选节点 / 规则集缓存）以修复缓存错乱",
      actions: {
        refresh: "刷新状态",
        flushFakeip: "刷新 FakeIP",
        clearCache: "清理 cache.db",
        clearCacheWithSize: "清理 cache.db ({{size}})"
      },
      feedback: {
        fakeipFlushed: "FakeIP 缓存已刷新",
        cacheCleared: "cache.db 已清理",
        cacheClearedRestarted: "cache.db 已清理并重启内核"
      },
      clearModal: {
        title: "清理 sing-box cache.db",
        subtitle: "将重置持久化的 FakeIP 映射、策略组已选节点记忆与远程规则集缓存。",
        body: "此操作会同时删除直跑目录与特权服务运行目录中的 cache.db 文件。如果 sing-box 当前正在运行，将先安全停止并自动重启。",
        confirm: "确认清理"
      },
      notify: {
        flushFakeipFailedTitle: "刷新 FakeIP 缓存失败",
        clearCacheFailedTitle: "清理 cache.db 失败"
      }
    },
    proxySection: {
      title: "代理与系统代理"
    },
    tools: {
      title: "快捷键与工具"
    },
    about: {
      title: "更新与关于",
      coreVersion: "sing-box v{{version}}"
    },
    resetModal: {
      proxyTitle: "恢复代理与系统代理默认设置",
      proxySubtitle: "仅重置代理模式、端口、局域网共享、系统代理与自定义绕过列表。",
      proxyBody: "不会影响 TUN 模式、外观、快捷键或更新设置。确定要恢复默认吗？",
      tunTitle: "恢复 TUN 模式默认设置",
      tunSubtitle: "仅重置 TUN 开关、协议栈、严格路由与 MTU。",
      tunBody: "不会影响代理端口、系统代理、绕过列表或其他设置。确定要恢复默认吗？"
    },
    updates: {
      title: "更新",
      autoCheckTitle: "自动检查更新",
      autoCheckDesc: "启动应用时及后台定期从 GitHub Releases 检查新版本",
      autoDownloadTitle: "自动后台下载更新",
      autoDownloadDesc: "发现新版本时在后台静默下载并校验签名，就绪后由您决定何时重启安装",
      includePrereleaseTitle: "接收预览版更新",
      includePrereleaseDesc: "包含发布在 GitHub Pre-releases 中的测试版与预览版本"
    },
    bookmarks: {
      ariaLabel: "系统设置分区书签"
    },
    notify: {
      saveFailedTitle: "保存设置失败",
      applyFailedTitle: "设置已保存，但应用失败",
      autostartFailedTitle: "更新开机自启动设置失败",
      systemProxyFailedTitle: "切换系统代理失败",
      updaterFailedTitle: "保存更新设置失败"
    }
  },
  endpoints: {
    title: "内网组网",
    subtitle: "原生管理 sing-box 的 Tailscale 与 WireGuard 端点，与代理分流无冲突共存。",
    searchPlaceholder: "搜索标签、对端地址、主机名、控制服务器或备注...",
    tabs: {
      ariaLabel: "按端点类型筛选",
      all: "全部",
      tailscale: "Tailscale",
      wireguard: "WireGuard"
    },
    stats: {
      active: "生效端点",
      tailscale: "Tailscale",
      wireguard: "WireGuard"
    },
    actions: {
      addTailscale: "新增 Tailscale",
      more: "更多操作",
      addWireGuard: "新增 WireGuard",
      importWgConf: "导入 .conf",
      exportWg: "导出",
      diagnose: "诊断",
      refresh: "刷新",
      edit: "编辑",
      delete: "删除",
      resetState: "重置登录",
      openAuthUrl: "打开登录授权",
      copyAuthUrl: "复制链接",
      copied: "已复制",
      applying: "应用中...",
      saved: "已应用",
      generateKeypair: "生成密钥对",
      addPeer: "添加对端",
      removePeer: "移除",
      openProfileEditor: "在配置中编辑"
    },
    badges: {
      profile: "来自配置",
      overridden: "已被托管覆盖",
      systemInterface: "系统网卡",
      needsAuth: "等待授权登录",
      connected: "已连接",
      error: "异常"
    },
    card: {
      controlUrl: "控制服务器",
      hostname: "设备名称",
      exitNode: "出口节点",
      addresses: "本地地址",
      peers: "对端节点",
      peerCountOne: "1 个对端",
      peerCountOther: "{{count}} 个对端",
      routeCidrs: "自动分流网段",
      detour: "前置代理",
      mtu: "MTU",
      authBannerTitle: "Tailscale 需要浏览器授权登录",
      authBannerHint: "点击下方按钮在浏览器中完成设备认证，认证后将自动接入您的 Tailnet。",
      overriddenHint: "当前存在同标签的托管端点，运行态以托管配置为准。"
    },
    empty: {
      title: "暂无组网端点",
      hint: "添加 Tailscale 或 WireGuard 端点，无需切换外部客户端即可在同一 sing-box 内核下实现内网组网与代理分流共存。",
      noMatchTitle: "未找到匹配的端点",
      noMatchHint: "请尝试清空搜索关键词或切换类型筛选。"
    },
    tunGuide: {
      title: "建议开启 TUN 模式以访问组网端点",
      desc: "当前有启用中的用户态组网端点。开启 TUN 模式后，本机应用可直接访问组网网段与 MagicDNS，无需开启系统代理。",
      descWithSystemProxy: "当前仅开启了系统代理，但系统代理会绕过多数私网/组网地址且不覆盖 SSH、远程桌面等非 HTTP 应用。建议开启 TUN 模式以完整访问组网端点。",
      enableAction: "一键开启 TUN 模式",
      enablingAction: "正在开启 TUN...",
      openSettings: "TUN 设置",
      dismiss: "暂不提示"
    },
    form: {
      addTitle: "新增端点",
      editTitle: "编辑端点",
      subtitle: "运行时自动注入到 sing-box 配置中，不会修改磁盘上的原始配置文件。",
      typeLabel: "端点类型",
      tagLabel: "端点标签 (Tag)",
      tagPlaceholder: "例如 ts-home 或 wg-office",
      tagTip: "自动生成的 sing-box 唯一标识，供分流规则引用或覆盖配置文件同名端点，一般无需修改。",
      remarkLabel: "名称（可选）",
      remarkPlaceholder: "例如 家庭 Tailnet 或 公司内网",
      enabledLabel: "启用该端点",
      detourLabel: "前置代理 Detour（可选）",
      detourNone: "直连（不使用前置代理）",
      detourCustom: "自定义标签...",
      autoRouteLabel: "自动注入路由分流规则",
      autoRouteDesc: "自动将下方网段流量路由至该端点，无需手动修改配置文件的 route.rules。",
      routeCidrsLabel: "自动分流网段 (CIDR)",
      routeCidrsPlaceholder: "100.64.0.0/10, fd7a:115c:a1e0::/48",
      routeCidrsTip: "多个 IPv4/IPv6 网段请用逗号分隔。",
      tunHint: "当前未开启 TUN 模式：用户态端点保存后，建议开启 TUN 模式以便本机应用直接访问组网地址与 MagicDNS。",
      advancedTitle: "高级选项",
      tailscale: {
        sectionTitle: "Tailscale / Headscale 连接",
        controlUrlLabel: "控制服务器地址 (Control URL)",
        controlUrlPlaceholder: "https://controlplane.tailscale.com",
        controlUrlTip: "官方 Tailscale 保持默认即可；自建 Headscale 请填写您的服务器地址。",
        authKeyLabel: "预认证密钥 Auth Key（可选）",
        authKeyPlaceholder: "tskey-auth-...",
        authKeyTip: "可留空。留空时启动 sing-box 后会自动捕获浏览器登录链接并显示在端点卡片上。",
        hostnameLabel: "设备主机名（可选）",
        hostnamePlaceholder: "singland-desktop",
        magicDnsLabel: "启用 MagicDNS",
        magicDnsDesc: "自动注入 Tailscale DNS 服务器并将 Tailnet 域名后缀交由其解析。",
        magicDnsDomainsLabel: "MagicDNS 域名后缀",
        magicDnsDomainsPlaceholder: ".ts.net",
        acceptRoutesLabel: "接收子网路由 (Accept Routes)",
        acceptRoutesDesc: "接收 Tailnet 中其他节点通告的内网子网路由。",
        exitNodeLabel: "出口节点 Exit Node（可选）",
        exitNodePlaceholder: "节点名称或 Tailscale IP",
        exitNodeAllowLanLabel: "使用出口节点时允许访问局域网",
        advertiseRoutesLabel: "通告本地子网路由（可选）",
        advertiseRoutesPlaceholder: "192.168.1.0/24",
        advertiseExitNodeLabel: "作为出口节点通告",
        ephemeralLabel: "临时节点 (Ephemeral)",
        ephemeralDesc: "离线后控制服务器自动清理该设备记录。",
        systemInterfaceLabel: "使用系统虚拟网卡",
        systemInterfaceDesc: "创建原生系统网卡（需要管理员权限）。建议保持关闭以使用零冲突用户态模式。",
        systemInterfaceNameLabel: "网卡名称（可选）",
        systemInterfaceMtuLabel: "网卡 MTU（0 表示默认）",
        acceptDefaultResolversLabel: "接收默认 DNS 解析器",
        udpTimeoutLabel: "UDP 超时（可选）"
      },
      wireguard: {
        sectionTitle: "本地接口配置",
        addressLabel: "本地接口地址 (CIDR)",
        addressPlaceholder: "10.0.0.2/32, fd00::2/128",
        privateKeyLabel: "私钥 (Private Key)",
        privateKeyPlaceholder: "Base64 格式 WireGuard 私钥",
        generatedPublicKeyLabel: "对应公钥（可复制到服务端 Peer 配置）",
        mtuLabel: "MTU",
        listenPortLabel: "监听端口（0 表示自动）",
        peersTitle: "对端节点 (Peers)",
        peerIndex: "对端 #{{index}}",
        peerAddressLabel: "服务器地址",
        peerAddressPlaceholder: "203.0.113.1 或 vpn.example.com",
        peerPortLabel: "端口",
        peerPublicKeyLabel: "对端公钥 (Public Key)",
        peerPublicKeyPlaceholder: "Base64 格式对端公钥",
        peerPskLabel: "预共享密钥 Pre-Shared Key（可选）",
        peerAllowedIpsLabel: "允许路由 IP (Allowed IPs)",
        peerAllowedIpsPlaceholder: "0.0.0.0/0, ::/0",
        peerKeepaliveLabel: "心跳保活间隔（秒）",
        peerReservedLabel: "Reserved 保留字节（可选，如 1, 2, 3）",
        systemLabel: "使用系统虚拟网卡",
        systemDesc: "使用系统原生 WireGuard 网卡（需要管理员权限）。建议保持关闭以使用用户态模式。",
        interfaceNameLabel: "网卡名称（可选）",
        udpTimeoutLabel: "UDP 超时（可选）"
      },
      errors: {
        tagRequired: "请输入不含空格的唯一端点标签",
        tagDuplicate: "已存在相同标签的端点",
        controlUrlInvalid: "请输入有效的 http:// 或 https:// 控制服务器地址",
        wgAddressRequired: "请至少输入一个有效的本地 IP/CIDR 地址",
        wgPrivateKeyRequired: "请填写 WireGuard 私钥",
        wgPeerRequired: "至少需要配置一个对端节点",
        wgPeerInvalid: "每个对端都需要有效的服务器地址、端口（1-65535）及公钥",
        wgMtuInvalid: "MTU 必须在 1280 至 65535 之间",
        wgReservedInvalid: "Reserved 需留空或填写 3 个逗号分隔的字节值（0-255）"
      }
    },
    deleteModal: {
      title: "删除端点",
      subtitle: "此操作将从 Singland 设置中移除该托管端点。",
      confirmPrefix: "确定要删除端点 ",
      confirmSuffix: " 吗？"
    },
    resetModal: {
      title: "重置 Tailscale 登录状态",
      subtitle: "将清除本地缓存的 Tailscale 节点凭据，便于重新认证或切换账号。",
      confirmPrefix: "确定要重置 ",
      confirmSuffix: " 的已保存登录状态吗？"
    },
    probe: {
      title: "快捷网络诊断",
      placeholder: "100.64.0.10:22、nas.ts.net 或 http://10.0.0.1:8080",
      test: "测试",
      coreStopped: "请先启动 sing-box 内核后再测试该端点连通性。",
      endpointDisabled: "请先启用该端点后再测试连通性。",
      reachable: "可达",
      unreachable: "不可达",
      dnsResolved: "DNS 解析成功",
      failed: "测试失败",
      resolvedTo: "解析结果：",
      modes: {
        auto: "自动",
        tcp: "TCP",
        http: "HTTP",
        dns: "DNS"
      }
    },
    exportModal: {
      title: "导出 WireGuard 配置",
      subtitle: "保存为标准 wg-quick .conf 文件，或使用移动端 WireGuard 客户端扫码导入。",
      secretWarning: "导出的配置与二维码包含您的 WireGuard 私钥，请妥善保管切勿泄露。",
      qrAriaLabel: "WireGuard 配置二维码",
      qrHint: "使用 WireGuard 手机客户端直接扫描即可导入。",
      showKey: "显示私钥",
      hideKey: "隐藏私钥",
      saveFile: "保存为 .conf 文件",
      copyText: "复制 .conf",
      notifySuccessTitle: "已导出 WireGuard 配置",
      notifySuccessBody: ".conf 配置文件已成功保存。",
      notifyFailedTitle: "导出 WireGuard 配置失败"
    },
    notify: {
      saveFailedTitle: "保存端点失败",
      keypairFailedTitle: "生成 WireGuard 密钥对失败",
      importFailedTitle: "解析 WireGuard 配置失败",
      importSuccessTitle: "已导入 WireGuard 配置",
      importSuccessBody: "接口与对端节点字段已自动填充。",
      resetStateSuccessTitle: "已清除 Tailscale 状态",
      resetStateSuccessBody: "请使用预认证密钥或浏览器登录链接重新认证。",
      resetStateFailedTitle: "清除 Tailscale 状态失败"
    }
  },
  dns: {
    title: "DNS",
    stats: {
      servers: "DNS 服务器"
    },
    sections: {
      effective: "当前生效 DNS",
      overrides: "运行时覆写",
      maintenance: "缓存维护"
    },
    tabs: {
      ariaLabel: "DNS 分区切换",
      settings: "DNS 设置",
      hosts: "自定义 Hosts"
    },
    hosts: {
      searchPlaceholder: "搜索域名、IP 地址或备注...",
      bannerTitle: "运行时自定义 Hosts 映射",
      bannerDesc: "无需修改系统 hosts 文件，运行时直接注入 sing-box DNS 与路由解析规则，优先级高于 MagicDNS 与 FakeIP，在 TUN 与系统代理模式下均可生效。",
      actions: {
        add: "添加映射",
        batchImport: "批量导入",
        copyText: "复制为 hosts"
      },
      empty: {
        title: "暂无自定义 Hosts 映射",
        hint: "将内网域名（如 gitlab.corp.local）映射到 Tailscale、WireGuard 或局域网 IP，无需修改系统 hosts 文件。"
      },
      modal: {
        addTitle: "添加 Hosts 映射",
        editTitle: "编辑 Hosts 映射",
        subtitle: "运行时自动注入 sing-box hosts DNS 服务器，不改动系统与原始配置文件。",
        domainLabel: "域名 (Hostname)",
        domainPlaceholder: "例如 gitlab.corp.local",
        ipsLabel: "目标 IP 地址",
        ipsPlaceholder: "例如 100.64.0.12, fd7a:115c:a1e0::12",
        ipsHint: "支持多个 IPv4 / IPv6 地址，用逗号或空格分隔。",
        remarkLabel: "备注（可选）",
        remarkPlaceholder: "例如 办公室 Tailscale GitLab",
        enabledLabel: "启用该映射"
      },
      importModal: {
        title: "批量导入 Hosts",
        subtitle: "粘贴标准 /etc/hosts 格式文本，自动解析并合并到当前映射列表。",
        textLabel: "Hosts 文本内容",
        placeholder: "# 公司内网 Tailnet\n100.64.0.12 gitlab.corp.local git.corp.local # GitLab\n10.10.0.5   db.internal",
        hint: "支持 # 注释（行尾注释自动保留为备注）、单行多域名以及同域名多行 IPv4/IPv6 自动合并。",
        confirm: "解析并合并"
      },
      deleteModal: {
        title: "删除 Hosts 映射",
        subtitle: "将从 Singland 设置中移除该运行时 DNS 映射。",
        confirmPrefix: "确定要删除域名 ",
        confirmSuffix: " 的映射吗？"
      },
      errors: {
        domainInvalid: "请输入有效的精确域名（不含空格、通配符或协议头）",
        domainDuplicate: "该域名的映射已存在",
        ipsRequired: "请至少填写一个 IPv4 或 IPv6 地址"
      },
      notify: {
        saveFailedTitle: "保存自定义 Hosts 失败",
        importSuccessTitle: "已导入自定义 Hosts",
        importSuccessBody: "已成功解析并合并 {{count}} 条域名映射。"
      }
    }
  },
  updater: {
    badgeTooltip: "发现新版本 v{{version}}",
    lastChecked: "上次检查：{{time}}",
    status: {
      upToDate: "已是最新版本",
      ready: "已就绪，可安装",
      error: "检查失败"
    },
    actions: {
      checkForUpdates: "检查更新",
      updateToVersion: "更新至 v{{version}}",
      restartToVersion: "重启更新至 v{{version}}",
      downloadingProgress: "下载中 {{percent}}%",
      downloadAndInstall: "下载并安装",
      installAndRestart: "安装并重启",
      downloading: "下载中...",
      installing: "安装中...",
      downloadOnGithub: "前往 GitHub 下载",
      viewOnGithub: "在 GitHub 查看",
      skipVersion: "跳过此版本",
      later: "稍后提醒",
      retry: "重试"
    },
    modal: {
      checkingTitle: "正在检查更新",
      checkingDesc: "正在从 GitHub Releases 获取 Singland 最新版本信息...",
      upToDateTitle: "已是最新版本",
      upToDateDesc: "当前 Singland v{{version}} 已是最新版本。",
      availableTitle: "发现新版本",
      downloadingTitle: "正在下载更新",
      downloadingDesc: "正在从 GitHub 下载更新包并校验签名...",
      readyTitle: "更新已就绪",
      readyDesc: "更新包已下载并校验通过。安装前会自动停止 sing-box 并重启应用。",
      installingTitle: "正在安装更新",
      installingDesc: "正在停止 sing-box 并启动安装程序...",
      errorTitle: "检查更新失败",
      errorFallback: "无法连接 GitHub 获取更新信息，请检查网络或代理后重试。",
      manualDownloadHint: "当前版本或系统安装包格式暂不支持应用内覆盖更新，可点击下方按钮前往 GitHub 手动下载。",
      releaseNotes: "更新日志",
      noReleaseNotes: "该版本暂未提供更新说明。"
    },
    notify: {
      availableTitle: "发现 Singland 新版本",
      availableBody: "GitHub 已发布新版本 v{{version}}。",
      readyTitle: "Singland 更新已就绪",
      readyBody: "新版本 v{{version}} 已下载完成，打开应用即可安装并重启。"
    }
  },
  duration: {
    justNow: "刚刚",
    minuteOne: "1 分钟前",
    minuteOther: "{{count}} 分钟前",
    hourOne: "1 小时前",
    hourOther: "{{count}} 小时前",
    dayOne: "1 天前",
    dayOther: "{{count}} 天前",
    monthOne: "1 个月前",
    monthOther: "{{count}} 个月前",
    longAgo: "很久以前"
  }
};
