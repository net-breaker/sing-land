import { Injectable, signal } from "@angular/core";
import { invoke } from "@tauri-apps/api/core";
import { jsonDefaults } from "monaco-editor/languages/features/json/register";
import { Locale } from "./i18n.service";

export interface SingboxSchemaDto {
  version: string;
  schemaJson: string;
}

type DocDict = Record<string, Record<Locale, string>>;

const TOP_LEVEL_DOCS: DocDict = {
  $schema: {
    en: "Optional JSON Schema reference URL.",
    "zh-CN": "可选的 JSON Schema 引用地址。",
    "zh-TW": "選用的 JSON Schema 引用位址。",
    hi: "वैकल्पिक JSON Schema संदर्भ URL।",
    es: "URL opcional de referencia de JSON Schema.",
    ar: "رابط مرجعي اختياري لمخطط JSON Schema."
  },
  log: {
    en: "**Logging** — Controls log level (`trace`, `debug`, `info`, `warn`, `error`, `fatal`), timestamp display, and output file.",
    "zh-CN": "**日志配置** — 控制日志级别（`trace`、`debug`、`info`、`warn`、`error`、`fatal`）、时间戳显示和输出文件。",
    "zh-TW": "**日誌設定** — 控制日誌層級（`trace`、`debug`、`info`、`warn`、`error`、`fatal`）、時間戳記顯示與輸出檔案。",
    hi: "**लॉगिंग** — लॉग स्तर (`trace`, `debug`, `info`, `warn`, `error`, `fatal`), टाइमस्टैम्प प्रदर्शन और आउटपुट फ़ाइल को नियंत्रित करता है।",
    es: "**Registro** — Controla el nivel de registro (`trace`, `debug`, `info`, `warn`, `error`, `fatal`), la marca de tiempo y el archivo de salida.",
    ar: "**السجلات** — يتحكم في مستوى السجل (`trace` و`debug` و`info` و`warn` و`error` و`fatal`) وعرض الطابع الزمني وملف الإخراج."
  },
  dns: {
    en: "**DNS Engine** — Configures typed DNS servers (`local`, `udp`, `https`, `tls`, `quic`, `tailscale`, `fakeip`), DNS routing rules, and caching strategy.",
    "zh-CN": "**DNS 引擎** — 配置类型化 DNS 服务器（`local`、`udp`、`https`、`tls`、`quic`、`tailscale`、`fakeip`）、DNS 分流规则与缓存策略。",
    "zh-TW": "**DNS 引擎** — 設定類型化 DNS 伺服器（`local`、`udp`、`https`、`tls`、`quic`、`tailscale`、`fakeip`）、DNS 分流規則與快取策略。",
    hi: "**DNS इंजन** — टाइप किए गए DNS सर्वर (`local`, `udp`, `https`, `tls`, `quic`, `tailscale`, `fakeip`), DNS रूटिंग नियम और कैशिंग रणनीति कॉन्फ़िगर करता है।",
    es: "**Motor DNS** — Configura servidores DNS tipados (`local`, `udp`, `https`, `tls`, `quic`, `tailscale`, `fakeip`), reglas DNS y estrategia de caché.",
    ar: "**محرك DNS** — يضبط خوادم DNS المصنّفة (`local` و`udp` و`https` و`tls` و`quic` و`tailscale` و`fakeip`) وقواعد توجيه DNS واستراتيجية التخزين المؤقت."
  },
  ntp: {
    en: "**NTP Client** — Synchronizes internal clock for TLS/time-sensitive protocols without modifying system time.",
    "zh-CN": "**NTP 时间同步** — 为 TLS 等时间敏感协议提供内部时钟校准（不修改系统时间）。",
    "zh-TW": "**NTP 時間同步** — 為 TLS 等時間敏感協定提供內部時鐘校準（不修改系統時間）。",
    hi: "**NTP क्लाइंट** — सिस्टम समय बदले बिना TLS और समय-संवेदनशील प्रोटोकॉल के लिए आंतरिक घड़ी सिंक्रनाइज़ करता है।",
    es: "**Cliente NTP** — Sincroniza el reloj interno para TLS y protocolos sensibles al tiempo sin modificar la hora del sistema.",
    ar: "**عميل NTP** — يزامن الساعة الداخلية لبروتوكولات TLS والبروتوكولات الحساسة للوقت دون تعديل وقت النظام."
  },
  certificate: {
    en: "**TLS Root Certificates** — Configures trusted CA certificate store (`system`, `mozilla`, `chrome`, `none`) and custom PEM certificates.",
    "zh-CN": "**TLS 根证书** — 配置受信任的 CA 证书库（`system`、`mozilla`、`chrome`、`none`）及自定义 PEM 证书。",
    "zh-TW": "**TLS 根憑證** — 設定受信任的 CA 憑證庫（`system`、`mozilla`、`chrome`、`none`）及自訂 PEM 憑證。",
    hi: "**TLS रूट प्रमाणपत्र** — विश्वसनीय CA प्रमाणपत्र स्टोर (`system`, `mozilla`, `chrome`, `none`) और कस्टम PEM प्रमाणपत्र कॉन्फ़िगर करता है।",
    es: "**Certificados raíz TLS** — Configura el almacén de CA de confianza (`system`, `mozilla`, `chrome`, `none`) y certificados PEM personalizados.",
    ar: "**شهادات جذر TLS** — يضبط مخزن شهادات CA الموثوقة (`system` و`mozilla` و`chrome` و`none`) وشهادات PEM المخصصة."
  },
  certificate_providers: {
    en: "**Certificate Providers** — Reusable TLS certificate providers (e.g. ACME) referenced by tag.",
    "zh-CN": "**证书提供者** — 可按 `tag` 复用的 TLS 证书提供者（如 ACME 自动签发）。",
    "zh-TW": "**憑證提供者** — 可依 `tag` 重複使用的 TLS 憑證提供者（如 ACME 自動簽發）。",
    hi: "**प्रमाणपत्र प्रदाता** — टैग द्वारा संदर्भित पुन: उपयोग योग्य TLS प्रमाणपत्र प्रदाता (जैसे ACME)।",
    es: "**Proveedores de certificados** — Proveedores TLS reutilizables (p. ej., ACME) referenciados por `tag`.",
    ar: "**مزوّدو الشهادات** — مزوّدو شهادات TLS القابلون لإعادة الاستخدام (مثل ACME) والمشار إليهم عبر `tag`."
  },
  http_clients: {
    en: "**HTTP Clients** — Reusable HTTP client definitions referenced by remote rule-sets or services.",
    "zh-CN": "**HTTP 客户端** — 可供远程规则集或服务按 `tag` 引用的复用 HTTP 客户端配置。",
    "zh-TW": "**HTTP 用戶端** — 可供遠端規則集或服務依 `tag` 引用的共用 HTTP 用戶端設定。",
    hi: "**HTTP क्लाइंट्स** — रिमोट रूल-सेट्स या सेवाओं द्वारा संदर्भित पुन: उपयोग योग्य HTTP क्लाइंट परिभाषाएँ।",
    es: "**Clientes HTTP** — Definiciones reutilizables de clientes HTTP referenciadas por conjuntos de reglas remotos o servicios.",
    ar: "**عملاء HTTP** — تعريفات عملاء HTTP قابلة لإعادة الاستخدام تشير إليها مجموعات القواعد عن بُعد أو الخدمات."
  },
  network_namespaces: {
    en: "**Network Namespaces** — Linux network namespace definitions referenced by tag.",
    "zh-CN": "**网络命名空间** — Linux 网络命名空间定义，可按 `tag` 引用。",
    "zh-TW": "**網路命名空間** — Linux 網路命名空間定義，可依 `tag` 引用。",
    hi: "**नेटवर्क नेमस्पेस** — टैग द्वारा संदर्भित Linux नेटवर्क नेमस्पेस परिभाषाएँ।",
    es: "**Espacios de nombres de red** — Definiciones de namespaces de red de Linux referenciadas por `tag`.",
    ar: "**نطاقات أسماء الشبكة** — تعريفات نطاقات أسماء شبكة Linux المشار إليها عبر `tag`."
  },
  endpoints: {
    en: "**Mesh & VPN Endpoints** — Bidirectional first-class network endpoints (`tailscale`, `wireguard`, etc.) usable as both inbound and outbound targets.",
    "zh-CN": "**组网端点（Endpoints）** — 双向网络端点（如 `tailscale`、`wireguard`），在路由中同时可作为入站和出站目标引用。",
    "zh-TW": "**組網端點（Endpoints）** — 雙向網路端點（如 `tailscale`、`wireguard`），在路由中可同時作為入站與出站目標引用。",
    hi: "**मेश और VPN एंडपॉइंट्स** — द्विदिश प्रथम-श्रेणी नेटवर्क एंडपॉइंट्स (`tailscale`, `wireguard`, आदि) जो इनबाउंड और आउटबाउंड दोनों लक्ष्यों के रूप में उपयोगी हैं।",
    es: "**Endpoints Mesh y VPN** — Endpoints de red bidireccionales (`tailscale`, `wireguard`, etc.) utilizables como entrada y salida.",
    ar: "**نقاط نهاية الشبكة وVPN** — نقاط نهاية ثنائية الاتجاه (`tailscale` و`wireguard` وغيرها) يمكن استخدامها كمداخل ومخارج."
  },
  inbounds: {
    en: "**Inbounds** — Local listeners and virtual interfaces (`mixed`, `tun`, `socks`, `http`, `tproxy`, `redirect`) accepting incoming traffic.",
    "zh-CN": "**入站（Inbounds）** — 本地代理监听与虚拟网卡入口（`mixed`、`tun`、`socks`、`http`、`tproxy`、`redirect`）。",
    "zh-TW": "**入站（Inbounds）** — 本機代理監聽與虛擬網路卡入口（`mixed`、`tun`、`socks`、`http`、`tproxy`、`redirect`）。",
    hi: "**इनबाउंड्स** — स्थानीय लिसनर और वर्चुअल इंटरफ़ेस (`mixed`, `tun`, `socks`, `http`, `tproxy`, `redirect`) जो आने वाला ट्रैफ़िक स्वीकार करते हैं।",
    es: "**Entradas (Inbounds)** — Oyentes locales e interfaces virtuales (`mixed`, `tun`, `socks`, `http`, `tproxy`, `redirect`) que aceptan tráfico entrante.",
    ar: "**المداخل (Inbounds)** — منافذ الاستماع المحلية والواجهات الافتراضية (`mixed` و`tun` و`socks` و`http` و`tproxy` و`redirect`) لاستقبال حركة البيانات."
  },
  outbounds: {
    en: "**Outbounds** — Upstream proxy nodes and policy groups (`selector`, `urltest`, `direct`, `vless`, `vmess`, `trojan`, `shadowsocks`, `hysteria2`, `tuic`, `anytls`, etc.).",
    "zh-CN": "**出站（Outbounds）** — 上游代理节点与策略组（`selector`、`urltest`、`direct`、`vless`、`vmess`、`trojan`、`shadowsocks`、`hysteria2`、`tuic`、`anytls` 等）。",
    "zh-TW": "**出站（Outbounds）** — 上游代理節點與策略組（`selector`、`urltest`、`direct`、`vless`、`vmess`、`trojan`、`shadowsocks`、`hysteria2`、`tuic`、`anytls` 等）。",
    hi: "**आउटबाउंड्स** — अपस्ट्रीम प्रॉक्सी नोड्स और पॉलिसी समूह (`selector`, `urltest`, `direct`, `vless`, `vmess`, `trojan`, `shadowsocks`, `hysteria2`, `tuic`, `anytls`, आदि)।",
    es: "**Salidas (Outbounds)** — Nodos proxy ascendentes y grupos de políticas (`selector`, `urltest`, `direct`, `vless`, `vmess`, `trojan`, `shadowsocks`, `hysteria2`, `tuic`, `anytls`, etc.).",
    ar: "**المخارج (Outbounds)** — عُقد الوكيل ومجموعات السياسات (`selector` و`urltest` و`direct` و`vless` و`vmess` و`trojan` و`shadowsocks` و`hysteria2` و`tuic` و`anytls` وغيرها)."
  },
  route: {
    en: "**Routing Engine** — Defines ordered rule actions (`sniff`, `hijack-dns`, `resolve`, `route`, `reject`), binary/source `rule_set` definitions, `default_domain_resolver`, and `final` fallback.",
    "zh-CN": "**路由引擎（Route）** — 定义有序路由动作（`sniff`、`hijack-dns`、`resolve`、`route`、`reject`）、`rule_set` 规则集、`default_domain_resolver` 与默认兜底出口 `final`。",
    "zh-TW": "**路由引擎（Route）** — 定義有序路由動作（`sniff`、`hijack-dns`、`resolve`、`route`、`reject`）、`rule_set` 規則集、`default_domain_resolver` 與預設出口 `final`。",
    hi: "**रूटिंग इंजन** — क्रमबद्ध नियम क्रियाएँ (`sniff`, `hijack-dns`, `resolve`, `route`, `reject`), `rule_set` परिभाषाएँ, `default_domain_resolver` और `final` फ़ॉलबैक निर्धारित करता है।",
    es: "**Motor de enrutamiento** — Define acciones ordenadas (`sniff`, `hijack-dns`, `resolve`, `route`, `reject`), definiciones `rule_set`, `default_domain_resolver` y salida por defecto `final`.",
    ar: "**محرك التوجيه** — يحدّد إجراءات القواعد المرتّبة (`sniff` و`hijack-dns` و`resolve` و`route` و`reject`) وتعريفات `rule_set` و`default_domain_resolver` والمخرج الافتراضي `final`."
  },
  services: {
    en: "**Services** — Auxiliary background network services (`resolved`, `derp`, etc.) managed by sing-box.",
    "zh-CN": "**内置服务（Services）** — 由 sing-box 托管的附加网络服务（如 `resolved`、`derp` 等）。",
    "zh-TW": "**內建服務（Services）** — 由 sing-box 託管的附加網路服務（如 `resolved`、`derp` 等）。",
    hi: "**सेवाएँ** — sing-box द्वारा प्रबंधित सहायक पृष्ठभूमि नेटवर्क सेवाएँ (`resolved`, `derp`, आदि)।",
    es: "**Servicios** — Servicios auxiliares de red en segundo plano (`resolved`, `derp`, etc.) gestionados por sing-box.",
    ar: "**الخدمات** — خدمات الشبكة المساعدة في الخلفية (`resolved` و`derp` وغيرها) التي يديرها sing-box."
  },
  experimental: {
    en: "**Experimental** — Runtime control & persistence (`clash_api` controller, `cache_file` for rule-set & FakeIP persistence, `v2ray_api`).",
    "zh-CN": "**实验性功能** — 运行时控制与持久化（`clash_api` 控制器、`cache_file` 规则集/FakeIP/节点选择缓存、`v2ray_api`）。",
    "zh-TW": "**實驗性功能** — 執行期控制與持久化（`clash_api` 控制器、`cache_file` 規則集/FakeIP/節點選擇快取、`v2ray_api`）。",
    hi: "**प्रायोगिक** — रनटाइम नियंत्रण और दृढ़ता (`clash_api` कंट्रोलर, रूल-सेट और FakeIP दृढ़ता के लिए `cache_file`, `v2ray_api`)।",
    es: "**Experimental** — Control en tiempo de ejecución y persistencia (controlador `clash_api`, `cache_file` para conjuntos de reglas y FakeIP, `v2ray_api`).",
    ar: "**تجريبي** — التحكم أثناء التشغيل والتخزين الدائم (وحدة تحكم `clash_api` و`cache_file` لحفظ مجموعات القواعد وFakeIP و`v2ray_api`)."
  }
};

