import { TranslationSchema } from "../i18n.types";

export const hi: TranslationSchema = {
  common: {
    confirm: "पुष्टि करें",
    cancel: "रद्द करें",
    close: "बंद करें",
    add: "जोड़ें",
    update: "अपडेट करें",
    edit: "संपादित करें",
    delete: "हटाएँ",
    export: "निर्यात करें",
    clear: "साफ़ करें",
    loading: "लोड हो रहा है",
    error: "त्रुटि",
    unknown: "अज्ञात",
    language: "भाषा"
  },
  nav: {
    ariaLabel: "मुख्य नेविगेशन",
    home: "होम",
    nodes: "नोड्स",
    rules: "नियम",
    connections: "कनेक्शन",
    logs: "लॉग्स",
    endpoints: "एंडपॉइंट्स",
    settings: "सेटिंग्स",
    singboxStart: "sing-box शुरू करें",
    singboxStop: "sing-box रोकें",
    singboxNoProfile: "पहले एक प्रोफ़ाइल चुनें",
    singboxStartFailed: "sing-box शुरू करने में विफल",
    singboxStopFailed: "sing-box रोकने में विफल"
  },
  window: {
    minimize: "छोटा करें",
    maximize: "बड़ा करें",
    restore: "पुनर्स्थापित करें",
    close: "बंद करें"
  },
  home: {
    title: "होम",
    status: {
      running: "चल रहा है",
      starting: "शुरू हो रहा है...",
      restarting: "पुनः आरंभ हो रहा है...",
      stopping: "रुक रहा है...",
      stopped: "रुका हुआ"
    },
    traffic: {
      title: "रियल-टाइम ट्रैफ़िक",
      ariaLabel: "रियल-टाइम डाउनलोड और अपलोड गति चार्ट",
      idle: "निष्क्रिय",
      idleHint: "लाइव ट्रैफ़िक देखने के लिए sing-box शुरू करें"
    },
    metrics: {
      downloadTotal: "कुल डाउनलोड",
      uploadTotal: "कुल अपलोड",
      activeConnections: "सक्रिय कनेक्शन",
      viewConnections: "कनेक्शन देखें",
      memory: "मेमोरी उपयोग",
      coreMemory: "sing-box कोर"
    },
    settings: {
      title: "त्वरित प्रॉक्सी सेटिंग्स",
      systemProxyShort: "स्थानीय प्रॉक्सी से सिस्टम ट्रैफ़िक रूट करें",
      tunShort: "वर्चुअल इंटरफ़ेस से सभी ट्रैफ़िक कैप्चर करें",
      portShort: "स्थानीय HTTP और SOCKS पोर्ट",
      allowLanShort: "LAN डिवाइस को कनेक्ट करने दें"
    },
    profiles: {
      title: "प्रोफ़ाइल"
    }
  },
  profiles: {
    title: "प्रोफ़ाइल",
    actions: {
      add: "जोड़ें"
    },
    status: {
      importing: "आयात हो रहा है...",
      updating: "अपडेट हो रहा है..."
    },
    drop: {
      title: "कॉन्फ़िगरेशन फ़ाइलें यहाँ छोड़ें",
      hint: "sing-box आयात करने या clash को स्वतः रूपांतरित करने के लिए छोड़ें"
    },
    empty: {
      title: "अभी कोई प्रोफ़ाइल नहीं है",
      hint: "sing-box या clash कॉन्फ़िग फ़ाइलें यहाँ छोड़ें, या नीचे से स्थानीय फ़ाइल या सदस्यता जोड़ें।",
      add: "प्रोफ़ाइल जोड़ें"
    },
    item: {
      active: "सक्रिय",
      options: "प्रोफ़ाइल विकल्प",
      clashBadge: "Clash",
      clashConvertedTooltip: "Clash YAML से रूपांतरित",
      dragToReorder: "क्रम बदलने के लिए खींचें"
    },
    menu: {
      rename: "नाम बदलें",
      openInEditor: "एडिटर में खोलें",
      delete: "हटाएँ"
    },
    renameModal: {
      title: "प्रोफ़ाइल का नाम बदलें"
    },
    deleteModal: {
      title: "प्रोफ़ाइल हटाएँ",
      subtitle: "यह क्रिया प्रोफ़ाइल और उसकी सहेजी गई फ़ाइल को हटा देगी।",
      confirmPrefix: "क्या आप वाकई ",
      confirmSuffix: " को हटाना चाहते हैं?"
    },
    form: {
      name: "नाम",
      namePlaceholder: "मेरी प्रोफ़ाइल",
      errorNameExists: "यह नाम पहले से मौजूद है",
      errorNameRequired: "कृपया प्रोफ़ाइल का नाम दर्ज करें"
    },
    subscription: {
      badge: "रिमोट",
      addAction: "URL आयात करें",
      addTitle: "सदस्यता आयात करें",
      editTitle: "सदस्यता सेटिंग्स",
      deepLinkSubtitle: "ब्राउज़र लिंक से खोला गया। आयात करने से पहले URL की जांच करें।",
      importAction: "आयात करें",
      importingStatus: "सदस्यता डाउनलोड और रूपांतरित हो रही है...",
      urlLabel: "सदस्यता URL",
      urlPlaceholder: "https://example.com/subscription",
      namePlaceholderOptional: "वैकल्पिक (खाली होने पर स्वतः पहचाना जाएगा)",
      autoUpdateLabel: "स्वतः अपडेट",
      autoUpdateHint: "पृष्ठभूमि में समय-समय पर इस सदस्यता को ताज़ा करें",
      intervalLabel: "अपडेट अंतराल",
      hoursUnit: "घंटे",
      updateNow: "सदस्यता अपडेट करें",
      editSettings: "सदस्यता सेटिंग्स",
      expireLabel: "समाप्ति {{date}}",
      errorUrlRequired: "कृपया सदस्यता URL दर्ज करें",
      errorInvalidUrl: "URL http:// या https:// से शुरू होना चाहिए",
      errorIntervalRange: "अंतराल 1 से 720 घंटे के बीच होना चाहिए",
      importSuccessTitle: "सदस्यता आयात की गई",
      updateSuccessTitle: "सदस्यता अपडेट की गई",
      updateFailedTitle: "सदस्यता अपडेट विफल"
    },
    notify: {
      openEditorFailed: "एडिटर खोलने में विफल",
      deleteFailed: "प्रोफ़ाइल हटाने में विफल",
      changeFailed: "प्रोफ़ाइल बदलने में विफल",
      hotReloadFailed: "प्रोफ़ाइल हॉट रीलोड विफल रहा",
      addProfileFailed: "प्रोफ़ाइल जोड़ने में विफल",
      clashConvertedTitle: "Clash कॉन्फ़िग रूपांतरित",
      clashConvertedBody: "{{name}} को sing-box JSON में रूपांतरित किया गया।",
      clashConvertedWithWarnings: "{{name}} रूपांतरित ({{count}} असंगत आइटम छोड़े गए)।",
      privilegeRequiredTitle: "प्रशासक अनुमति आवश्यक है",
      privilegeRequiredBody:
        "यह प्रोफ़ाइल TUN या विशेषाधिकार प्राप्त नेटवर्क सुविधाओं का उपयोग करती है। इसे सक्रिय करने के लिए कृपया सिस्टम अनुमति संकेत को स्वीकृत करें।"
    },
    error: {
      profileNotFound: "प्रोफ़ाइल नहीं मिली",
      fileNotFound: "फ़ाइल नहीं मिली"
    }
  },
  nodes: {
    title: "नोड्स",
    searchPlaceholder: "नोड्स खोजें...",
    selected: "चयनित",
    countOne: "{{count}} नोड",
    countOther: "{{count}} नोड्स",
    tabs: {
      ariaLabel: "नोड्स दृश्य",
      runtime: "नोड चयन",
      config: "नोड कॉन्फ़िग"
    },
    actions: {
      testAll: "सभी की जाँच करें",
      test: "जाँच करें",
      testGroup: "समूह लेटेंसी जाँचें",
      testNode: "नोड लेटेंसी जाँचें",
      refresh: "रीफ़्रेश करें",
      retry: "पुनः प्रयास करें",
      addNode: "नोड जोड़ें",
      openEditor: "एडिटर खोलें",
      editConfig: "नोड कॉन्फ़िग संपादित करें",
      locateInEditor: "एडिटर में खोजें",
      duplicate: "डुप्लिकेट करें"
    },
    sort: {
      ariaLabel: "नोड्स क्रमबद्ध करें",
      default: "डिफ़ॉल्ट",
      latency: "लेटेंसी"
    },
    mode: {
      ariaLabel: "प्रॉक्सी रूटिंग मोड",
      rule: "नियम",
      global: "ग्लोबल",
      direct: "डायरेक्ट",
      directNotice: "डायरेक्ट मोड सक्रिय है। सभी ट्रैफ़िक प्रॉक्सी नोड्स को छोड़कर सीधे कनेक्ट होगा।",
      globalBadge: "ग्लोबल"
    },
    delay: {
      timeout: "समय समाप्त"
    },
    config: {
      applying: "सहेजा जा रहा है...",
      saved: "सहेजा गया",
      searchPlaceholder: "नोड टैग, प्रोटोकॉल, सर्वर या समूह खोजें...",
      filterAriaLabel: "नोड श्रेणी फ़िल्टर करें",
      filterAll: "सभी",
      filterProxy: "प्रॉक्सी",
      filterGroup: "समूह",
      filterBuiltin: "अंतर्निहित",
      noProfileTitle: "कोई प्रोफ़ाइल चयनित नहीं है",
      noProfileHint: "नोड कॉन्फ़िगरेशन प्रबंधित करने के लिए पहले होम पृष्ठ पर एक प्रोफ़ाइल चुनें या आयात करें।",
      loadErrorTitle: "नोड कॉन्फ़िगरेशन लोड करने में विफल",
      emptyTitle: "कोई आउटबाउंड कॉन्फ़िगर नहीं है",
      emptyHint: "सक्रिय प्रोफ़ाइल में एक प्रॉक्सी नोड या समूह जोड़ें।",
      remoteWarning: "यह एक रिमोट सब्सक्रिप्शन प्रोफ़ाइल है। अगला सब्सक्रिप्शन अपडेट होने पर मैन्युअल बदलाव ओवरराइट हो सकते हैं।"
    },
    editor: {
      addTitle: "नोड जोड़ें",
      editTitle: "नोड संपादित करें",
      addSubtitle: "सक्रिय प्रोफ़ाइल में आउटबाउंड नोड या समूह जोड़ें।",
      modeAriaLabel: "संपादन मोड",
      modeForm: "फ़ॉर्म",
      modeJson: "रॉ JSON",
      formatJson: "JSON फ़ॉर्मेट करें",
      openExternal: "एडिटर में खोजें",
      typeLabel: "प्रोटोकॉल / प्रकार",
      tagLabel: "टैग (tag)",
      tagPlaceholder: "उदा. Tokyo-01",
      sectionServer: "सर्वर और क्रेडेंशियल",
      serverLabel: "सर्वर",
      portLabel: "पोर्ट",
      securityLabel: "सुरक्षा",
      methodLabel: "एन्क्रिप्शन विधि",
      passwordLabel: "पासवर्ड",
      usernameLabel: "उपयोगकर्ता नाम",
      congestionLabel: "कंजेशन नियंत्रण",
      showSecret: "पासवर्ड दिखाएँ",
      hideSecret: "पासवर्ड छिपाएँ",
      tlsDesc: "इस आउटबाउंड के लिए TLS एन्क्रिप्शन सक्षम करें।",
      tlsInsecureLabel: "असुरक्षित अनुमति दें",
      tlsInsecureDesc: "TLS सर्वर प्रमाणपत्र सत्यापन छोड़ें।",
      sectionTransport: "ट्रांसपोर्ट",
      transportTypeLabel: "ट्रांसपोर्ट प्रोटोकॉल",
      transportNone: "कोई नहीं (TCP)",
      groupMembersLabel: "समूह सदस्य",
      selectAllProxies: "सभी प्रॉक्सी चुनें",
      searchMembersPlaceholder: "सदस्य फ़िल्टर करें...",
      defaultMemberLabel: "डिफ़ॉल्ट चयन",
      defaultAuto: "पहला सदस्य (डिफ़ॉल्ट)",
      testUrlLabel: "परीक्षण URL",
      intervalLabel: "अंतराल",
      toleranceLabel: "सहनशीलता (ms)",
      sectionRouting: "रूटिंग और समूह",
      detourLabel: "डीटूर (अपस्ट्रीम आउटबाउंड)",
      detourNone: "कोई नहीं (डायरेक्ट)",
      joinGroupsLabel: "समूहों में शामिल करें",
      joinGroupsHint: "चुनें कि किन आउटबाउंड समूहों में यह नोड शामिल होना चाहिए।",
      preserveAdvancedHint: "उन्नत फ़ील्ड (Reality, uTLS, Multiplex, Obfs आदि) स्वचालित रूप से सुरक्षित रहते हैं और रॉ JSON में संपादित किए जा सकते हैं।",
      jsonHint: "sing-box आउटबाउंड JSON ऑब्जेक्ट को सीधे संपादित करें। सहेजने पर सक्रिय प्रोफ़ाइल अपडेट होगी और sing-box रीलोड होगा।",
      typeGroupSelector: "मैन्युअल समूह",
      typeGroupUrltest: "स्वचालित चयन",
      typeBuiltinDirect: "डायरेक्ट",
      typeBuiltinBlock: "ब्लॉक",
      errors: {
        tagRequired: "कृपया नोड टैग दर्ज करें।",
        tagExists: "इस टैग वाला आउटबाउंड पहले से मौजूद है।",
        typeRequired: "कृपया प्रोटोकॉल प्रकार चुनें।",
        serverRequired: "कृपया सर्वर पता दर्ज करें।",
        invalidPort: "पोर्ट 1 और 65535 के बीच एक पूर्णांक होना चाहिए।",
        uuidRequired: "कृपया UUID दर्ज करें।",
        passwordRequired: "कृपया पासवर्ड दर्ज करें।",
        groupMembersRequired: "कृपया इस समूह के लिए कम से कम एक सदस्य चुनें।",
        groupSelfRef: "कोई समूह स्वयं को सदस्य के रूप में शामिल नहीं कर सकता।",
        jsonMustBeObject: "आउटबाउंड कॉन्फ़िगरेशन एक JSON ऑब्जेक्ट होना चाहिए।",
        invalidJson: "अमान्य JSON: {{message}}"
      }
    },
    deleteModal: {
      title: "आउटबाउंड हटाएँ",
      subtitle: "यह सक्रिय प्रोफ़ाइल से आउटबाउंड को हटा देगा और समूह संदर्भ साफ़ कर देगा।",
      confirmPrefix: "क्या आप वाकई हटाना चाहते हैं ",
      confirmSuffix: "?"
    },
    empty: {
      stoppedTitle: "प्रॉक्सी सेवा नहीं चल रही है",
      stoppedHint: "पहले होम पृष्ठ पर एक प्रोफ़ाइल चुनें और सक्रिय करें।",
      goHome: "होम पर जाएँ",
      connectingTitle: "sing-box से कनेक्ट हो रहा है...",
      connectingHint: "प्रॉक्सी समूह और उपलब्ध नोड्स लोड हो रहे हैं।",
      errorTitle: "नोड्स लोड करने में असमर्थ",
      errorHint: "sing-box Clash API कंट्रोलर से संपर्क नहीं हो सका।",
      noGroupsTitle: "कोई चयन योग्य नोड समूह नहीं",
      noGroupsHint: "सक्रिय प्रोफ़ाइल में कोई selector या urltest आउटबाउंड समूह परिभाषित नहीं है।",
      noSearchResultsTitle: "कोई मिलान करने वाला नोड नहीं मिला",
      noSearchResultsHint: "अपना खोज शब्द बदलने या साफ़ करने का प्रयास करें।"
    },
    notify: {
      selectFailed: "नोड बदलने में विफल",
      delayFailed: "लेटेंसी परीक्षण विफल रहा",
      modeSwitchFailed: "प्रॉक्सी मोड बदलने में विफल",
      deleteFailed: "आउटबाउंड हटाने में विफल"
    }
  },
  rules: {
    title: "नियम",
    searchPlaceholder: {
      active: "नियम की शर्त, प्रकार या लक्ष्य खोजें...",
      custom: "कस्टम नियम मान, लक्ष्य या नोट खोजें...",
      ruleSets: "रूल सेट टैग, URL या पथ खोजें..."
    },
    tabs: {
      ariaLabel: "नियम दृश्य",
      active: "सक्रिय नियम",
      custom: "कस्टम नियम",
      ruleSets: "रूल सेट्स"
    },
    stats: {
      activeRules: "सक्रिय नियम",
      customRules: "कस्टम नियम",
      ruleSets: "रूल सेट्स",
      finalPrefix: "अंतिम: {{target}}"
    },
    filter: {
      targetAriaLabel: "लक्ष्य के अनुसार फ़िल्टर करें",
      allTargets: "सभी लक्ष्य",
      ruleSetTypeAriaLabel: "रूल सेट प्रकार के अनुसार फ़िल्टर करें",
      allTypes: "सभी प्रकार"
    },
    actions: {
      add: "नियम जोड़ें",
      refresh: "रीफ़्रेश करें",
      retry: "पुनः प्रयास करें",
      edit: "संपादित करें",
      delete: "हटाएँ",
      moveUp: "ऊपर ले जाएँ",
      moveDown: "नीचे ले जाएँ",
      toggleEnable: "नियम सक्षम/अक्षम करें",
      copy: "कॉपी करें",
      copied: "कॉपी किया गया",
      applying: "लागू हो रहा है...",
      saved: "लागू किया गया"
    },
    types: {
      domain: "डोमेन",
      domain_suffix: "डोमेन प्रत्यय",
      domain_keyword: "डोमेन कीवर्ड",
      domain_regex: "डोमेन रेगेक्स",
      ip_cidr: "IP CIDR",
      source_ip_cidr: "स्रोत IP CIDR",
      port: "पोर्ट",
      process_name: "प्रोसेस नाम",
      process_path: "प्रोसेस पथ",
      rule_set: "रूल सेट"
    },
    ruleAction: {
      route: "रूट",
      reject: "अस्वीकार"
    },
    badges: {
      final: "FINAL",
      invert: "उलटें",
      disabled: "अक्षम",
      missingTarget: "लक्ष्य प्रोफ़ाइल में नहीं है",
      builtinGeoip: "अंतर्निहित GeoIP",
      builtinGeosite: "अंतर्निहित Geosite",
      inlineRulesCount: "{{count}} नियम",
      noCondition: "सभी से मेल"
    },
    ruleSetTypes: {
      remote: "रिमोट",
      local: "स्थानीय",
      inline: "इनलाइन"
    },
    form: {
      addTitle: "कस्टम नियम जोड़ें",
      editTitle: "कस्टम नियम संपादित करें",
      subtitle: "प्रोफ़ाइल फ़ाइल को संपादित किए बिना नियम मोड में चलते समय प्रोफ़ाइल नियमों से पहले लागू किया जाता है।",
      typeLabel: "मिलान प्रकार",
      valueLabel: "मिलान मान",
      valueTip: "एकाधिक प्रविष्टियों को अल्पविराम से अलग करें।",
      actionLabel: "क्रिया",
      outboundLabel: "लक्ष्य आउटबाउंड",
      outboundPlaceholder: "उदा. direct, Proxy",
      outboundCustomOption: "कस्टम टैग...",
      invertLabel: "मिलान उलटें",
      invertDesc: "उस ट्रैफ़िक का मिलान करें जो इस शर्त को पूरा नहीं करता है",
      enabledLabel: "नियम सक्षम करें",
      remarkLabel: "नोट (वैकल्पिक)",
      remarkPlaceholder: "उदा. कार्य डोमेन डायरेक्ट",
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
        valueRequired: "कृपया कम से कम एक मिलान मान दर्ज करें",
        invalidPort: "पोर्ट 1 से 65535 के बीच के पूर्णांक होने चाहिए",
        invalidCidr: "मान्य IP या CIDR प्रविष्टियाँ दर्ज करें (उदा. 1.1.1.1 या 10.0.0.0/8)",
        invalidRegex: "अमान्य रेगुलर एक्सप्रेशन सिंटैक्स",
        outboundRequired: "कृपया एक लक्ष्य आउटबाउंड चुनें या दर्ज करें"
      }
    },
    detail: {
      title: "नियम विवरण",
      order: "प्राथमिकता",
      type: "नियम प्रकार",
      matcher: "मैचर",
      payload: "शर्त",
      action: "क्रिया",
      target: "लक्ष्य",
      rawProxy: "कोर लक्ष्य"
    },
    empty: {
      stoppedTitle: "प्रॉक्सी सेवा नहीं चल रही है",
      stoppedHint: "लाइव सक्रिय रूटिंग नियमों की जाँच के लिए होम से sing-box शुरू करें।",
      goHome: "होम पर जाएँ",
      connectingTitle: "sing-box से कनेक्ट हो रहा है...",
      connectingHint: "sing-box से सक्रिय रूटिंग नियम लोड हो रहे हैं।",
      errorTitle: "सक्रिय नियम लोड करने में असमर्थ",
      errorHint: "sing-box Clash API कंट्रोलर से संपर्क नहीं हो सका।",
      noActiveTitle: "कोई सक्रिय रूटिंग नियम नहीं",
      noActiveHint: "सक्रिय प्रोफ़ाइल में कोई रूटिंग नियम परिभाषित नहीं है।",
      noCustomTitle: "अभी कोई कस्टम नियम नहीं है",
      noCustomHint: "अपनी प्रोफ़ाइल फ़ाइल को बदले बिना विशिष्ट डोमेन, IP, पोर्ट या प्रोसेस के लिए रूटिंग ओवरराइड करने हेतु कस्टम नियम जोड़ें।",
      noRuleSetsTitle: "कोई रूल सेट कॉन्फ़िगर नहीं है",
      noRuleSetsHint: "सक्रिय प्रोफ़ाइल में route.rule_set के अंतर्गत कोई प्रविष्टि परिभाषित नहीं है।",
      noProfileTitle: "कोई सक्रिय प्रोफ़ाइल चयनित नहीं",
      noProfileHint: "इसके कॉन्फ़िगर किए गए रूल सेट देखने के लिए होम पृष्ठ पर एक प्रोफ़ाइल चुनें।",
      noSearchResultsTitle: "कोई मिलान करने वाला परिणाम नहीं",
      noSearchResultsHint: "अपना फ़िल्टर या खोज शब्द बदलने या साफ़ करने का प्रयास करें।"
    },
    notify: {
      saveFailed: "कस्टम नियम सहेजने में विफल",
      applyFailed: "कस्टम नियम सहेजे गए, लेकिन रीलोड विफल रहा"
    }
  },
  connections: {
    title: "कनेक्शन",
    searchPlaceholder: "होस्ट, IP, नियम, चेन या प्रोसेस खोजें...",
    tabs: {
      ariaLabel: "कनेक्शन स्थिति फ़िल्टर",
      active: "सक्रिय",
      closed: "बंद"
    },
    network: {
      ariaLabel: "नेटवर्क प्रोटोकॉल फ़िल्टर",
      all: "सभी",
      tcp: "TCP",
      udp: "UDP"
    },
    sort: {
      ariaLabel: "कनेक्शन क्रमबद्ध करें",
      latest: "नवीनतम",
      download: "डाउनलोड",
      upload: "अपलोड",
      speed: "गति",
      host: "होस्ट"
    },
    stats: {
      active: "सक्रिय",
      upload: "अपलोड",
      download: "डाउनलोड",
      paused: "रोका गया"
    },
    actions: {
      pause: "रोकें",
      resume: "जारी रखें",
      closeAll: "सभी बंद करें",
      closeOne: "कनेक्शन बंद करें",
      clearClosed: "साफ़ करें",
      refresh: "रीफ़्रेश करें",
      retry: "पुनः प्रयास करें",
      copy: "कॉपी करें",
      copied: "कॉपी किया गया"
    },
    status: {
      active: "सक्रिय",
      closed: "बंद"
    },
    detail: {
      title: "कनेक्शन विवरण",
      id: "ID",
      status: "स्थिति",
      host: "होस्ट",
      destination: "गंतव्य",
      source: "स्रोत",
      network: "नेटवर्क",
      inboundType: "इनबाउंड",
      dnsMode: "DNS मोड",
      process: "प्रोसेस",
      rule: "नियम",
      chain: "प्रॉक्सी चेन",
      upload: "अपलोड",
      download: "डाउनलोड",
      startTime: "प्रारंभ समय",
      duration: "अवधि"
    },
    empty: {
      stoppedTitle: "प्रॉक्सी सेवा नहीं चल रही है",
      stoppedHint: "पहले होम पृष्ठ पर एक प्रोफ़ाइल चुनें और सक्रिय करें।",
      goHome: "होम पर जाएँ",
      connectingTitle: "sing-box से कनेक्ट हो रहा है...",
      connectingHint: "लाइव नेटवर्क कनेक्शन लोड हो रहे हैं।",
      errorTitle: "कनेक्शन लोड करने में असमर्थ",
      errorHint: "sing-box Clash API कंट्रोलर से संपर्क नहीं हो सका।",
      noActiveTitle: "कोई सक्रिय कनेक्शन नहीं",
      noActiveHint: "sing-box के माध्यम से रूट किया गया लाइव ट्रैफ़िक यहाँ अपने आप दिखाई देगा।",
      noClosedTitle: "कोई बंद कनेक्शन नहीं",
      noClosedHint: "यह पृष्ठ खुला रहने के दौरान समाप्त होने वाले कनेक्शन यहाँ दर्ज किए जाते हैं।",
      noSearchResultsTitle: "कोई मिलान करने वाला कनेक्शन नहीं",
      noSearchResultsHint: "अपना फ़िल्टर या खोज शब्द बदलने या साफ़ करने का प्रयास करें।"
    },
    notify: {
      closeFailed: "कनेक्शन बंद करने में विफल",
      closeAllFailed: "सभी कनेक्शन बंद करने में विफल"
    }
  },
  logs: {
    title: "लॉग्स",
    entryCountOne: "{{count}} प्रविष्टि",
    entryCountOther: "{{count}} प्रविष्टियाँ",
    filterAriaLabel: "लॉग स्तर फ़िल्टर",
    levelAll: "सभी",
    emptyTitle: "अभी कोई लॉग नहीं है",
    emptyFilteredTitle: "कोई मिलान करने वाला {{level}} लॉग नहीं",
    emptyHint: "रनटाइम लॉग यहाँ स्ट्रीम करने के लिए कोई प्रोफ़ाइल शुरू करें या बदलें।",
    emptyFilteredHint: "ऊपर कोई अन्य स्तर फ़िल्टर चुनने का प्रयास करें।",
    exportDialogTitle: "लॉग्स निर्यात करें",
    exportFilterName: "लॉग फ़ाइल",
    notify: {
      exportSuccessTitle: "लॉग्स सफलतापूर्वक निर्यात हुए",
      exportSuccessBody: "लॉग्स {{path}} पर सहेजे गए",
      exportFailed: "लॉग्स निर्यात करने में विफल"
    }
  },
  settings: {
    title: "सेटिंग्स",
    appDescription:
      "sing-box के लिए एक हल्का डेस्कटॉप GUI, जो प्रोफ़ाइल स्विचिंग, संपादन और लॉग मॉनिटरिंग को तेज़ और सहज बनाए रखता है।",
    actions: {
      resetDefaults: "डिफ़ॉल्ट रीसेट करें",
      applying: "लागू हो रहा है...",
      saved: "लागू किया गया"
    },
    general: {
      title: "सामान्य",
      themeTitle: "रूप-रंग",
      themeDesc: "लाइट मोड, डार्क मोड चुनें या सिस्टम की थीम का पालन करें",
      themeAriaLabel: "थीम चयन",
      themes: {
        system: "सिस्टम",
        light: "लाइट",
        dark: "डार्क"
      },
      languageTitle: "भाषा",
      languageDesc: "Singland के लिए प्रदर्शन भाषा चुनें",
      followSystem: "सिस्टम के अनुसार ({{language}})",
      autostartTitle: "स्टार्टअप पर लॉन्च करें",
      autostartDesc: "साइन इन करने पर Singland को स्वचालित रूप से पृष्ठभूमि में शुरू करें"
    },
    proxy: {
      title: "प्रॉक्सी",
      modeTitle: "प्रॉक्सी मोड",
      modeDesc: "चुनें कि ट्रैफ़िक कैसे रूट हो: प्रोफ़ाइल नियमों के अनुसार, ग्लोबल प्रॉक्सी के माध्यम से, या सीधे",
      modeAriaLabel: "प्रॉक्सी रूटिंग मोड",
      modes: {
        rule: "नियम",
        global: "ग्लोबल",
        direct: "डायरेक्ट"
      },
      portTitle: "स्थानीय प्रॉक्सी पोर्ट",
      portDesc: "स्थानीय HTTP और SOCKS प्रॉक्सी कनेक्शन के लिए प्रयुक्त पोर्ट",
      portError: "1 से 65535 के बीच एक पोर्ट संख्या दर्ज करें",
      allowLanTitle: "LAN की अनुमति दें",
      allowLanDesc: "अपने स्थानीय नेटवर्क के अन्य उपकरणों को प्रॉक्सी पोर्ट के माध्यम से कनेक्ट होने की अनुमति दें",
      systemProxyTitle: "सिस्टम प्रॉक्सी",
      systemProxyDesc: "स्वचालित रूप से सिस्टम प्रॉक्सी कॉन्फ़िगर करें और स्थानीय व LAN पतों को बायपास करें"
    },
    tun: {
      title: "TUN मोड",
      enabledTitle: "TUN मोड सक्षम करें",
      enabledDesc: "सभी सिस्टम नेटवर्क ट्रैफ़िक को एक वर्चुअल नेटवर्क इंटरफ़ेस के माध्यम से रूट करें",
      stackTitle: "नेटवर्क स्टैक",
      stackDesc: "वर्चुअल नेटवर्क इंटरफ़ेस के लिए पैकेट प्रोसेसिंग मोड",
      stackAriaLabel: "TUN नेटवर्क स्टैक",
      stacks: {
        mixed: "Mixed",
        system: "System",
        gvisor: "gVisor"
      },
      strictRouteTitle: "सख्त रूट (Strict Route)",
      strictRouteDesc: "नेटवर्क ट्रैफ़िक को वर्चुअल नेटवर्क इंटरफ़ेस को बायपास करने से रोकें",
      mtuTitle: "MTU",
      mtuDesc: "वर्चुअल नेटवर्क इंटरफ़ेस के लिए अधिकतम ट्रांसमिशन यूनिट",
      mtuError: "1280 से 65535 के बीच एक MTU मान दर्ज करें"
    },
    updates: {
      title: "अपडेट्स",
      autoCheckTitle: "स्वचालित अपडेट जाँच",
      autoCheckDesc: "स्टार्टअप पर और समय-समय पर GitHub Releases पर नए संस्करणों की स्वचालित जाँच करें",
      autoDownloadTitle: "अपडेट स्वचालित रूप से डाउनलोड करें",
      autoDownloadDesc: "सत्यापित अपडेट पृष्ठभूमि में डाउनलोड करें और पुनरारंभ से पहले आपको सूचित करें",
      includePrereleaseTitle: "प्री-रिलीज़ शामिल करें",
      includePrereleaseDesc: "GitHub Pre-releases के रूप में प्रकाशित पूर्वावलोकन और अल्फा बिल्ड प्राप्त करें"
    },
    notify: {
      saveFailedTitle: "सेटिंग्स सहेजने में विफल",
      applyFailedTitle: "सेटिंग्स सहेजी गईं, लेकिन लागू करने में विफल",
      autostartFailedTitle: "स्टार्टअप सेटिंग अपडेट करने में विफल",
      systemProxyFailedTitle: "सिस्टम प्रॉक्सी टॉगल करने में विफल",
      updaterFailedTitle: "अपडेट सेटिंग्स सहेजने में विफल"
    }
  },
  endpoints: {
    title: "एंडपॉइंट्स",
    subtitle: "नेटिव sing-box Tailscale और WireGuard मेश एंडपॉइंट्स जो प्रॉक्सी रूटिंग के साथ बिना टकराव के काम करते हैं।",
    searchPlaceholder: "टैग, पीयर, होस्टनेम, कंट्रोल URL या नोट खोजें...",
    tabs: {
      ariaLabel: "प्रकार के अनुसार एंडपॉइंट्स फ़िल्टर करें",
      all: "सभी",
      tailscale: "Tailscale",
      wireguard: "WireGuard"
    },
    stats: {
      active: "सक्रिय एंडपॉइंट्स",
      tailscale: "Tailscale",
      wireguard: "WireGuard"
    },
    actions: {
      addTailscale: "Tailscale जोड़ें",
      addWireGuard: "WireGuard जोड़ें",
      importWgConf: ".conf आयात करें",
      refresh: "रीफ़्रेश करें",
      edit: "संपादित करें",
      delete: "हटाएँ",
      resetState: "लॉगिन रीसेट करें",
      openAuthUrl: "लॉगिन पृष्ठ खोलें",
      copyAuthUrl: "लिंक कॉपी करें",
      copied: "कॉपी किया गया",
      applying: "लागू हो रहा है...",
      saved: "लागू किया गया",
      generateKeypair: "कुंजी युग्म बनाएँ",
      addPeer: "पीयर जोड़ें",
      removePeer: "हटाएँ",
      openProfileEditor: "प्रोफ़ाइल में संपादित करें"
    },
    badges: {
      managed: "प्रबंधित",
      profile: "प्रोफ़ाइल से",
      overridden: "ओवरराइड किया गया",
      disabled: "अक्षम",
      userspace: "यूज़रस्पेस",
      systemInterface: "सिस्टम NIC",
      magicDns: "MagicDNS",
      acceptRoutes: "रूट स्वीकार करें",
      exitNode: "एग्ज़िट नोड",
      autoRoute: "ऑटो रूट",
      needsAuth: "लॉगिन आवश्यक",
      connected: "कनेक्टेड",
      error: "त्रुटि"
    },
    card: {
      controlUrl: "कंट्रोल सर्वर",
      hostname: "होस्टनेम",
      addresses: "स्थानीय पता",
      peers: "पीयर्स",
      peerCountOne: "1 पीयर",
      peerCountOther: "{{count}} पीयर्स",
      routeCidrs: "रूट किए गए CIDR",
      detour: "डिटूर",
      mtu: "MTU",
      authBannerTitle: "Tailscale प्रमाणीकरण आवश्यक है",
      authBannerHint: "इस डिवाइस को अपने tailnet से जोड़ने के लिए ब्राउज़र में प्राधिकरण URL खोलें।",
      overriddenHint: "समान टैग वाले प्रबंधित एंडपॉइंट द्वारा ओवरराइड किया गया।"
    },
    empty: {
      title: "कोई एंडपॉइंट कॉन्फ़िगर नहीं है",
      hint: "sing-box प्रॉक्सी नियमों के साथ अपने tailnet या निजी VPN से सहजता से जुड़ने के लिए Tailscale या WireGuard एंडपॉइंट जोड़ें।",
      noMatchTitle: "कोई मिलान करने वाला एंडपॉइंट नहीं",
      noMatchHint: "खोज क्वेरी साफ़ करने या प्रकार फ़िल्टर बदलने का प्रयास करें।"
    },
    tunGuide: {
      title: "मेश एंडपॉइंट्स तक पहुँचने के लिए TUN मोड सक्षम करें",
      desc: "सक्रिय यूज़रस्पेस एंडपॉइंट्स सिस्टम NIC बनाए बिना sing-box के भीतर चलते हैं। TUN मोड सक्षम करें ताकि स्थानीय ऐप्स बिना सिस्टम प्रॉक्सी के सीधे मेश CIDR और MagicDNS तक पहुँच सकें।",
      descWithSystemProxy: "सिस्टम प्रॉक्सी अधिकांश निजी/मेश IP को बायपास करता है और SSH, RDP या CLI टूल को कवर नहीं करता। अपने एंडपॉइंट्स तक पूर्ण पहुँच के लिए TUN मोड सक्षम करें।",
      enableAction: "TUN मोड सक्षम करें",
      enablingAction: "TUN सक्षम हो रहा है...",
      openSettings: "TUN सेटिंग्स",
      dismiss: "अभी के लिए हटाएँ"
    },
    form: {
      addTitle: "एंडपॉइंट जोड़ें",
      editTitle: "एंडपॉइंट संपादित करें",
      subtitle: "डिस्क पर आपकी प्रोफ़ाइल फ़ाइल को बदले बिना sing-box रनटाइम में शामिल किया जाता है।",
      typeLabel: "एंडपॉइंट प्रकार",
      tagLabel: "टैग",
      tagPlaceholder: "उदा. ts-home या wg-office",
      remarkLabel: "टिप्पणी (वैकल्पिक)",
      remarkPlaceholder: "उदा. होम लैब मेश",
      enabledLabel: "एंडपॉइंट सक्षम करें",
      detourLabel: "अपस्ट्रीम डिटूर (वैकल्पिक)",
      detourNone: "डायरेक्ट (कोई डिटूर नहीं)",
      detourCustom: "कस्टम टैग...",
      autoRouteLabel: "रूट नियम स्वतः जोड़ें",
      autoRouteDesc: "प्रोफ़ाइल नियमों को संपादित किए बिना मिलान करने वाले CIDR को स्वचालित रूप से इस एंडपॉइंट पर रूट करें।",
      routeCidrsLabel: "रूट CIDRs",
      routeCidrsPlaceholder: "100.64.0.0/10, fd7a:115c:a1e0::/48",
      routeCidrsTip: "इस एंडपॉइंट के माध्यम से रूट किए जाने वाले अल्पविराम से अलग IPv4/IPv6 CIDR ब्लॉक।",
      tunHint: "TUN मोड अभी बंद है: इस यूज़रस्पेस एंडपॉइंट को सहेजने के बाद, TUN मोड सक्षम करें ताकि स्थानीय ऐप्स सीधे मेश पतों और MagicDNS तक पहुँच सकें।",
      advancedTitle: "उन्नत विकल्प",
      tailscale: {
        sectionTitle: "Tailscale / Headscale कनेक्शन",
        controlUrlLabel: "कंट्रोल सर्वर URL",
        controlUrlPlaceholder: "https://controlplane.tailscale.com",
        controlUrlTip: "आधिकारिक Tailscale के लिए डिफ़ॉल्ट छोड़ें, या अपना स्व-होस्टेड Headscale URL दर्ज करें।",
        authKeyLabel: "ऑथ की (वैकल्पिक)",
        authKeyPlaceholder: "tskey-auth-...",
        authKeyTip: "वैकल्पिक। sing-box शुरू होने के बाद दिखाए गए लॉगिन लिंक से इंटरैक्टिव प्रमाणीकरण के लिए खाली छोड़ें।",
        hostnameLabel: "डिवाइस होस्टनेम (वैकल्पिक)",
        hostnamePlaceholder: "singland-desktop",
        magicDnsLabel: "MagicDNS सक्षम करें",
        magicDnsDesc: "एक Tailscale DNS सर्वर जोड़ें और उसके माध्यम से tailnet डोमेन प्रत्यय रूट करें।",
        magicDnsDomainsLabel: "MagicDNS डोमेन प्रत्यय",
        magicDnsDomainsPlaceholder: ".ts.net",
        acceptRoutesLabel: "सबनेट रूट स्वीकार करें",
        acceptRoutesDesc: "अपने tailnet पर अन्य नोड्स द्वारा विज्ञापित सबनेट रूट स्वीकार करें।",
        exitNodeLabel: "एग्ज़िट नोड (वैकल्पिक)",
        exitNodePlaceholder: "नोड नाम या Tailscale IP",
        exitNodeAllowLanLabel: "एग्ज़िट नोड के साथ LAN पहुँच की अनुमति दें",
        advertiseRoutesLabel: "सबनेट रूट विज्ञापित करें (वैकल्पिक)",
        advertiseRoutesPlaceholder: "192.168.1.0/24",
        advertiseExitNodeLabel: "एग्ज़िट नोड के रूप में विज्ञापित करें",
        ephemeralLabel: "अस्थायी नोड (Ephemeral)",
        ephemeralDesc: "ऑफ़लाइन होने पर इस डिवाइस को tailnet से स्वचालित रूप से हटा दें।",
        systemInterfaceLabel: "सिस्टम नेटवर्क इंटरफ़ेस का उपयोग करें",
        systemInterfaceDesc: "नेटिव OS इंटरफ़ेस बनाता है (प्रशासक विशेषाधिकार आवश्यक)। शून्य-टकराव यूज़रस्पेस मोड के लिए बंद रखें।",
        systemInterfaceNameLabel: "इंटरफ़ेस नाम (वैकल्पिक)",
        systemInterfaceMtuLabel: "इंटरफ़ेस MTU (0 = ऑटो)",
        acceptDefaultResolversLabel: "डिफ़ॉल्ट DNS रिज़ॉल्वर स्वीकार करें",
        udpTimeoutLabel: "UDP टाइमआउट (वैकल्पिक)"
      },
      wireguard: {
        sectionTitle: "स्थानीय इंटरफ़ेस",
        importConfTitle: "WireGuard .conf आयात करें",
        importConfHint: "इंटरफ़ेस और पीयर्स को स्वचालित रूप से भरने के लिए मानक wg-quick .conf पेस्ट करें या फ़ाइल से लोड करें।",
        importConfPlaceholder: "[Interface]\nPrivateKey = ...\nAddress = 10.0.0.2/32\n\n[Peer]\nPublicKey = ...\nEndpoint = 203.0.113.1:51820",
        importConfFile: ".conf फ़ाइल लोड करें",
        importConfApply: "पार्स करें और भरें",
        addressLabel: "स्थानीय इंटरफ़ेस पता",
        addressPlaceholder: "10.0.0.2/32, fd00::2/128",
        privateKeyLabel: "निजी कुंजी (Private Key)",
        privateKeyPlaceholder: "Base64 WireGuard निजी कुंजी",
        generatedPublicKeyLabel: "व्युत्पन्न सार्वजनिक कुंजी (पीयर के साथ साझा करें)",
        mtuLabel: "MTU",
        listenPortLabel: "लिसन पोर्ट (0 = ऑटो)",
        peersTitle: "पीयर्स",
        peerIndex: "पीयर #{{index}}",
        peerAddressLabel: "सर्वर पता",
        peerAddressPlaceholder: "203.0.113.1 या vpn.example.com",
        peerPortLabel: "पोर्ट",
        peerPublicKeyLabel: "सार्वजनिक कुंजी (Public Key)",
        peerPublicKeyPlaceholder: "Base64 पीयर सार्वजनिक कुंजी",
        peerPskLabel: "प्री-शेयर्ड कुंजी (वैकल्पिक)",
        peerAllowedIpsLabel: "अनुमत IPs",
        peerAllowedIpsPlaceholder: "0.0.0.0/0, ::/0",
        peerKeepaliveLabel: "पर्सिस्टेंट कीपअलाइव (सेकंड)",
        peerReservedLabel: "Reserved बाइट्स (वैकल्पिक, उदा. 1, 2, 3)",
        systemLabel: "सिस्टम नेटवर्क इंटरफ़ेस का उपयोग करें",
        systemDesc: "नेटिव OS WireGuard इंटरफ़ेस का उपयोग करें (प्रशासक विशेषाधिकार आवश्यक)। यूज़रस्पेस मोड के लिए बंद रखें।",
        interfaceNameLabel: "इंटरफ़ेस नाम (वैकल्पिक)",
        udpTimeoutLabel: "UDP टाइमआउट (वैकल्पिक)"
      },
      errors: {
        tagRequired: "कृपया बिना रिक्त स्थान के एक अद्वितीय एंडपॉइंट टैग दर्ज करें",
        tagDuplicate: "इस टैग वाला एंडपॉइंट पहले से मौजूद है",
        controlUrlInvalid: "एक मान्य http:// या https:// कंट्रोल सर्वर URL दर्ज करें",
        wgAddressRequired: "कम से कम एक मान्य स्थानीय IP/CIDR पता दर्ज करें",
        wgPrivateKeyRequired: "WireGuard निजी कुंजी आवश्यक है",
        wgPeerRequired: "कम से कम एक पीयर आवश्यक है",
        wgPeerInvalid: "प्रत्येक पीयर के लिए सर्वर पता, मान्य पोर्ट (1-65535) और सार्वजनिक कुंजी आवश्यक है",
        wgMtuInvalid: "MTU 1280 और 65535 के बीच होना चाहिए",
        wgReservedInvalid: "Reserved खाली होना चाहिए या अल्पविराम से अलग 3 बाइट्स (0-255) होने चाहिए"
      }
    },
    deleteModal: {
      title: "एंडपॉइंट हटाएँ",
      subtitle: "यह Singland सेटिंग्स से प्रबंधित एंडपॉइंट को हटा देता है।",
      confirmPrefix: "क्या आप वाकई एंडपॉइंट ",
      confirmSuffix: " को हटाना चाहते हैं?"
    },
    resetModal: {
      title: "Tailscale स्थिति रीसेट करें",
      subtitle: "कैश किए गए Tailscale नोड क्रेडेंशियल साफ़ करता है ताकि यह डिवाइस पुनः प्रमाणित हो सके या खाता बदल सके।",
      confirmPrefix: "क्या आप ",
      confirmSuffix: " के लिए सहेजी गई लॉगिन स्थिति रीसेट करना चाहते हैं?"
    },
    notify: {
      saveFailedTitle: "एंडपॉइंट्स सहेजने में विफल",
      keypairFailedTitle: "WireGuard कुंजी युग्म बनाने में विफल",
      importFailedTitle: "WireGuard कॉन्फ़िग पार्स करने में विफल",
      importSuccessTitle: "WireGuard कॉन्फ़िग आयात किया गया",
      importSuccessBody: "इंटरफ़ेस और पीयर फ़ील्ड भर दिए गए हैं।",
      resetStateSuccessTitle: "Tailscale स्थिति साफ़ की गई",
      resetStateSuccessBody: "अपनी ऑथ की या ब्राउज़र लॉगिन लिंक से पुनः प्रमाणित करें।",
      resetStateFailedTitle: "Tailscale स्थिति साफ़ करने में विफल"
    }
  },
  updater: {
    badgeTooltip: "अपडेट v{{version}} उपलब्ध है",
    lastChecked: "{{time}} को जाँचा गया",
    status: {
      upToDate: "अद्यतित है",
      ready: "इंस्टॉल के लिए तैयार",
      error: "जाँच विफल"
    },
    actions: {
      checkForUpdates: "अपडेट की जाँच करें",
      updateToVersion: "v{{version}} पर अपडेट करें",
      restartToVersion: "v{{version}} के लिए पुनरारंभ करें",
      downloadingProgress: "डाउनलोड हो रहा है {{percent}}%",
      downloadAndInstall: "डाउनलोड और इंस्टॉल करें",
      installAndRestart: "इंस्टॉल और पुनरारंभ करें",
      downloading: "डाउनलोड हो रहा है...",
      installing: "इंस्टॉल हो रहा है...",
      downloadOnGithub: "GitHub पर डाउनलोड करें",
      viewOnGithub: "GitHub पर देखें",
      skipVersion: "इस संस्करण को छोड़ें",
      later: "बाद में",
      retry: "पुनः प्रयास करें"
    },
    modal: {
      checkingTitle: "अपडेट की जाँच हो रही है",
      checkingDesc: "नवीनतम Singland संस्करण की जाँच के लिए GitHub Releases से संपर्क किया जा रहा है...",
      upToDateTitle: "आप अद्यतित हैं",
      upToDateDesc: "Singland v{{version}} उपलब्ध नवीनतम संस्करण है।",
      availableTitle: "अपडेट उपलब्ध है",
      downloadingTitle: "अपडेट डाउनलोड हो रहा है",
      downloadingDesc: "GitHub से अपडेट पैकेज डाउनलोड और सत्यापित किया जा रहा है...",
      readyTitle: "अपडेट तैयार है",
      readyDesc: "अपडेट सत्यापित और तैयार है। इंस्टॉलेशन पूरा करने के लिए Singland sing-box को रोककर पुनरारंभ करेगा।",
      installingTitle: "अपडेट इंस्टॉल हो रहा है",
      installingDesc: "sing-box को रोका जा रहा है और अपडेट लागू किया जा रहा है...",
      errorTitle: "अपडेट जाँच विफल रही",
      errorFallback: "GitHub से अपडेट की जाँच करने में असमर्थ। कृपया अपना नेटवर्क जाँचें और पुनः प्रयास करें।",
      manualDownloadHint: "इस रिलीज़ या पैकेज प्रारूप के लिए स्वचालित इन-ऐप इंस्टॉल उपलब्ध नहीं है। आप सीधे GitHub से इंस्टॉलर डाउनलोड कर सकते हैं।",
      releaseNotes: "रिलीज़ नोट्स",
      noReleaseNotes: "इस संस्करण के लिए कोई रिलीज़ नोट्स प्रदान नहीं किए गए थे।"
    },
    notify: {
      availableTitle: "Singland अपडेट उपलब्ध है",
      availableBody: "संस्करण v{{version}} GitHub पर उपलब्ध है।",
      readyTitle: "Singland अपडेट तैयार है",
      readyBody: "संस्करण v{{version}} डाउनलोड हो गया है। इंस्टॉल और पुनरारंभ करने के लिए Singland खोलें।"
    }
  },
  duration: {
    justNow: "एक मिनट से कम पहले",
    minuteOne: "1 मिनट पहले",
    minuteOther: "{{count}} मिनट पहले",
    hourOne: "1 घंटा पहले",
    hourOther: "{{count}} घंटे पहले",
    dayOne: "1 दिन पहले",
    dayOther: "{{count}} दिन पहले",
    monthOne: "1 महीना पहले",
    monthOther: "{{count}} महीने पहले",
    longAgo: "बहुत समय पहले"
  }
};
