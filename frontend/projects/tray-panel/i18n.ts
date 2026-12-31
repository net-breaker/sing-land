export interface TrayStrings {
  statusRunning: string;
  statusStarting: string;
  statusRestarting: string;
  statusStopping: string;
  statusStopped: string;
  coreStart: string;
  coreStop: string;
  coreRestart: string;
  portTooltip: string;
  systemProxy: string;
  tunMode: string;
  modeRule: string;
  modeGlobal: string;
  modeDirect: string;
  tabNodes: string;
  tabProfiles: string;
  selectGroup: string;
  searchGroups: string;
  searchNodes: string;
  noProfiles: string;
  nodesCoreStopped: string;
  nodesEmpty: string;
  nodesNoMatch: string;
  openNodes: string;
  copyTerminal: string;
  copied: string;
  checkUpdates: string;
  checkUpdatesShort: string;
  openApp: string;
  quit: string;
  noProfileSelected: string;
  hoverNodeLabel: string;
  hoverConnectionsUnit: string;
  hoverMemoryLabel: string;
  hoverHintLeft: string;
  hoverHintRightPanel: string;
  hoverHintRightNative: string;
  testGroupDelay: string;
  testingDelay: string;
  testNodeDelay: string;
  sortByLatency: string;
  sortDefault: string;
  delayTimeout: string;
}

const EN: TrayStrings = {
  statusRunning: "Running",
  statusStarting: "Starting…",
  statusRestarting: "Restarting…",
  statusStopping: "Stopping…",
  statusStopped: "Stopped",
  coreStart: "Start",
  coreStop: "Stop",
  coreRestart: "Restart Core",
  portTooltip: "Local HTTP / SOCKS5 proxy port",
  systemProxy: "System Proxy",
  tunMode: "TUN Mode",
  modeRule: "Rule",
  modeGlobal: "Global",
  modeDirect: "Direct",
  tabNodes: "Nodes",
  tabProfiles: "Profiles",
  selectGroup: "Select proxy group",
  searchGroups: "Filter groups…",
  searchNodes: "Filter nodes…",
  noProfiles: "No profiles imported yet",
  nodesCoreStopped: "Core is stopped",
  nodesEmpty: "No selectable proxy groups",
  nodesNoMatch: "No matching items",
  openNodes: "All Nodes",
  copyTerminal: "Copy Terminal Proxy",
  copied: "Copied",
  checkUpdates: "Check for Updates",
  checkUpdatesShort: "Updates",
  openApp: "Open",
  quit: "Quit",
  noProfileSelected: "No profile selected",
  hoverNodeLabel: "Node",
  hoverConnectionsUnit: "conns",
  hoverMemoryLabel: "Mem",
  hoverHintLeft: "Click: Open",
  hoverHintRightPanel: "Right-click: Panel",
  hoverHintRightNative: "Right-click: Menu",
  testGroupDelay: "Test Group Latency",
  testingDelay: "Testing…",
  testNodeDelay: "Test Latency",
  sortByLatency: "Sort by Latency",
  sortDefault: "Default Order",
  delayTimeout: "Timeout"
};

const ZH_CN: TrayStrings = {
  statusRunning: "运行中",
  statusStarting: "启动中…",
  statusRestarting: "重启中…",
  statusStopping: "停止中…",
  statusStopped: "已停止",
  coreStart: "启动",
  coreStop: "停止",
  coreRestart: "重启内核",
  portTooltip: "本地 HTTP / SOCKS5 代理端口",
  systemProxy: "系统代理",
  tunMode: "TUN 模式",
  modeRule: "规则",
  modeGlobal: "全局",
  modeDirect: "直连",
  tabNodes: "代理节点",
  tabProfiles: "配置文件",
  selectGroup: "切换节点分组",
  searchGroups: "搜索分组…",
  searchNodes: "搜索节点…",
  noProfiles: "暂无配置文件",
  nodesCoreStopped: "内核未运行",
  nodesEmpty: "暂无可切换分组",
  nodesNoMatch: "未找到匹配项",
  openNodes: "全部节点",
  copyTerminal: "复制终端代理命令",
  copied: "已复制",
  checkUpdates: "检查更新",
  checkUpdatesShort: "检查更新",
  openApp: "打开主界面",
  quit: "退出",
  noProfileSelected: "未选择配置",
  hoverNodeLabel: "当前节点",
  hoverConnectionsUnit: "连接",
  hoverMemoryLabel: "内存",
  hoverHintLeft: "左键 主界面",
  hoverHintRightPanel: "右键 快捷面板",
  hoverHintRightNative: "右键 系统菜单",
  testGroupDelay: "当前分组测速",
  testingDelay: "测速中…",
  testNodeDelay: "测速",
  sortByLatency: "按延迟排序",
  sortDefault: "恢复默认排序",
  delayTimeout: "超时"
};