const COMMON_PROPERTY_DOCS: DocDict = {
  tag: {
    en: "Unique identifier used to reference this item in rules, detours, or DNS servers.",
    "zh-CN": "唯一标识符（Tag），用于在路由规则、前置代理（detour）或 DNS 中引用此项。",
    "zh-TW": "唯一識別碼（Tag），用於在路由規則、前置代理（detour）或 DNS 中引用此項目。",
    hi: "नियमों, डिटूर या DNS सर्वरों में इस आइटम का संदर्भ देने के लिए अद्वितीय पहचानकर्ता।",
    es: "Identificador único utilizado para referenciar este elemento en reglas, desvíos o servidores DNS.",
    ar: "معرّف فريد يُستخدم للإشارة إلى هذا العنصر في القواعد أو تحويلات المسار أو خوادم DNS."
  },
  type: {
    en: "Protocol or component type discriminator.",
    "zh-CN": "协议或组件类型标识。",
    "zh-TW": "協定或元件類型識別。",
    hi: "प्रोटोकॉल या घटक प्रकार विभेदक।",
    es: "Discriminador de tipo de protocolo o componente.",
    ar: "محدّد نوع البروتوكول أو المكوّن."
  },
  detour: {
    en: "Tag of an upstream outbound or endpoint to dial through instead of connecting directly.",
    "zh-CN": "前置代理出口的 `tag`，用于通过另一节点或端点转发连接。",
    "zh-TW": "前置代理出口的 `tag`，用於透過另一節點或端點轉發連線。",
    hi: "सीधे कनेक्ट करने के बजाय जिसके माध्यम से डायल किया जाए, उस अपस्ट्रीम आउटबाउंड या एंडपॉइंट का टैग।",
    es: "Etiqueta de una salida o endpoint ascendente a través del cual conectar en lugar de hacerlo directamente.",
    ar: "وسم مخرج أو نقطة نهاية صاعدة يتم الاتصال عبرها بدلاً من الاتصال المباشر."
  },
  domain_resolver: {
    en: "Tag of the DNS server used to resolve domain addresses for this dialer (required in sing-box 1.12+ when `route.default_domain_resolver` is unset).",
    "zh-CN": "用于解析此连接目标域名的 DNS 服务器 `tag`（sing-box 1.12+ 中若未设置 `route.default_domain_resolver` 则必须指定）。",
    "zh-TW": "用於解析此連線目標網域的 DNS 伺服器 `tag`（sing-box 1.12+ 中若未設定 `route.default_domain_resolver` 則必須指定）。",
    hi: "इस डायलर के लिए डोमेन पते हल करने वाले DNS सर्वर का टैग (जब `route.default_domain_resolver` सेट न हो तो sing-box 1.12+ में आवश्यक)।",
    es: "Etiqueta del servidor DNS usado para resolver dominios en este marcador (requerido en sing-box 1.12+ si `route.default_domain_resolver` no está definido).",
    ar: "وسم خادم DNS المستخدم لتحليل عناوين النطاقات لهذا المتصل (مطلوب في sing-box 1.12+ عند عدم تعيين `route.default_domain_resolver`)."
  },
  default_domain_resolver: {
    en: "Default DNS server tag (or object) used by all outbounds and endpoints when dialing domain names. Required in sing-box 1.14+.",
    "zh-CN": "默认域名解析器（DNS 服务器 `tag` 或对象），供所有出站与端点在连接域名时使用（sing-box 1.14+ 必需）。",
    "zh-TW": "預設網域解析器（DNS 伺服器 `tag` 或物件），供所有出站與端點在連線網域時使用（sing-box 1.14+ 必需）。",
    hi: "डोमेन नाम डायल करते समय सभी आउटबाउंड और एंडपॉइंट्स द्वारा प्रयुक्त डिफ़ॉल्ट DNS सर्वर टैग (या ऑब्जेक्ट)। sing-box 1.14+ में आवश्यक।",
    es: "Etiqueta (u objeto) de servidor DNS predeterminado usada por todas las salidas y endpoints al resolver dominios. Obligatorio en sing-box 1.14+.",
    ar: "وسم (أو كائن) خادم DNS الافتراضي المستخدم من جميع المخارج ونقاط النهاية عند الاتصال بالنطاقات. مطلوب في sing-box 1.14+."
  },
  auto_detect_interface: {
    en: "Automatically bind outbound connections to the system's default network interface to avoid TUN routing loops.",
    "zh-CN": "自动绑定系统默认物理网卡发起出站连接，避免在开启 TUN 时产生路由回环。",
    "zh-TW": "自動繫結系統預設實體網路卡發起出站連線，避免在開啟 TUN 時產生路由迴圈。",
    hi: "TUN रूटिंग लूप से बचने के लिए आउटबाउंड कनेक्शन को सिस्टम के डिफ़ॉल्ट नेटवर्क इंटरफ़ेस से स्वचालित रूप से बाँधें।",
    es: "Vincula automáticamente las conexiones salientes a la interfaz predeterminada del sistema para evitar bucles de enrutamiento TUN.",
    ar: "ربط الاتصالات الصاعدة تلقائياً بواجهة الشبكة الافتراضية للنظام لتجنب حلقات توجيه TUN."
  },
  final: {
    en: "Fallback target tag used when no rule matches.",
    "zh-CN": "当所有规则均未命中时使用的默认兜底目标 `tag`。",
    "zh-TW": "當所有規則均未符合時使用的預設出口目標 `tag`。",
    hi: "कोई नियम मेल न खाने पर प्रयुक्त फ़ॉलबैक लक्ष्य टैग।",
    es: "Etiqueta de destino predeterminada utilizada cuando ninguna regla coincide.",
    ar: "وسم الهدف الاحتياطي المستخدم عند عدم تطابق أي قاعدة."
  },
  rule_set: {
    en: "Modular binary (`.srs`) or source (`.json`) rule-set definitions or tag references reusable across `route` and `dns`.",
    "zh-CN": "模块化二进制（`.srs`）或源码（`.json`）规则集定义或引用，可在 `route` 与 `dns` 中复用。",
    "zh-TW": "模組化二進位（`.srs`）或原始碼（`.json`）規則集定義或引用，可在 `route` 與 `dns` 中重複使用。",
    hi: "मॉड्यूलर बाइनरी (`.srs`) या स्रोत (`.json`) रूल-सेट परिभाषाएँ या टैग संदर्भ जो `route` और `dns` में पुन: उपयोग योग्य हैं।",
    es: "Definiciones o referencias de conjuntos de reglas binarios (`.srs`) o fuente (`.json`) reutilizables entre `route` y `dns`.",
    ar: "تعريفات أو مراجع مجموعات القواعد الثنائية (`.srs`) أو المصدرية (`.json`) القابلة لإعادة الاستخدام في `route` و`dns`."
  },
  action: {
    en: "Rule pipeline action (`route`, `reject`, `hijack-dns`, `sniff`, `resolve`, `route-options`).",
    "zh-CN": "规则动作类型（`route`、`reject`、`hijack-dns`、`sniff`、`resolve`、`route-options`）。",
    "zh-TW": "規則動作類型（`route`、`reject`、`hijack-dns`、`sniff`、`resolve`、`route-options`）。",
    hi: "नियम पाइपलाइन क्रिया (`route`, `reject`, `hijack-dns`, `sniff`, `resolve`, `route-options`)।",
    es: "Acción de regla (`route`, `reject`, `hijack-dns`, `sniff`, `resolve`, `route-options`).",
    ar: "إجراء القاعدة (`route` و`reject` و`hijack-dns` و`sniff` و`resolve` و`route-options`)."
  },
  outbound: {
    en: "Target outbound or endpoint `tag` when `action` is `route` (or omitted).",
    "zh-CN": "匹配此规则后的目标出站或端点 `tag`。",
    "zh-TW": "符合此規則後的目標出站或端點 `tag`。",
    hi: "जब `action` `route` हो (या अनुपस्थित हो), तो लक्ष्य आउटबाउंड या एंडपॉइंट `tag`।",
    es: "Etiqueta `tag` de salida o endpoint de destino cuando `action` es `route` (o se omite).",
    ar: "وسم المخرج أو نقطة النهاية المستهدفة عندما يكون `action` هو `route` (أو محذوفاً)."
  },
  clash_api: {
    en: "Clash-compatible REST & WebSocket API used by Singland for live node switching, connections, and rules inspection.",
    "zh-CN": "兼容 Clash 的 REST/WebSocket 控制器接口，供 Singland 实现节点切换、连接监控与规则查看。",
    "zh-TW": "相容 Clash 的 REST/WebSocket 控制器介面，供 Singland 實現節點切換、連線監控與規則檢視。",
    hi: "Singland द्वारा लाइव नोड स्विचिंग, कनेक्शन और नियमों की जाँच के लिए प्रयुक्त Clash-संगत REST और WebSocket API।",
    es: "API REST y WebSocket compatible con Clash usada por Singland para cambiar nodos, ver conexiones e inspeccionar reglas.",
    ar: "واجهة REST وWebSocket متوافقة مع Clash يستخدمها Singland لتبديل العُقد ومراقبة الاتصالات وفحص القواعد."
  },
  cache_file: {
    en: "SQLite cache file storing selected proxy group choices, remote `.srs` rule-sets, and FakeIP mappings across restarts.",
    "zh-CN": "本地缓存文件，用于在重启后持久化节点选择状态、远程 `.srs` 规则集与 FakeIP 映射。",
    "zh-TW": "本機快取檔案，用於在重新啟動後持久化節點選擇狀態、遠端 `.srs` 規則集與 FakeIP 對應。",
    hi: "SQLite कैश फ़ाइल जो पुनरारंभ के दौरान चयनित प्रॉक्सी समूह विकल्प, रिमोट `.srs` रूल-सेट और FakeIP मैपिंग संग्रहीत करती है।",
    es: "Archivo caché SQLite que guarda las selecciones de grupos proxy, conjuntos `.srs` remotos y asignaciones FakeIP entre reinicios.",
    ar: "ملف ذاكرة تخزين مؤقت SQLite يحفظ اختيارات مجموعات الوكيل ومجموعات `.srs` عن بُعد وتعيينات FakeIP عبر عمليات إعادة التشغيل."
  },
  state_directory: {
    en: "Directory path storing persistent Tailscale node identity and keys across restarts.",
    "zh-CN": "用于跨重启持久化 Tailscale 设备身份与密钥的状态目录路径。",
    "zh-TW": "用於跨重新啟動持久化 Tailscale 裝置身分與金鑰的狀態目錄路徑。",
    hi: "पुनरारंभ के बीच स्थायी Tailscale नोड पहचान और कुंजियों को संग्रहीत करने वाला निर्देशिका पथ।",
    es: "Ruta de directorio que almacena de forma persistente la identidad y las claves del nodo Tailscale.",
    ar: "مسار الدليل الذي يخزّن هوية عقدة Tailscale ومفاتيحها بشكل دائم عبر عمليات إعادة التشغيل."
  },
  control_url: {
    en: "Tailscale coordination server URL (default official Tailscale, or your self-hosted Headscale URL).",
    "zh-CN": "Tailscale 控制服务器地址（默认官方服务，或填写自建 Headscale 地址）。",
    "zh-TW": "Tailscale 控制伺服器位址（預設官方服務，或填寫自建 Headscale 位址）。",
    hi: "Tailscale समन्वय सर्वर URL (डिफ़ॉल्ट आधिकारिक Tailscale, या आपका स्व-होस्टेड Headscale URL)।",
    es: "URL del servidor de coordinación de Tailscale (Tailscale oficial por defecto o tu instancia Headscale).",
    ar: "رابط خادم تنسيق Tailscale (الافتراضي الرسمي لـ Tailscale أو رابط Headscale المستضاف ذاتياً)."
  },
  auth_key: {
    en: "Pre-authenticated key for unattended Tailscale/Headscale login. Leave empty to authenticate via browser URL.",
    "zh-CN": "Tailscale / Headscale 预认证密钥；留空时可通过日志输出的浏览器链接交互授权。",
    "zh-TW": "Tailscale / Headscale 預先認證金鑰；留空時可透過日誌輸出的瀏覽器連結進行互動授權。",
    hi: "स्वचालित Tailscale/Headscale लॉगिन के लिए पूर्व-प्रमाणित कुंजी। ब्राउज़र URL से प्रमाणीकरण के लिए खाली छोड़ें।",
    es: "Clave preautenticada para iniciar sesión sin supervisión en Tailscale/Headscale. Déjalo vacío para autenticarte en el navegador.",
    ar: "مفتاح مصادقة مسبق لتسجيل الدخول التلقائي إلى Tailscale/Headscale. اتركه فارغاً للمصادقة عبر رابط المتصفح."
  },
  accept_routes: {
    en: "Accept subnet routes advertised by other Tailscale peers.",
    "zh-CN": "接收 Tailnet 中其他节点通告的子网路由。",
    "zh-TW": "接收 Tailnet 中其他節點通告的子網路由。",
    hi: "अन्य Tailscale पीयर्स द्वारा विज्ञापित सबनेट रूट स्वीकार करें।",
    es: "Aceptar rutas de subred anunciadas por otros pares de Tailscale.",
    ar: "قبول مسارات الشبكات الفرعية المعلَنة من نظراء Tailscale الآخرين."
  },
  exit_node: {
    en: "Route traffic through a Tailscale exit node (specified by Tailscale IP or hostname).",
    "zh-CN": "通过指定的 Tailscale 出口节点转发流量（可填 Tailscale IP 或主机名）。",
    "zh-TW": "透過指定的 Tailscale 出口節點轉發流量（可填 Tailscale IP 或主機名稱）。",
    hi: "Tailscale एग्ज़िट नोड (Tailscale IP या होस्टनेम द्वारा निर्दिष्ट) के माध्यम से ट्रैफ़िक रूट करें।",
    es: "Enrutar el tráfico a través de un nodo de salida de Tailscale (especificado por IP de Tailscale o nombre de host).",
    ar: "توجيه حركة البيانات عبر عقدة خروج Tailscale (تُحدَّد بعنوان Tailscale IP أو اسم المضيف)."
  },
  private_key: {
    en: "Base64-encoded WireGuard Curve25519 private key.",
    "zh-CN": "Base64 编码的 WireGuard Curve25519 私钥。",
    "zh-TW": "Base64 編碼的 WireGuard Curve25519 私鑰。",
    hi: "Base64-एन्कोडेड WireGuard Curve25519 निजी कुंजी।",
    es: "Clave privada WireGuard Curve25519 codificada en Base64.",
    ar: "مفتاح WireGuard Curve25519 الخاص المرمّز بتنسيق Base64."
  },
  public_key: {
    en: "Base64-encoded WireGuard peer public key.",
    "zh-CN": "Base64 编码的 WireGuard 对端公钥。",
    "zh-TW": "Base64 編碼的 WireGuard 對端公鑰。",
    hi: "Base64-एन्कोडेड WireGuard पीयर सार्वजनिक कुंजी।",
    es: "Clave pública del par WireGuard codificada en Base64.",
    ar: "المفتاح العام لنظير WireGuard المرمّز بتنسيق Base64."
  },
  peers: {
    en: "List of remote WireGuard peers (`address`, `port`, `public_key`, `allowed_ips`, `persistent_keepalive_interval`, `reserved`).",
    "zh-CN": "WireGuard 远端对端节点列表（包含 `address`、`port`、`public_key`、`allowed_ips`、`persistent_keepalive_interval`、`reserved`）。",
    "zh-TW": "WireGuard 遠端對端節點清單（包含 `address`、`port`、`public_key`、`allowed_ips`、`persistent_keepalive_interval`、`reserved`）。",
    hi: "रिमोट WireGuard पीयर्स की सूची (`address`, `port`, `public_key`, `allowed_ips`, `persistent_keepalive_interval`, `reserved`)।",
    es: "Lista de pares WireGuard remotos (`address`, `port`, `public_key`, `allowed_ips`, `persistent_keepalive_interval`, `reserved`).",
    ar: "قائمة نظراء WireGuard البعيدين (`address` و`port` و`public_key` و`allowed_ips` و`persistent_keepalive_interval` و`reserved`)."
  }
};

