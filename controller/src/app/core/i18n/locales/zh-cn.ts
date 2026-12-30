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
    profiles: "配置",
    nodes: "节点",
    rules: "规则",
    connections: "连接",
    logs: "日志",
    settings: "设置",
    about: "关于",
    singboxStart: "启动 sing-box",
    singboxStop: "停止 sing-box",
    singboxNoProfile: "请先选择一个配置",
    singboxStartFailed: "启动 sing-box 失败",
    singboxStopFailed: "停止 sing-box 失败"
  },
  window: {
    minimize: "最小化",
    maximize: "最大化",
    restore: "还原",
    close: "关闭"
  },
  profiles: {
    title: "配置",
    actions: {
      add: "新增"
    },
    drop: {
      title: "拖放 JSON 文件到此处",
      hint: "松开即可导入 sing-box 配置"
    },
    empty: {
      title: "暂无配置",
      hint: "将 sing-box JSON 文件拖放到此处，或点击下方按钮新增配置。",
      add: "新增配置"
    },
    item: {
      active: "使用中",
      options: "配置选项"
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
    notify: {
      openEditorFailed: "打开编辑器失败",
      deleteFailed: "删除配置失败",
      changeFailed: "切换配置失败",
      hotReloadFailed: "配置文件热重载失败",
      addProfileFailed: "新增配置失败",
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
    title: "节点",
    searchPlaceholder: "搜索节点...",
    selected: "已选中",
    countOne: "{{count}} 个节点",
    countOther: "{{count}} 个节点",
    actions: {
      testAll: "全部测速",
      test: "测速",
      testGroup: "测试分组延迟",
      testNode: "测试节点延迟",
      refresh: "刷新",
      retry: "重试"
    },
    sort: {
      ariaLabel: "节点排序方式",
      default: "默认",
      latency: "延迟"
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
      stoppedHint: "请先在配置页面选择并启用一个配置。",
      goProfiles: "前往配置",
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
    title: "规则",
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
      stoppedHint: "请先在配置页面选择并启动一个配置，以查看当前生效的分流规则。",
      goProfiles: "前往配置",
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
      noProfileHint: "请先在配置页面选择一个配置文件以查看其中的规则集。",
      noSearchResultsTitle: "未找到匹配项",
      noSearchResultsHint: "请尝试调整筛选条件或清空搜索关键词。"
    },
    notify: {
      saveFailed: "保存自定义规则失败",
      applyFailed: "自定义规则已保存，但热重载失败"
    }
  },
  connections: {
    title: "连接",
    searchPlaceholder: "搜索域名、IP、规则、链路或进程...",
    tabs: {
      ariaLabel: "连接状态筛选",
      active: "活跃",
      closed: "已关闭"
    },
    network: {
      ariaLabel: "网络协议筛选",
      all: "全部",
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
    empty: {
      stoppedTitle: "代理服务未运行",
      stoppedHint: "请先在配置页面选择并启用一个配置。",
      goProfiles: "前往配置",
      connectingTitle: "正在连接 sing-box...",
      connectingHint: "正在获取实时网络连接列表。",
      errorTitle: "无法加载连接列表",
      errorHint: "无法连接到 sing-box Clash API 控制器。",
      noActiveTitle: "暂无活跃连接",
      noActiveHint: "经过 sing-box 路由的实时网络连接将在此自动显示。",
      noClosedTitle: "暂无已关闭连接",
      noClosedHint: "在此页面打开期间结束的连接将会记录在这里。",
      noSearchResultsTitle: "未找到匹配的连接",
      noSearchResultsHint: "请尝试调整筛选条件或清空搜索关键词。"
    },
    notify: {
      closeFailed: "断开连接失败",
      closeAllFailed: "断开全部连接失败"
    }
  },
  logs: {
    title: "日志",
    entryCountOne: "{{count}} 条日志",
    entryCountOther: "{{count}} 条日志",
    filterAriaLabel: "日志级别筛选",
    levelAll: "全部",
    emptyTitle: "暂无日志",
    emptyFilteredTitle: "暂无 {{level}} 级别的日志",
    emptyHint: "启动或切换配置后，运行日志将在此实时显示。",
    emptyFilteredHint: "请尝试在上方选择其他日志级别。",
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
    actions: {
      resetDefaults: "恢复默认",
      applying: "应用中...",
      saved: "已应用"
    },
    general: {
      title: "通用",
      languageTitle: "语言",
      languageDesc: "选择 Singland 的界面显示语言",
      followSystem: "跟随系统（{{language}}）",
      autostartTitle: "开机自启动",
      autostartDesc: "登录系统时自动在后台启动 Singland"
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
    notify: {
      saveFailedTitle: "保存设置失败",
      applyFailedTitle: "设置已保存，但应用失败",
      autostartFailedTitle: "更新开机自启动设置失败",
      systemProxyFailedTitle: "切换系统代理失败"
    }
  },
  about: {
    title: "关于",
    description: "轻量级 sing-box 桌面客户端，让配置切换、编辑与日志监控更快速、更轻松。",
    creditsTitle: "开源致谢",
    credits: {
      singbox: "通用代理平台核心",
      tauri: "轻量级原生桌面运行时",
      angular: "前端应用框架",
      monaco: "内置 JSON 配置编辑器",
      wireit: "任务运行与构建编排工具"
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