const ZH_TW: TrayStrings = {
  statusRunning: "執行中",
  statusStarting: "啟動中…",
  statusRestarting: "重新啟動中…",
  statusStopping: "停止中…",
  statusStopped: "已停止",
  coreStart: "啟動",
  coreStop: "停止",
  coreRestart: "重新啟動核心",
  portTooltip: "本機 HTTP / SOCKS5 代理連接埠",
  systemProxy: "系統代理",
  tunMode: "TUN 模式",
  modeRule: "規則",
  modeGlobal: "全域",
  modeDirect: "直連",
  tabNodes: "代理節點",
  tabProfiles: "設定檔",
  selectGroup: "切換節點群組",
  searchGroups: "搜尋群組…",
  searchNodes: "搜尋節點…",
  noProfiles: "尚無設定檔",
  nodesCoreStopped: "核心未執行",
  nodesEmpty: "尚無可切換群組",
  nodesNoMatch: "找不到相符項目",
  openNodes: "全部節點",
  copyTerminal: "複製終端機代理命令",
  copied: "已複製",
  checkUpdates: "檢查更新",
  checkUpdatesShort: "檢查更新",
  openApp: "開啟主視窗",
  quit: "結束",
  noProfileSelected: "未選擇設定檔",
  hoverNodeLabel: "目前節點",
  hoverConnectionsUnit: "連線",
  hoverMemoryLabel: "記憶體",
  hoverHintLeft: "左鍵 主視窗",
  hoverHintRightPanel: "右鍵 快捷面板",
  hoverHintRightNative: "右鍵 系統選單",
  testGroupDelay: "目前群組測速",
  testingDelay: "測速中…",
  testNodeDelay: "測速",
  sortByLatency: "依延遲排序",
  sortDefault: "預設排序",
  delayTimeout: "逾時"
};

const ES: TrayStrings = {
  statusRunning: "Activo",
  statusStarting: "Iniciando…",
  statusRestarting: "Reiniciando…",
  statusStopping: "Deteniendo…",
  statusStopped: "Detenido",
  coreStart: "Iniciar",
  coreStop: "Detener",
  coreRestart: "Reiniciar núcleo",
  portTooltip: "Puerto proxy HTTP / SOCKS5 local",
  systemProxy: "Proxy del sistema",
  tunMode: "Modo TUN",
  modeRule: "Reglas",
  modeGlobal: "Global",
  modeDirect: "Directo",
  tabNodes: "Nodos",
  tabProfiles: "Perfiles",
  selectGroup: "Seleccionar grupo",
  searchGroups: "Filtrar grupos…",
  searchNodes: "Filtrar nodos…",
  noProfiles: "Sin perfiles",
  nodesCoreStopped: "El núcleo está detenido",
  nodesEmpty: "Sin grupos seleccionables",
  nodesNoMatch: "Sin coincidencias",
  openNodes: "Todos",
  copyTerminal: "Copiar proxy de terminal",
  copied: "Copiado",
  checkUpdates: "Buscar actualizaciones",
  checkUpdatesShort: "Actualizar",
  openApp: "Abrir",
  quit: "Salir",
  noProfileSelected: "Sin perfil seleccionado",
  hoverNodeLabel: "Nodo",
  hoverConnectionsUnit: "conex.",
  hoverMemoryLabel: "Mem",
  hoverHintLeft: "Clic: Abrir",
  hoverHintRightPanel: "Clic der.: Panel",
  hoverHintRightNative: "Clic der.: Menú",
  testGroupDelay: "Probar latencia del grupo",
  testingDelay: "Probando…",
  testNodeDelay: "Probar latencia",
  sortByLatency: "Ordenar por latencia",
  sortDefault: "Orden predeterminado",
  delayTimeout: "Sin resp."
};