const SCHEMA_URI = "https://sing-box.sagernet.org/schema.json";

@Injectable({
  providedIn: "root"
})
export class SingboxSchemaService {
  readonly loaded = signal(false);
  readonly singboxVersion = signal<string>("");
  readonly loadError = signal<string | null>(null);

  private rawSchemaObject: Record<string, unknown> | null = null;
  private currentLocale: Locale = "en";

  async init(locale: Locale): Promise<void> {
    this.currentLocale = locale;
    try {
      const dto = await invoke<SingboxSchemaDto>("get_singbox_schema");
      const parsed = JSON.parse(dto.schemaJson) as Record<string, unknown>;
      this.rawSchemaObject = parsed;
      this.singboxVersion.set(dto.version);
      this.loadError.set(null);
      this.applyToMonaco(locale);
      this.loaded.set(true);
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      this.loadError.set(msg);
      // Still enable strict JSON validation even if binary schema is unavailable.
      jsonDefaults.setDiagnosticsOptions({
        validate: true,
        allowComments: false,
        trailingCommas: "error",
        schemaValidation: "warning",
        schemas: []
      });
    }
  }

  updateLocale(locale: Locale): void {
    if (this.currentLocale === locale) return;
    this.currentLocale = locale;
    if (this.rawSchemaObject) {
      this.applyToMonaco(locale);
    }
  }

