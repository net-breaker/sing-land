import { TranslationSchema } from "../i18n.types";

export const zhCN: TranslationSchema = {
  common: {
    confirm: "确认",
    cancel: "取消",
    close: "关闭",
    add: "添加",
    update: "更新",
    edit: "编辑",
    delete: "删除",
    sync: "同步",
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
    logs: "日志",
    settings: "设置",
    about: "关于",
    connected: "已连接"
  },
  profiles: {
    title: "配置",
    subtitle: "管理本地 JSON 配置与远程订阅",
    actions: {
      localFile: "本地文件",
      remote: "远程订阅"
    },
    drop: {
      title: "拖放 JSON 配置文件到此处",
      hint: "松开即可导入本地 sing-box 配置文件"
    },
    empty: {
      title: "暂无配置",
      hint: "将 sing-box JSON 文件拖放到此处，或选择下方方式开始添加。",
      chooseLocal: "选择本地文件",
      addRemote: "添加远程订阅"
    },
    item: {
      active: "使用中",
      options: "配置选项",
      typeLocalFile: "本地文件",
      typeRemoteFile: "远程订阅",
      typeRemoteConnection: "远程连接"
    },
    menu: {
      edit: "编辑",
      openInEditor: "在编辑器中打开",
      sync: "同步",
      delete: "删除"
    },
    deleteModal: {
      title: "删除配置",
      subtitle: "此操作将移除该配置及其本地存储的文件。",
      confirmPrefix: "确定要删除 ",
      confirmSuffix: " 吗？"
    },
    modal: {
      localAddTitle: "添加本地配置",
      localUpdateTitle: "更新本地配置",
      localSubtitle: "导入本地 sing-box JSON 配置文件",
      remoteAddTitle: "添加远程配置",
      remoteUpdateTitle: "更新远程配置",
      remoteSubtitle: "从 URL 下载并同步 sing-box 配置",
      connectionAddTitle: "添加远程连接",
      connectionUpdateTitle: "更新远程连接",
      connectionSubtitle: "连接到远程 sing-box API 实例"
    },
    form: {
      name: "名称",
      localNamePlaceholder: "我的配置",
      remoteNamePlaceholder: "订阅名称",
      connectionNamePlaceholder: "远程节点",
      path: "路径",
      pathPlaceholder: "/path/to/config.json",
      url: "订阅地址",
      urlPlaceholder: "https://example.com/config.json",
      authorization: "认证方式",
      authNone: "无",
      authBasic: "Basic",
      authBearer: "Bearer",
      username: "用户名",
      password: "密码",
      token: "令牌",
      tokenPlaceholder: "Bearer 令牌",
      host: "主机",
      protocol: "协议",
      port: "端口",
      secretTokenPlaceholder: "密钥令牌",
      validating: "校验中...",
      errorNameExists: "名称已存在",
      errorNameRequired: "请输入配置名称",
      errorPathRequired: "请提供有效的文件路径",
      errorUrlInvalid: "请输入有效的 http(s) 链接",
      errorHostRequired: "请输入主机地址",
      errorPortRange: "请输入 1 到 65535 之间的端口号",
      errorAuthRequired: "请输入认证令牌"
    },
    notify: {
      openEditorFailed: "打开编辑器失败",
      syncSuccessTitle: "同步配置成功",
      syncSuccessBody: "配置已同步",
      syncFailed: "同步配置失败",
      deleteFailed: "删除配置失败",
      changeFailed: "切换配置失败",
      hotReloadFailed: "配置文件热重载失败",
      fileNotExistsTitle: "文件不存在",
      fileNotExistsBody: "找不到文件：{{path}}",
      addProfileFailed: "添加配置失败",
      addRemoteFailed: "添加远程配置失败",
      updateRemoteFailed: "更新远程配置失败",
      addConnectionFailed: "添加远程连接失败",
      updateConnectionFailed: "更新远程连接失败"
    },
    error: {
      profileNotFound: "未找到配置",
      fileNotFound: "未找到配置文件"
    }
  },
  logs: {
    title: "日志",
    subtitle: "实时 sing-box 运行输出",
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
    subtitle: "自定义应用偏好设置",
    general: {
      title: "通用",
      languageTitle: "语言",
      languageDesc: "选择 Singland 的界面显示语言",
      followSystem: "跟随系统（{{language}}）"
    }
  },
  about: {
    title: "关于",
    subtitle: "应用信息与开源致谢",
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