const HI: TrayStrings = {
  statusRunning: "चालू",
  statusStarting: "शुरू हो रहा है…",
  statusRestarting: "पुनः शुरू हो रहा है…",
  statusStopping: "बंद हो रहा है…",
  statusStopped: "बंद",
  coreStart: "शुरू करें",
  coreStop: "बंद करें",
  coreRestart: "कोर पुनः शुरू करें",
  portTooltip: "स्थानीय HTTP / SOCKS5 प्रॉक्सी पोर्ट",
  systemProxy: "सिस्टम प्रॉक्सी",
  tunMode: "TUN मोड",
  modeRule: "नियम",
  modeGlobal: "ग्लोबल",
  modeDirect: "डायरेक्ट",
  tabNodes: "नोड्स",
  tabProfiles: "प्रोफ़ाइल",
  selectGroup: "समूह चुनें",
  searchGroups: "समूह खोजें…",
  searchNodes: "नोड्स खोजें…",
  noProfiles: "कोई प्रोफ़ाइल नहीं",
  nodesCoreStopped: "कोर बंद है",
  nodesEmpty: "कोई चयन योग्य समूह नहीं",
  nodesNoMatch: "कोई मिलान नहीं",
  openNodes: "सभी नोड्स",
  copyTerminal: "टर्मिनल प्रॉक्सी कॉपी करें",
  copied: "कॉपी किया गया",
  checkUpdates: "अपडेट की जाँच करें",
  checkUpdatesShort: "अपडेट",
  openApp: "खोलें",
  quit: "बाहर निकलें",
  noProfileSelected: "कोई प्रोफ़ाइल चयनित नहीं",
  hoverNodeLabel: "नोड",
  hoverConnectionsUnit: "कनेक्शन",
  hoverMemoryLabel: "मेमोरी",
  hoverHintLeft: "क्लिक: खोलें",
  hoverHintRightPanel: "राइट-क्लिक: पैनल",
  hoverHintRightNative: "राइट-क्लिक: मेनू",
  testGroupDelay: "समूह विलंबता जाँचें",
  testingDelay: "जाँच जारी…",
  testNodeDelay: "विलंबता जाँचें",
  sortByLatency: "विलंबता के अनुसार क्रमबद्ध करें",
  sortDefault: "डिफ़ॉल्ट क्रम",
  delayTimeout: "टाइमआउट"
};

const AR: TrayStrings = {
  statusRunning: "يعمل",
  statusStarting: "جارٍ التشغيل…",
  statusRestarting: "جارٍ إعادة التشغيل…",
  statusStopping: "جارٍ الإيقاف…",
  statusStopped: "متوقف",
  coreStart: "تشغيل",
  coreStop: "إيقاف",
  coreRestart: "إعادة تشغيل النواة",
  portTooltip: "منفذ وكيل HTTP / SOCKS5 المحلي",
  systemProxy: "وكيل النظام",
  tunMode: "وضع TUN",
  modeRule: "القواعد",
  modeGlobal: "شامل",
  modeDirect: "مباشر",
  tabNodes: "العقد",
  tabProfiles: "الملفات",
  selectGroup: "اختر المجموعة",
  searchGroups: "تصفية المجموعات…",
  searchNodes: "تصفية العقد…",
  noProfiles: "لا توجد ملفات تكوين",
  nodesCoreStopped: "النواة متوقفة",
  nodesEmpty: "لا توجد مجموعات قابلة للاختيار",
  nodesNoMatch: "لا توجد نتائج مطابقة",
  openNodes: "كل العقد",
  copyTerminal: "نسخ أمر وكيل الطرفية",
  copied: "تم النسخ",
  checkUpdates: "التحقق من التحديثات",
  checkUpdatesShort: "التحديثات",
  openApp: "فتح",
  quit: "خروج",
  noProfileSelected: "لم يتم اختيار ملف",
  hoverNodeLabel: "العقدة",
  hoverConnectionsUnit: "اتصال",
  hoverMemoryLabel: "الذاكرة",
  hoverHintLeft: "نقر: فتح",
  hoverHintRightPanel: "نقر يمين: اللوحة",
  hoverHintRightNative: "نقر يمين: القائمة",
  testGroupDelay: "فحص زمن استجابة المجموعة",
  testingDelay: "جارٍ الفحص…",
  testNodeDelay: "فحص الزمن",
  sortByLatency: "ترتيب حسب الاستجابة",
  sortDefault: "الترتيب الافتراضي",
  delayTimeout: "مهلة"
};

const LOCALE_MAP: Record<string, TrayStrings> = {
  en: EN,
  "zh-CN": ZH_CN,
  "zh-TW": ZH_TW,
  es: ES,
  hi: HI,
  ar: AR
};

export function getTrayStrings(locale: string): TrayStrings {
  return LOCALE_MAP[locale] ?? EN;
}