  private applyToMonaco(locale: Locale): void {
    if (!this.rawSchemaObject) return;
    const cloned = structuredClone(this.rawSchemaObject);
    this.enrichSchemaDescriptions(cloned, locale);

    jsonDefaults.setDiagnosticsOptions({
      validate: true,
      allowComments: false,
      trailingCommas: "error",
      enableSchemaRequest: false,
      schemaValidation: "warning",
      schemas: [
        {
          uri: SCHEMA_URI,
          fileMatch: ["*"],
          schema: cloned
        }
      ]
    });
  }

  private enrichSchemaDescriptions(schema: Record<string, unknown>, locale: Locale): void {
    const topProps = schema["properties"];
    if (topProps && typeof topProps === "object" && !Array.isArray(topProps)) {
      for (const [key, propVal] of Object.entries(topProps as Record<string, unknown>)) {
        const doc = TOP_LEVEL_DOCS[key];
        if (doc && propVal && typeof propVal === "object" && !Array.isArray(propVal)) {
          (propVal as Record<string, unknown>)["markdownDescription"] = doc[locale];
        }
      }
    }

    const walk = (node: unknown) => {
      if (!node || typeof node !== "object") return;
      if (Array.isArray(node)) {
        for (const item of node) walk(item);
        return;
      }
      const obj = node as Record<string, unknown>;
      const props = obj["properties"];
      if (props && typeof props === "object" && !Array.isArray(props)) {
        for (const [key, propVal] of Object.entries(props as Record<string, unknown>)) {
          if (propVal && typeof propVal === "object" && !Array.isArray(propVal)) {
            const pObj = propVal as Record<string, unknown>;
            const doc = COMMON_PROPERTY_DOCS[key];
            if (doc && !pObj["markdownDescription"]) {
              pObj["markdownDescription"] = doc[locale];
            }
          }
          walk(propVal);
        }
      }
      for (const branchKey of ["$defs", "definitions"]) {
        const defs = obj[branchKey];
        if (defs && typeof defs === "object" && !Array.isArray(defs)) {
          for (const defVal of Object.values(defs as Record<string, unknown>)) {
            walk(defVal);
          }
        }
      }
      for (const listKey of ["oneOf", "anyOf", "allOf"]) {
        const arr = obj[listKey];
        if (Array.isArray(arr)) {
          for (const item of arr) walk(item);
        }
      }
      if (obj["items"]) {
        walk(obj["items"]);
      }
    };

    walk(schema);
  }
}
