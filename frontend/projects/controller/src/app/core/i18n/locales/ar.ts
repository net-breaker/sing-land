import { TranslationSchema } from "../i18n.types";

export const ar: TranslationSchema = {
  common: {
    confirm: "تأكيد",
    cancel: "إلغاء",
    close: "إغلاق",
    add: "إضافة",
    update: "تحديث",
    edit: "تعديل",
    delete: "حذف",
    export: "تصدير",
    clear: "مسح",
    loading: "جارٍ التحميل",
    error: "خطأ",
    unknown: "غير معروف",
    language: "اللغة"
  },
  nav: {
    ariaLabel: "التنقل الرئيسي",
    home: "نظرة عامة",
    profiles: "الملفات",
    nodes: "العُقد",
    rules: "القواعد",
    connections: "الاتصالات",
    logs: "السجلات",
    dns: "DNS",
    endpoints: "الشبكة",
    settings: "الإعدادات",
    singboxStart: "تشغيل sing-box",
    singboxStop: "إيقاف sing-box",
    singboxRestart: "إعادة تشغيل sing-box",
    singboxNoProfile: "اختر ملف تعريف أولاً",
    singboxStartFailed: "فشل تشغيل sing-box",
    singboxStopFailed: "فشل إيقاف sing-box",
    singboxRestartFailed: "فشل إعادة تشغيل sing-box"
  },
  window: {
    minimize: "تصغير",
    maximize: "تكبير",
    restore: "استعادة",
    close: "إغلاق"
  },
  home: {
    title: "نظرة عامة",
    status: {
      running: "قيد التشغيل",
      starting: "جارٍ التشغيل...",
      restarting: "جارٍ إعادة التشغيل...",
      stopping: "جارٍ الإيقاف...",
      stopped: "متوقف"
    },
    traffic: {
      title: "حركة البيانات المباشرة",
      ariaLabel: "مخطط سرعة التنزيل والرفع المباشرة",
      idle: "خامل",
      idleHint: "شغّل sing-box لمراقبة حركة البيانات المباشرة"
    },
    metrics: {
      downloadTotal: "إجمالي التنزيل",
      uploadTotal: "إجمالي الرفع",
      activeConnections: "الاتصالات النشطة",
      viewConnections: "عرض الاتصالات",
      memory: "استخدام الذاكرة",
      coreMemory: "نواة sing-box"
    },
    summary: {
      currentProfile: "الملف النشط",
      noProfile: "لم يتم اختيار ملف",
      manageProfiles: "إدارة",
      currentNode: "العقدة النشطة",
      directMode: "الوضع المباشر",
      switchNode: "العُقد"
    },
    settings: {
      title: "إعدادات الوكيل السريعة",
      moreSettings: "جميع إعدادات الوكيل",
      openSystemProxySettings: "إعدادات وكيل النظام والاستثناءات",
      openTunSettings: "إعدادات TUN المتقدمة",
      systemProxyShort: "توجيه حركة النظام عبر الوكيل المحلي",
      tunShort: "التقاط جميع حركة البيانات عبر واجهة افتراضية",
      portShort: "منفذ HTTP وSOCKS المحلي",
      allowLanShort: "السماح لأجهزة الشبكة المحلية بالاتصال"
    },
    devTools: {
      shellAriaLabel: "تنسيق أوامر الطرفية",
      copyProxyCmd: "نسخ أمر الطرفية",
      copied: "تم النسخ"
    },
    lanShare: {
      inlineLabel: "عنوان وكيل الشبكة المحلية",
      copy: "نسخ",
      openGuide: "QR والدليل",
      modalTitle: "دليل المشاركة على الشبكة المحلية",
      modalSubtitle: "وصّل الهواتف أو الأجهزة اللوحية أو منصات الألعاب على نفس الشبكة المحلية بـ Singland.",
      coreStoppedWarning: "نواة sing-box متوقفة حاليًا. شغّل النواة قبل الاتصال من الأجهزة الأخرى.",
      recommended: "أساسي",
      ipLabel: "الخادم / عنوان IP",
      portLabel: "المنفذ",
      formats: {
        http: "HTTP",
        socks5: "SOCKS5",
        hostPort: "IP:المنفذ"
      },
      stepsTitle: "خطوات الإعداد السريع",
      stepsIos: "الإعدادات → Wi-Fi → (i) → تكوين الوكيل → يدوي، ثم أدخل الخادم والمنفذ.",
      stepsAndroid: "Wi-Fi → تفاصيل الشبكة → تعديل → الوكيل → يدوي، ثم أدخل اسم المضيف والمنفذ.",
      stepsConsole: "إعدادات الشبكة → خادم الوكيل → تشغيل، ثم أدخل العنوان والمنفذ.",
      firewallHint: "إذا تعذر اتصال الأجهزة، فتأكد من أن جدار الحماية يسمح بالاتصالات الواردة على هذا المنفذ.",
      noAddressFound: "لم يتم العثور على عنوان IPv4 نشط للشبكة المحلية."
    },
    profiles: {
      title: "ملفات التعريف"
    },
    bookmarks: {
      ariaLabel: "إشارات أقسام الرئيسية"
    }
  },
  profiles: {
    title: "ملفات التعريف",
    actions: {
      add: "إضافة",
      importLocal: "استيراد ملف"
    },
    status: {
      importing: "جارٍ الاستيراد...",
      updating: "جارٍ التحديث..."
    },
    drop: {
      title: "أفلت ملفات الإعداد هنا",
      hint: "أفلت لاستيراد sing-box أو تحويل clash تلقائيًا"
    },
    empty: {
      title: "لا توجد ملفات تعريف بعد",
      hint: "أفلت ملفات إعداد sing-box أو clash هنا، أو أضف ملفًا محليًا أو اشتراكًا أدناه.",
      add: "إضافة ملف تعريف"
    },
    item: {
      active: "نشط",
      options: "خيارات ملف التعريف",
      clashBadge: "Clash",
      clashConvertedTooltip: "تم تحويله من Clash YAML",
      dragToReorder: "اسحب لإعادة الترتيب"
    },
    menu: {
      rename: "إعادة تسمية",
      openInEditor: "فتح في المحرر",
      delete: "حذف"
    },
    renameModal: {
      title: "إعادة تسمية ملف التعريف"
    },
    deleteModal: {
      title: "حذف ملف التعريف",
      subtitle: "سيؤدي هذا الإجراء إلى إزالة ملف التعريف والملف المخزن الخاص به.",
      confirmPrefix: "هل أنت متأكد من حذف ",
      confirmSuffix: "؟"
    },
    form: {
      name: "الاسم",
      namePlaceholder: "ملف التعريف الخاص بي",
      errorNameExists: "الاسم موجود بالفعل",
      errorNameRequired: "يرجى إدخال اسم ملف التعريف"
    },
    subscription: {
      badge: "بعيد",
      addAction: "استيراد رابط",
      addTitle: "استيراد اشتراك",
      editTitle: "إعدادات الاشتراك",
      deepLinkSubtitle: "تم الفتح من رابط المتصفح. راجع الرابط قبل الاستيراد.",
      importAction: "استيراد",
      importingStatus: "جارٍ تنزيل وتحويل الاشتراك...",
      urlLabel: "رابط الاشتراك",
      urlPlaceholder: "https://example.com/subscription",
      namePlaceholderOptional: "اختياري (يتم التعرف عليه تلقائيًا)",
      autoUpdateLabel: "تحديث تلقائي",
      autoUpdateHint: "تحديث هذا الاشتراك دوريًا في الخلفية",
      intervalLabel: "فترة التحديث",
      hoursUnit: "ساعات",
      updateNow: "تحديث الاشتراك",
      updateAll: "تحديث الكل",
      editSettings: "إعدادات الاشتراك",
      expireLabel: "ينتهي {{date}}",
      errorUrlRequired: "يرجى إدخال رابط الاشتراك",
      errorInvalidUrl: "يجب أن يبدأ الرابط بـ http:// أو https://",
      errorIntervalRange: "يجب أن تكون الفترة بين 1 و 720 ساعة",
      importSuccessTitle: "تم استيراد الاشتراك",
      updateSuccessTitle: "تم تحديث الاشتراك",
      updateFailedTitle: "فشل تحديث الاشتراك",
      updateAllSuccessTitle: "تم تحديث جميع الاشتراكات",
      updateAllSuccessBody: "تم تحديث {{count}} اشتراك(ات).",
      updateAllPartialTitle: "اكتمل تحديث الاشتراكات مع أخطاء",
      updateAllPartialBody: "نجح {{succeeded}}، فشل {{failed}}."
    },
    notify: {
      openEditorFailed: "فشل فتح المحرر",
      deleteFailed: "فشل حذف ملف التعريف",
      changeFailed: "فشل تبديل ملف التعريف",
      hotReloadFailed: "فشل إعادة التحميل الفوري لملف التعريف",
      addProfileFailed: "فشل إضافة ملف التعريف",
      clashConvertedTitle: "تم تحويل إعداد Clash",
      clashConvertedBody: "تم تحويل {{name}} إلى sing-box JSON.",
      clashConvertedWithWarnings: "تم تحويل {{name}} (تم تخطي {{count}} عناصر غير متوافقة).",
      privilegeRequiredTitle: "مطلوب صلاحيات المسؤول",
      privilegeRequiredBody:
        "يستخدم هذا الملف وضع TUN أو ميزات شبكة ذات صلاحيات مرتفعة. يرجى الموافقة على طلب إذن النظام لتفعيله."
    },
    error: {
      profileNotFound: "ملف التعريف غير موجود",
      fileNotFound: "الملف غير موجود"
    }
  },
  nodes: {
    title: "العُقد",
    searchPlaceholder: "البحث في العُقد...",
    selected: "محدد",
    countOne: "عقدة واحدة ({{count}})",
    countOther: "{{count}} عُقد",
    actions: {
      testAll: "اختبار الكل",
      test: "اختبار",
      testGroup: "اختبار زمن استجابة المجموعة",
      testNode: "اختبار زمن استجابة العقدة",
      hideTimeout: "إخفاء المتوقفة",
      hideTimeoutTooltip: "إخفاء العُقد التي انتهت مهلتها أثناء اختبار زمن الاستجابة",
      collapseAll: "طي الكل",
      expandAll: "توسيع الكل",
      refresh: "تحديث",
      retry: "إعادة المحاولة"
    },
    sort: {
      ariaLabel: "ترتيب العُقد",
      default: "افتراضي",
      latency: "زمن الاستجابة"
    },
    groupTabs: {
      ariaLabel: "إشارات مجموعات الوكيل"
    },
    mode: {
      ariaLabel: "وضع توجيه الوكيل",
      rule: "القواعد",
      global: "شامل",
      direct: "مباشر",
      directNotice: "الوضع المباشر نشط. تتجاوز جميع حركة البيانات عُقد الوكيل وتتصل مباشرة.",
      globalBadge: "شامل"
    },
    delay: {
      timeout: "انتهت المهلة"
    },
    empty: {
      stoppedTitle: "خدمة الوكيل غير قيد التشغيل",
      stoppedHint: "استورد واختر ملف تعريف من صفحة الملفات أولاً.",
      stoppedHintReady: "ملف التعريف جاهز. شغّل sing-box مباشرة لعرض العُقد والتبديل بينها.",
      goHome: "الانتقال إلى الرئيسية",
      goProfiles: "الانتقال إلى ملفات التعريف",
      connectingTitle: "جارٍ الاتصال بـ sing-box...",
      connectingHint: "جارٍ تحميل مجموعات الوكيل والعُقد المتاحة.",
      errorTitle: "تعذّر تحميل العُقد",
      errorHint: "تعذّر الوصول إلى وحدة تحكم Clash API في sing-box.",
      noGroupsTitle: "لا توجد مجموعات عُقد قابلة للاختيار",
      noGroupsHint: "ملف التعريف النشط لا يعرّف أي مجموعات selector أو urltest.",
      noSearchResultsTitle: "لا توجد عُقد مطابقة",
      noSearchResultsHint: "جرّب تعديل كلمة البحث أو مسحها."
    },
    notify: {
      selectFailed: "فشل تبديل العقدة",
      delayFailed: "فشل اختبار زمن الاستجابة",
      modeSwitchFailed: "فشل تبديل وضع الوكيل"
    }
  },
  rules: {
    title: "القواعد",
    searchPlaceholder: {
      active: "ابحث في الشرط أو النوع أو الهدف...",
      custom: "ابحث في قيمة القاعدة أو الهدف أو الملاحظة...",
      ruleSets: "ابحث في وسم مجموعة القواعد أو الرابط أو المسار..."
    },
    tabs: {
      ariaLabel: "عرض القواعد",
      active: "القواعد النشطة",
      custom: "قواعد مخصصة",
      ruleSets: "مجموعات القواعد"
    },
    stats: {
      activeRules: "القواعد النشطة",
      customRules: "قواعد مخصصة",
      ruleSets: "مجموعات القواعد",
      finalPrefix: "الافتراضي: {{target}}"
    },
    filter: {
      targetAriaLabel: "تصفية حسب الهدف",
      allTargets: "جميع الأهداف",
      ruleSetTypeAriaLabel: "تصفية حسب نوع مجموعة القواعد",
      allTypes: "جميع الأنواع"
    },
    actions: {
      add: "إضافة قاعدة",
      refresh: "تحديث",
      retry: "إعادة المحاولة",
      edit: "تعديل",
      delete: "حذف",
      moveUp: "تحريك لأعلى",
      moveDown: "تحريك لأسفل",
      dragToReorder: "اسحب لإعادة الترتيب",
      toggleEnable: "تفعيل أو تعطيل القاعدة",
      copy: "نسخ",
      copied: "تم النسخ",
      applying: "جارٍ التطبيق...",
      saved: "تم التطبيق"
    },
    types: {
      domain: "نطاق",
      domain_suffix: "لاحقة النطاق",
      domain_keyword: "كلمة مفتاحية للنطاق",
      domain_regex: "تعبير نمطي للنطاق",
      ip_cidr: "IP CIDR",
      source_ip_cidr: "IP CIDR للمصدر",
      port: "منفذ",
      process_name: "اسم العملية",
      process_path: "مسار العملية",
      rule_set: "مجموعة قواعد"
    },
    ruleAction: {
      route: "توجيه",
      reject: "رفض"
    },
    badges: {
      final: "FINAL",
      invert: "عكس",
      disabled: "معطّل",
      missingTarget: "الهدف غير موجود في ملف التعريف",
      builtinGeoip: "GeoIP مدمج",
      builtinGeosite: "Geosite مدمج",
      inlineRulesCount: "{{count}} قواعد",
      noCondition: "مطابقة الكل"
    },
    ruleSetTypes: {
      remote: "عن بُعد",
      local: "محلي",
      inline: "مضمّن"
    },
    form: {
      addTitle: "إضافة قاعدة مخصصة",
      editTitle: "تعديل قاعدة مخصصة",
      subtitle: "تُدرج قبل قواعد ملف التعريف عند التشغيل في وضع القواعد دون تعديل ملف التعريف الأصلي.",
      typeLabel: "نوع المطابقة",
      appTypeLabel: "تطبيق",
      processMatchByLabel: "المطابقة حسب",
      processMatchScopes: {
        process_name: "اسم العملية (موصى به)",
        process_path: "المسار الكامل"
      },
      processTips: {
        process_name: "يطابق حسب اسم الملف التنفيذي ويبقى صالحاً بعد تحديث التطبيقات. افصل بين القيم المتعددة بفاصلة.",
        process_path: "يطابق المسار الدقيق فقط؛ مفيد للتمييز بين عدة إصدارات أو بيئات تشغيل مثل node/python."
      },
      valueLabel: "قيمة المطابقة",
      valueTip: "افصل بين القيم المتعددة بفاصلة.",
      actionLabel: "الإجراء",
      outboundLabel: "المخرج المستهدف",
      outboundPlaceholder: "مثال: direct, Proxy",
      outboundCustomOption: "وسم مخصص...",
      invertLabel: "عكس المطابقة",
      invertDesc: "مطابقة حركة البيانات التي لا تستوفي هذا الشرط",
      enabledLabel: "تفعيل القاعدة",
      remarkLabel: "ملاحظة (اختياري)",
      remarkPlaceholder: "مثال: نطاقات العمل مباشرة",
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
        valueRequired: "يرجى إدخال قيمة مطابقة واحدة على الأقل",
        invalidPort: "يجب أن تكون المنافذ أعداداً صحيحة بين 1 و65535",
        invalidCidr: "أدخل عناوين IP أو CIDR صالحة (مثل 1.1.1.1 أو 10.0.0.0/8)",
        invalidRegex: "صيغة التعبير النمطي غير صالحة",
        outboundRequired: "يرجى اختيار أو إدخال مخرج مستهدف"
      }
    },
    appPicker: {
      tabsAriaLabel: "تصفية قائمة التطبيقات",
      tabs: {
        apps: "التطبيقات",
        recent: "الأخيرة",
        all: "الكل"
      },
      searchPlaceholder: "ابحث عن اسم التطبيق أو العملية أو المسار...",
      browse: "استعراض...",
      browseTooltip: "اختيار ملف تنفيذي محلي مباشرة",
      browseDialogTitle: "اختيار ملف التطبيق التنفيذي",
      browseFallback: "استعراض ملف محلي...",
      exeFilterName: "ملف تنفيذي",
      appFilterName: "تطبيق",
      loading: "جارٍ فحص التطبيقات قيد التشغيل...",
      emptySearch: "لم يتم العثور على تطبيقات مطابقة",
      emptyRecent: "لا توجد تطبيقات مستخدمة مؤخراً بعد",
      emptyList: "لم يتم اكتشاف عمليات قيد التشغيل",
      badges: {
        active: "نشط",
        running: "قيد التشغيل",
        hasRule: "له قاعدة",
        hasRuleTooltip: "قاعدة حالية → {{target}}"
      }
    },
    detail: {
      title: "تفاصيل القاعدة",
      order: "الأولوية",
      type: "نوع القاعدة",
      matcher: "المطابق",
      payload: "الشرط",
      action: "الإجراء",
      target: "الهدف",
      rawProxy: "هدف النواة"
    },
    empty: {
      stoppedTitle: "خدمة الوكيل غير قيد التشغيل",
      stoppedHint: "استورد واختر ملف تعريف من صفحة الملفات أولاً.",
      stoppedHintReady: "ملف التعريف جاهز. شغّل sing-box مباشرة لاستعراض قواعد التوجيه النشطة.",
      goHome: "الانتقال إلى الرئيسية",
      goProfiles: "الانتقال إلى ملفات التعريف",
      connectingTitle: "جارٍ الاتصال بـ sing-box...",
      connectingHint: "جارٍ تحميل قواعد التوجيه النشطة من sing-box.",
      errorTitle: "تعذّر تحميل القواعد النشطة",
      errorHint: "تعذّر الوصول إلى وحدة تحكم Clash API في sing-box.",
      noActiveTitle: "لا توجد قواعد توجيه نشطة",
      noActiveHint: "ملف التعريف النشط لا يعرّف أي قواعد توجيه.",
      noCustomTitle: "لا توجد قواعد مخصصة بعد",
      noCustomHint: "أضف قواعد مخصصة لتجاوز التوجيه لنطاقات أو عناوين IP أو منافذ أو عمليات محددة دون تعديل ملف التعريف.",
      noRuleSetsTitle: "لا توجد مجموعات قواعد مهيأة",
      noRuleSetsHint: "ملف التعريف النشط لا يعرّف أي إدخالات تحت route.rule_set.",
      noProfileTitle: "لم يتم اختيار ملف تعريف نشط",
      noProfileHint: "اختر ملف تعريف من صفحة ملفات التعريف لعرض مجموعات القواعد المهيأة فيه.",
      noSearchResultsTitle: "لا توجد نتائج مطابقة",
      noSearchResultsHint: "جرّب تعديل عامل التصفية أو مسح كلمة البحث."
    },
    deleteModal: {
      title: "حذف قاعدة مخصصة",
      subtitle: "سيؤدي حذف هذه القاعدة إلى إعادة تحميل قواعد التوجيه النشطة فوراً.",
      confirmPrefix: "هل أنت متأكد من حذف القاعدة ",
      confirmSuffix: "؟"
    },
    notify: {
      saveFailed: "فشل حفظ القواعد المخصصة",
      applyFailed: "تم حفظ القواعد المخصصة، لكن فشل إعادة التحميل"
    }
  },
  connections: {
    title: "الاتصالات",
    searchPlaceholder: "ابحث عن المضيف أو IP أو القاعدة أو السلسلة أو العملية...",
    tabs: {
      ariaLabel: "تصفية حالة الاتصال",
      active: "نشطة",
      closed: "مغلقة",
      all: "الكل"
    },
    views: {
      ariaLabel: "وضع عرض الاتصالات",
      list: "قائمة",
      app: "حسب التطبيق",
      domain: "حسب النطاق"
    },
    filters: {
      button: "تصفية",
      ariaLabel: "تصفية الاتصالات",
      status: "الحالة",
      network: "البروتوكول",
      reset: "إعادة تعيين الفلاتر"
    },
    network: {
      ariaLabel: "تصفية بروتوكول الشبكة",
      all: "الكل",
      allOption: "كل البروتوكولات",
      tcp: "TCP",
      udp: "UDP"
    },
    sort: {
      ariaLabel: "ترتيب الاتصالات",
      latest: "الأحدث",
      download: "التنزيل",
      upload: "الرفع",
      speed: "السرعة",
      host: "المضيف"
    },
    groupSort: {
      total: "إجمالي البيانات",
      speed: "السرعة الحالية",
      download: "التنزيل",
      upload: "الرفع",
      count: "عدد الاتصالات",
      name: "الاسم"
    },
    groups: {
      unknownApp: "عملية غير معروفة",
      unknownDomain: "مضيف غير معروف",
      countOne: "اتصال واحد",
      countOther: "{{count}} اتصالات",
      subdomainsCount: "{{count}} نطاقات فرعية",
      closeGroup: "إغلاق جميع الاتصالات النشطة في هذه المجموعة"
    },
    quickRule: {
      menuTooltip: "قاعدة توجيه سريعة",
      sectionTitle: "قاعدة توجيه سريعة",
      proxyTarget: "الوكيل",
      targetDomain: "النطاق",
      targetIp: "عنوان IP",
      targetProcess: "العملية",
      scopeDomainSuffix: "لاحقة النطاق",
      scopeExactDomain: "مطابقة تامة",
      scopeRootDomain: "النطاق الجذري",
      scopeProcessName: "الاسم",
      scopeProcessPath: "المسار الكامل",
      direct: "اتصال مباشر",
      proxy: "عبر الوكيل",
      reject: "حظر",
      directShort: "مباشر",
      proxyShort: "وكيل",
      rejectShort: "حظر",
      setProxyWithTarget: "التوجيه عبر {{outbound}}",
      noProxyOutbound: "لا يوجد مخرج وكيل متاح في الملف الشخصي النشط",
      addedFeedback: "تمت إضافة القاعدة وإعادة التحميل: {{value}} → {{target}}",
      updatedFeedback: "تم تحديث القاعدة وإعادة التحميل: {{value}} → {{target}}",
      viewRules: "عرض القواعد",
      nonRuleModeHint: "الوضع الحالي ليس وضع القواعد. تسري القواعد المخصصة فقط في وضع القواعد.",
      nonRuleModeShort: "لوضع القواعد فقط"
    },
    stats: {
      active: "نشطة",
      upload: "الرفع",
      download: "التنزيل",
      paused: "متوقف مؤقتاً"
    },
    actions: {
      pause: "إيقاف مؤقت",
      resume: "استئناف",
      closeAll: "إغلاق الكل",
      closeOne: "إغلاق الاتصال",
      clearClosed: "مسح",
      refresh: "تحديث",
      retry: "إعادة المحاولة",
      copy: "نسخ",
      copied: "تم النسخ"
    },
    status: {
      active: "نشط",
      closed: "مغلق"
    },
    detail: {
      title: "تفاصيل الاتصال",
      id: "المعرّف",
      status: "الحالة",
      host: "المضيف",
      destination: "الوجهة",
      source: "المصدر",
      network: "الشبكة",
      inboundType: "المدخل",
      dnsMode: "وضع DNS",
      process: "العملية",
      rule: "القاعدة",
      chain: "سلسلة الوكيل",
      upload: "الرفع",
      download: "التنزيل",
      startTime: "وقت البدء",
      duration: "المدة"
    },
    closeAllModal: {
      title: "إغلاق جميع الاتصالات",
      subtitle: "سيتم قطع التنزيلات النشطة وجلسات SSH والمكالمات الموجهة عبر sing-box.",
      body: "هل تريد إغلاق جميع الاتصالات النشطة ({{count}}) الآن؟"
    },
    empty: {
      stoppedTitle: "خدمة الوكيل غير قيد التشغيل",
      stoppedHint: "استورد واختر ملف تعريف من صفحة الملفات أولاً.",
      stoppedHintReady: "ملف التعريف جاهز. شغّل sing-box مباشرة لمراقبة الاتصالات المباشرة.",
      goHome: "الانتقال إلى الرئيسية",
      goProfiles: "الانتقال إلى ملفات التعريف",
      connectingTitle: "جارٍ الاتصال بـ sing-box...",
      connectingHint: "جارٍ تحميل اتصالات الشبكة المباشرة.",
      errorTitle: "تعذّر تحميل الاتصالات",
      errorHint: "تعذّر الوصول إلى وحدة تحكم Clash API في sing-box.",
      noActiveTitle: "لا توجد اتصالات نشطة",
      noActiveHint: "ستظهر حركة البيانات المباشرة الموجّهة عبر sing-box هنا تلقائياً.",
      noClosedTitle: "لا توجد اتصالات مغلقة",
      noClosedHint: "تُسجَّل هنا الاتصالات التي تنتهي أثناء فتح هذه الصفحة.",
      noAllTitle: "لا توجد اتصالات مسجلة",
      noAllHint: "ستظهر هنا الاتصالات النشطة والمغلقة حديثاً عبر sing-box.",
      noSearchResultsTitle: "لا توجد اتصالات مطابقة",
      noSearchResultsHint: "جرّب تعديل عامل التصفية أو مسح كلمة البحث."
    },
    notify: {
      closeFailed: "فشل إغلاق الاتصال",
      closeAllFailed: "فشل إغلاق جميع الاتصالات"
    }
  },
  logs: {
    title: "السجلات",
    searchPlaceholder: "ابحث في السجلات بكلمة مفتاحية أو نطاق أو خطأ...",
    entryCountOne: "سجل واحد ({{count}})",
    entryCountOther: "{{count}} سجلات",
    filterAriaLabel: "تصفية مستوى السجل",
    levelAll: "الكل",
    levelAllOption: "كل المستويات",
    paused: "متوقف مؤقتاً",
    actions: {
      pause: "إيقاف مؤقت",
      resume: "استئناف",
      copy: "نسخ السطر",
      copied: "تم النسخ"
    },
    emptyTitle: "لا توجد سجلات بعد",
    emptySearchTitle: "لا توجد سجلات مطابقة",
    emptyFilteredTitle: "لا توجد سجلات بمستوى {{level}}",
    emptyHint: "شغّل أو بدّل ملف تعريف لعرض سجلات التشغيل المباشرة هنا.",
    emptyFilteredHint: "جرّب تعديل كلمة البحث أو مستوى التصفية.",
    exportDialogTitle: "تصدير السجلات",
    exportFilterName: "ملف سجل",
    notify: {
      exportSuccessTitle: "تم تصدير السجلات بنجاح",
      exportSuccessBody: "تم حفظ السجلات في {{path}}",
      exportFailed: "فشل تصدير السجلات"
    }
  },
  settings: {
    title: "الإعدادات",
    appDescription:
      "واجهة سطح مكتب خفيفة لـ sing-box مصممة لجعل تبديل ملفات التعريف وتحريرها ومراقبة السجلات سريعة وسهلة.",
    actions: {
      resetDefaults: "استعادة الافتراضيات",
      applying: "جارٍ التطبيق...",
      saved: "تم التطبيق"
    },
    general: {
      title: "عام",
      themeTitle: "المظهر",
      themeDesc: "اختر الوضع الفاتح أو الداكن أو اتبع مظهر النظام",
      themeAriaLabel: "سمة المظهر",
      themes: {
        system: "النظام",
        light: "فاتح",
        dark: "داكن"
      },
      languageTitle: "اللغة",
      languageDesc: "اختر لغة العرض لواجهة Singland",
      followSystem: "اتباع النظام ({{language}})",
      autostartTitle: "التشغيل عند بدء النظام",
      autostartDesc: "تشغيل Singland تلقائياً في الخلفية عند تسجيل الدخول",
      trayStyleTitle: "قائمة النقر باليمين في شريط النظام",
      trayStyleDesc: "عرض اللوحة السريعة التفاعلية أو استخدام قائمة النظام التقليدية",
      trayStyleAriaLabel: "نمط قائمة شريط النظام",
      trayStyles: {
        panel: "لوحة سريعة",
        native: "قائمة النظام"
      },
      trayHoverCardTitle: "بطاقة التمرير في شريط النظام",
      trayHoverCardDesc: "عرض بطاقة مدمجة للحالة وحركة البيانات المباشرة عند التمرير فوق أيقونة شريط النظام",
      cliTitle: "أداة سطر الأوامر",
      cliDesc: "تثبيت singland-ctl في PATH للتكامل مع Raycast وAlfred وWaybar وSketchyBar والسكربتات",
      cliInstalled: "مثبّت",
      cliNotInstalled: "غير مثبّت",
      cliNeedsUpdate: "يحتاج تحديثًا",
      cliInstall: "تثبيت CLI",
      cliUpdate: "تحديث الرابط",
      cliUninstall: "إزالة",
      cliInstalling: "جارٍ التثبيت...",
      cliRemoving: "جارٍ الإزالة...",
      cliBinaryMissing: "لم يتم العثور على ملف singland-ctl في هذا البناء"
    },
    proxy: {
      title: "الوكيل",
      modeTitle: "وضع الوكيل",
      modeDesc: "اختر كيفية توجيه حركة البيانات: حسب قواعد الملف، عبر وكيل شامل، أو مباشرة",
      modeAriaLabel: "وضع توجيه الوكيل",
      modes: {
        rule: "القواعد",
        global: "شامل",
        direct: "مباشر"
      },
      portTitle: "منفذ الوكيل المحلي",
      portDesc: "المنفذ المستخدم لاتصالات الوكيل المحلية HTTP وSOCKS",
      portError: "أدخل رقم منفذ بين 1 و65535",
      allowLanTitle: "السماح للشبكة المحلية (LAN)",
      allowLanDesc: "السماح للأجهزة الأخرى على شبكتك المحلية بالاتصال عبر منفذ الوكيل",
      systemProxyTitle: "وكيل النظام",
      systemProxyDesc: "تهيئة وكيل النظام تلقائياً وتجاوز العناوين المحلية وعناوين LAN"
    },
    systemProxy: {
      title: "وكيل النظام",
      enabledTitle: "تفعيل وكيل النظام",
      bypassTitle: "قائمة التجاوز المخصصة",
      bypassDesc: "أضف نطاقات أو عناوين IP إضافية لتجاوز وكيل النظام. يتم تجاوز الشبكات المحلية والخاصة تلقائيًا.",
      viewBuiltin: "عرض القواعد المدمجة",
      hideBuiltin: "إخفاء القواعد المدمجة",
      builtinLabel: "يتم تجاوزها تلقائيًا دائمًا:",
      bypassPlaceholder: "*.corp.internal\ngitlab.example.com\n100.64.*",
      bypassHint: "أدخل نطاقًا أو عنوان IP واحدًا في كل سطر (يُقبل أيضًا الفاصلة أو الفاصلة المنقوطة). يُطبّق فورًا دون إعادة تشغيل sing-box."
    },
    shortcuts: {
      title: "الاختصارات العامة",
      recording: "اضغط المفاتيح...",
      notSet: "غير محدد",
      actions: {
        toggleSystemProxy: "تبديل وكيل النظام",
        toggleTun: "تبديل وضع TUN",
        toggleMode: "التبديل بين القواعد والشامل",
        toggleCore: "تشغيل / إيقاف النواة"
      },
      descriptions: {
        toggleSystemProxy: "تمكين وكيل النظام أو تعطيله سريعًا من أي مكان.",
        toggleTun: "تمكين وضع واجهة TUN الافتراضية أو تعطيله سريعًا.",
        toggleMode: "التبديل السريع بين وضع القواعد والوضع الشامل.",
        toggleCore: "تشغيل نواة sing-box أو إيقافها."
      }
    },
    tun: {
      title: "وضع TUN",
      enabledTitle: "تفعيل وضع TUN",
      enabledDesc: "توجيه جميع حركة شبكة النظام عبر واجهة شبكة افتراضية",
      stackTitle: "حزمة الشبكة",
      stackDesc: "وضع معالجة الحزم لواجهة الشبكة الافتراضية",
      stackAriaLabel: "حزمة شبكة TUN",
      stacks: {
        mixed: "Mixed",
        system: "System",
        gvisor: "gVisor"
      },
      strictRouteTitle: "توجيه صارم",
      strictRouteDesc: "منع حركة الشبكة من تجاوز واجهة الشبكة الافتراضية",
      mtuTitle: "MTU",
      mtuDesc: "أقصى وحدة إرسال لواجهة الشبكة الافتراضية",
      mtuError: "أدخل قيمة MTU بين 1280 و65535"
    },
    dns: {
      title: "DNS وذاكرة التخزين المؤقت",
      status: {
        strategy: "استراتيجية DNS",
        fakeip: "FakeIP",
        cacheDb: "cache.db",
        enabled: "مفعّل",
        disabled: "معطّل",
        cacheEmpty: "فارغ",
        overridden: "تم التجاوز",
        noProfile: "اختر ملف تعريف من الرئيسية لعرض حالة DNS وFakeIP الفعالة."
      },
      strategies: {
        ipv4_only: "IPv4 فقط",
        prefer_ipv4: "تفضيل IPv4",
        prefer_ipv6: "تفضيل IPv6",
        ipv6_only: "IPv6 فقط",
        default: "افتراضي الملف"
      },
      roles: {
        remote: "بعيد",
        direct: "مباشر",
        fakeip: "FakeIP",
        bootstrap: "تمهيدي",
        special: "خاص",
        other: "DNS"
      },
      fakeipTunHint:
        "FakeIP مفعّل بينما وضع TUN متوقف. يُوصى بتفعيل وضع TUN لتعمل تطبيقات النظام مع FakeIP بسلاسة.",
      disableIpv6Title: "تعطيل تحليل IPv6",
      disableIpv6Desc:
        "فرض استعلامات IPv4 فقط (ipv4_only) أثناء التشغيل دون تعديل ملف التعريف الأصلي",
      fakeipModeTitle: "وضع FakeIP",
      fakeipModeDesc:
        "تجاوز سلوك FakeIP أثناء التشغيل: اتباع الملف أو التفعيل الإجباري أو التعطيل الإجباري",
      fakeipModeAriaLabel: "وضع تشغيل FakeIP",
      fakeipModes: {
        profile: "حسب الملف",
        enabled: "تفعيل",
        disabled: "تعطيل"
      },
      disableCacheTitle: "تعطيل ذاكرة DNS المؤقتة",
      disableCacheDesc:
        "تجاوز ذاكرة DNS المؤقتة داخل sing-box لاستكشاف أخطاء التسمم أو السجلات القديمة",
      customUpstreamTitle: "خادم DoH / DoT مخصص",
      customUpstreamDesc:
        "تجاوز خوادم DNS الصاعدة أثناء التشغيل دون تعديل الملف الأصلي على القرص",
      remoteServerLabel: "خادم DNS البعيد / عبر الوكيل",
      directServerLabel: "خادم DNS المباشر / المحلي (اختياري)",
      directServerPlaceholder: "اتركه فارغاً للاحتفاظ بـ DNS المباشر للملف (مثل https://dns.alidns.com/dns-query)",
      invalidUrlError:
        "أدخل رابط DNS صالحاً يبدأ بـ https:// أو tls:// أو quic:// أو h3:// أو udp:// أو tcp://",
      upstreamRequiredError: "أدخل رابط خادم DNS بعيد أو مباشر واحد على الأقل",
      upstreamHint:
        "يدعم DoH (https://) وDoH3 (h3://) وDoT (tls://) وDoQ (quic://) وUDP وTCP. يتم تزويد الخوادم المعتمدة على النطاقات بمحلل تمهيدي تلقائياً.",
      cacheActionsTitle: "صيانة FakeIP وcache.db",
      cacheActionsDesc:
        "مسح تعيينات FakeIP من الذاكرة فوراً أو حذف cache.db لإصلاح تلوث DNS أو تعارض الذاكرة المؤقتة",
      actions: {
        refresh: "تحديث",
        flushFakeip: "مسح FakeIP",
        clearCache: "مسح cache.db",
        clearCacheWithSize: "مسح cache.db ({{size}})"
      },
      feedback: {
        fakeipFlushed: "تم مسح ذاكرة FakeIP",
        cacheCleared: "تم مسح cache.db",
        cacheClearedRestarted: "تم مسح cache.db وإعادة تشغيل النواة"
      },
      clearModal: {
        title: "مسح ملف sing-box cache.db",
        subtitle: "يعيد ضبط تعيينات FakeIP المحفوظة واختيارات العُقد ومجموعات القواعد المخزنة.",
        body: "سيحذف هذا الإجراء ملف cache.db من دليل التشغيل المحلي ودليل الخدمة المميّزة. إذا كان sing-box قيد التشغيل حالياً فسيتم إيقافه وإعادة تشغيله تلقائياً.",
        confirm: "مسح الذاكرة المؤقتة"
      },
      notify: {
        flushFakeipFailedTitle: "فشل مسح ذاكرة FakeIP",
        clearCacheFailedTitle: "فشل مسح cache.db"
      }
    },
    proxySection: {
      title: "الوكيل ووكيل النظام"
    },
    tools: {
      title: "الاختصارات والأدوات"
    },
    about: {
      title: "التحديثات وحول التطبيق",
      coreVersion: "sing-box v{{version}}"
    },
    resetModal: {
      proxyTitle: "إعادة ضبط إعدادات الوكيل",
      proxySubtitle: "يعيد ضبط وضع الوكيل والمنفذ ومشاركة LAN ووكيل النظام وقائمة التجاوز.",
      proxyBody: "لن تتأثر إعدادات TUN والمظهر والاختصارات والتحديثات. هل تريد المتابعة؟",
      tunTitle: "إعادة ضبط وضع TUN",
      tunSubtitle: "يعيد ضبط مفتاح TUN ومكدس الشبكة والتوجيه الصارم وMTU.",
      tunBody: "لن تتأثر إعدادات المنفذ ووكيل النظام وبقية الإعدادات. هل تريد المتابعة؟"
    },
    updates: {
      title: "التحديثات",
      autoCheckTitle: "التحقق التلقائي من التحديثات",
      autoCheckDesc: "التحقق تلقائياً من الإصدارات الجديدة على GitHub Releases عند البدء وبشكل دوري",
      autoDownloadTitle: "تنزيل التحديثات تلقائياً",
      autoDownloadDesc: "تنزيل التحديثات الموثّقة في الخلفية وإشعارك قبل إعادة التشغيل",
      includePrereleaseTitle: "تضمين الإصدارات التجريبية",
      includePrereleaseDesc: "استلام الإصدارات التمهيدية والتجريبية المنشورة ضمن GitHub Pre-releases"
    },
    bookmarks: {
      ariaLabel: "إشارات أقسام الإعدادات"
    },
    notify: {
      saveFailedTitle: "فشل حفظ الإعدادات",
      applyFailedTitle: "تم حفظ الإعدادات، لكن فشل تطبيقها",
      autostartFailedTitle: "فشل تحديث إعداد بدء التشغيل",
      systemProxyFailedTitle: "فشل تبديل وكيل النظام",
      updaterFailedTitle: "فشل حفظ إعدادات التحديث"
    }
  },
  endpoints: {
    title: "الشبكة الداخلية",
    subtitle: "نقاط نهاية Tailscale وWireGuard مدمجة في sing-box تعمل بانسجام تام مع توجيه الوكيل.",
    searchPlaceholder: "ابحث بالوسم أو النظير أو اسم المضيف أو رابط التحكم أو الملاحظة...",
    tabs: {
      ariaLabel: "تصفية نقاط النهاية حسب النوع",
      all: "الكل",
      tailscale: "Tailscale",
      wireguard: "WireGuard"
    },
    stats: {
      active: "نقاط النهاية النشطة",
      tailscale: "Tailscale",
      wireguard: "WireGuard"
    },
    actions: {
      addTailscale: "إضافة Tailscale",
      more: "المزيد من الإجراءات",
      addWireGuard: "إضافة WireGuard",
      importWgConf: "استيراد .conf",
      exportWg: "تصدير",
      diagnose: "تشخيص",
      refresh: "تحديث",
      edit: "تعديل",
      delete: "حذف",
      resetState: "إعادة تعيين الدخول",
      openAuthUrl: "فتح صفحة تسجيل الدخول",
      copyAuthUrl: "نسخ الرابط",
      copied: "تم النسخ",
      applying: "جارٍ التطبيق...",
      saved: "تم التطبيق",
      generateKeypair: "توليد زوج مفاتيح",
      addPeer: "إضافة نظير",
      removePeer: "إزالة",
      openProfileEditor: "تعديل في ملف التعريف"
    },
    badges: {
      profile: "من الملف",
      overridden: "تم تجاوزه",
      systemInterface: "واجهة النظام",
      needsAuth: "يتطلب تسجيل الدخول",
      connected: "متصل",
      error: "خطأ"
    },
    card: {
      controlUrl: "خادم التحكم",
      hostname: "اسم المضيف",
      exitNode: "عقدة خروج",
      addresses: "العنوان المحلي",
      peers: "النظراء",
      peerCountOne: "نظير واحد",
      peerCountOther: "{{count}} نظراء",
      routeCidrs: "نطاقات CIDR الموجّهة",
      detour: "تحويل المسار",
      mtu: "MTU",
      authBannerTitle: "مطلوب مصادقة Tailscale",
      authBannerHint: "افتح رابط التفويض في المتصفح لربط هذا الجهاز بشبكة tailnet الخاصة بك.",
      overriddenHint: "تم تجاوزه بواسطة نقطة نهاية مُدارة تحمل نفس الوسم."
    },
    empty: {
      title: "لا توجد نقاط نهاية مهيأة",
      hint: "أضف نقطة نهاية Tailscale أو WireGuard للاتصال بشبكة tailnet أو VPN الخاصة بك جنباً إلى جنب مع قواعد وكيل sing-box.",
      noMatchTitle: "لا توجد نقاط نهاية مطابقة",
      noMatchHint: "جرّب مسح عبارة البحث أو تبديل تصفية النوع."
    },
    tunGuide: {
      title: "فعّل وضع TUN للوصول إلى نقاط النهاية",
      desc: "تعمل نقاط النهاية النشطة في مساحة المستخدم داخل sing-box دون إنشاء بطاقة شبكة للنظام. فعّل وضع TUN لتتمكن التطبيقات المحلية من الوصول مباشرة إلى نطاقات الشبكة وMagicDNS دون وكيل النظام.",
      descWithSystemProxy: "يتجاوز وكيل النظام معظم عناوين IP الخاصة ولا يغطي SSH أو RDP أو أدوات سطر الأوامر. فعّل وضع TUN للحصول على وصول كامل إلى نقاط النهاية.",
      enableAction: "تفعيل وضع TUN",
      enablingAction: "جارٍ تفعيل TUN...",
      openSettings: "إعدادات TUN",
      dismiss: "تجاهل الآن"
    },
    form: {
      addTitle: "إضافة نقطة نهاية",
      editTitle: "تعديل نقطة نهاية",
      subtitle: "تُدرج في بيئة تشغيل sing-box دون تعديل ملف التعريف المخزن على القرص.",
      typeLabel: "نوع نقطة النهاية",
      tagLabel: "وسم نقطة النهاية (Tag)",
      tagPlaceholder: "مثال: ts-home أو wg-office",
      tagTip: "معرّف sing-box مُولَّد تلقائياً لقواعد التوجيه أو تجاوز نقطة نهاية بنفس الوسم. لا حاجة لتغييره عادةً.",
      remarkLabel: "الاسم (اختياري)",
      remarkPlaceholder: "مثال: شبكة المنزل أو VPN المكتب",
      enabledLabel: "تفعيل نقطة النهاية",
      detourLabel: "تحويل المسار الصاعد (اختياري)",
      detourNone: "مباشر (دون تحويل)",
      detourCustom: "وسم مخصص...",
      autoRouteLabel: "إدراج قواعد التوجيه تلقائياً",
      autoRouteDesc: "توجيه نطاقات CIDR المطابقة تلقائياً إلى نقطة النهاية هذه دون تعديل قواعد ملف التعريف.",
      routeCidrsLabel: "نطاقات CIDR للتوجيه",
      routeCidrsPlaceholder: "100.64.0.0/10, fd7a:115c:a1e0::/48",
      routeCidrsTip: "كتل IPv4/IPv6 CIDR مفصولة بفاصلة يتم توجيهها عبر نقطة النهاية هذه.",
      tunHint: "وضع TUN متوقف حالياً: بعد حفظ نقطة النهاية في مساحة المستخدم، فعّل وضع TUN لتتمكن التطبيقات المحلية من الوصول مباشرة إلى عناوين الشبكة وMagicDNS.",
      advancedTitle: "خيارات متقدمة",
      tailscale: {
        sectionTitle: "اتصال Tailscale / Headscale",
        controlUrlLabel: "رابط خادم التحكم",
        controlUrlPlaceholder: "https://controlplane.tailscale.com",
        controlUrlTip: "اترك الافتراضي لـ Tailscale الرسمي، أو أدخل رابط خادم Headscale الخاص بك.",
        authKeyLabel: "مفتاح المصادقة (اختياري)",
        authKeyPlaceholder: "tskey-auth-...",
        authKeyTip: "اختياري. اتركه فارغاً للمصادقة التفاعلية عبر رابط تسجيل الدخول الذي يظهر بعد تشغيل sing-box.",
        hostnameLabel: "اسم مضيف الجهاز (اختياري)",
        hostnamePlaceholder: "singland-desktop",
        magicDnsLabel: "تفعيل MagicDNS",
        magicDnsDesc: "إدراج خادم Tailscale DNS وتوجيه لواحق نطاقات tailnet عبره.",
        magicDnsDomainsLabel: "لواحق نطاقات MagicDNS",
        magicDnsDomainsPlaceholder: ".ts.net",
        acceptRoutesLabel: "قبول مسارات الشبكة الفرعية",
        acceptRoutesDesc: "قبول مسارات الشبكات الفرعية المعلَنة من عُقد أخرى في tailnet.",
        exitNodeLabel: "عقدة الخروج (اختياري)",
        exitNodePlaceholder: "اسم العقدة أو عنوان Tailscale IP",
        exitNodeAllowLanLabel: "السماح بالوصول إلى LAN مع عقدة الخروج",
        advertiseRoutesLabel: "الإعلان عن مسارات الشبكة الفرعية (اختياري)",
        advertiseRoutesPlaceholder: "192.168.1.0/24",
        advertiseExitNodeLabel: "الإعلان كعقدة خروج",
        ephemeralLabel: "عقدة مؤقتة",
        ephemeralDesc: "إزالة هذا الجهاز تلقائياً من tailnet عند انقطاع الاتصال.",
        systemInterfaceLabel: "استخدام واجهة شبكة النظام",
        systemInterfaceDesc: "تُنشئ واجهة نظام أصلية (تتطلب صلاحيات المسؤول). اتركها معطّلة لوضع مساحة المستخدم الخالي من التعارض.",
        systemInterfaceNameLabel: "اسم الواجهة (اختياري)",
        systemInterfaceMtuLabel: "MTU للواجهة (0 = تلقائي)",
        acceptDefaultResolversLabel: "قبول محلّلات DNS الافتراضية",
        udpTimeoutLabel: "مهلة UDP (اختياري)"
      },
      wireguard: {
        sectionTitle: "الواجهة المحلية",
        addressLabel: "عنوان/عناوين الواجهة المحلية",
        addressPlaceholder: "10.0.0.2/32, fd00::2/128",
        privateKeyLabel: "المفتاح الخاص",
        privateKeyPlaceholder: "مفتاح WireGuard الخاص بتنسيق Base64",
        generatedPublicKeyLabel: "المفتاح العام المشتق (للمشاركة مع النظير)",
        mtuLabel: "MTU",
        listenPortLabel: "منفذ الاستماع (0 = تلقائي)",
        peersTitle: "النظراء",
        peerIndex: "نظير #{{index}}",
        peerAddressLabel: "عنوان الخادم",
        peerAddressPlaceholder: "203.0.113.1 أو vpn.example.com",
        peerPortLabel: "المنفذ",
        peerPublicKeyLabel: "المفتاح العام",
        peerPublicKeyPlaceholder: "المفتاح العام للنظير بتنسيق Base64",
        peerPskLabel: "المفتاح المشترك مسبقاً (اختياري)",
        peerAllowedIpsLabel: "عناوين IP المسموح بها",
        peerAllowedIpsPlaceholder: "0.0.0.0/0, ::/0",
        peerKeepaliveLabel: "فترة الإبقاء حياً (ثوانٍ)",
        peerReservedLabel: "بايتات محجوزة (اختياري، مثل 1, 2, 3)",
        systemLabel: "استخدام واجهة شبكة النظام",
        systemDesc: "استخدام واجهة WireGuard الأصلية في النظام (تتطلب صلاحيات المسؤول). اتركها معطّلة لوضع مساحة المستخدم.",
        interfaceNameLabel: "اسم الواجهة (اختياري)",
        udpTimeoutLabel: "مهلة UDP (اختياري)"
      },
      errors: {
        tagRequired: "يرجى إدخال وسم فريد لنقطة النهاية دون مسافات",
        tagDuplicate: "توجد نقطة نهاية بهذا الوسم بالفعل",
        controlUrlInvalid: "أدخل رابط خادم تحكم صالح يبدأ بـ http:// أو https://",
        wgAddressRequired: "أدخل عنوان IP/CIDR محلي صالح واحد على الأقل",
        wgPrivateKeyRequired: "المفتاح الخاص لـ WireGuard مطلوب",
        wgPeerRequired: "مطلوب نظير واحد على الأقل",
        wgPeerInvalid: "يتطلب كل نظير عنوان خادم ومنفذاً صالحاً (1-65535) ومفتاحاً عاماً",
        wgMtuInvalid: "يجب أن تكون قيمة MTU بين 1280 و65535",
        wgReservedInvalid: "يجب أن يكون الحقل فارغاً أو يحتوي على 3 بايتات مفصولة بفاصلة (0-255)"
      }
    },
    deleteModal: {
      title: "حذف نقطة النهاية",
      subtitle: "يؤدي هذا إلى إزالة نقطة النهاية المُدارة من إعدادات Singland.",
      confirmPrefix: "هل أنت متأكد من حذف نقطة النهاية ",
      confirmSuffix: "؟"
    },
    resetModal: {
      title: "إعادة تعيين حالة Tailscale",
      subtitle: "يمسح بيانات اعتماد عقدة Tailscale المخزنة مؤقتاً لإعادة المصادقة أو تبديل الحساب.",
      confirmPrefix: "هل تريد إعادة تعيين حالة تسجيل الدخول المحفوظة لـ ",
      confirmSuffix: "؟"
    },
    probe: {
      title: "تشخيص الاتصال",
      placeholder: "100.64.0.10:22 أو nas.ts.net أو http://10.0.0.1:8080",
      test: "اختبار",
      coreStopped: "شغّل sing-box أولاً لاختبار الاتصال عبر نقطة النهاية هذه.",
      endpointDisabled: "فعّل نقطة النهاية هذه أولاً لاختبار الاتصال.",
      reachable: "قابل للوصول",
      unreachable: "غير قابل للوصول",
      dnsResolved: "تم حل DNS",
      failed: "خطأ",
      resolvedTo: "تم الحل إلى:",
      modes: {
        auto: "تلقائي",
        tcp: "TCP",
        http: "HTTP",
        dns: "DNS"
      }
    },
    exportModal: {
      title: "تصدير إعداد WireGuard",
      subtitle: "احفظ كملف wg-quick .conf قياسي أو امسح رمز QR من تطبيق WireGuard.",
      secretWarning: "يحتوي هذا الإعداد ورمز QR على المفتاح الخاص لـ WireGuard. احفظهما بسرية.",
      qrAriaLabel: "رمز QR لإعداد WireGuard",
      qrHint: "امسح الرمز بتطبيق WireGuard على الجوال للاستيراد مباشرة.",
      showKey: "إظهار المفتاح",
      hideKey: "إخفاء المفتاح",
      saveFile: "حفظ ملف .conf",
      copyText: "نسخ .conf",
      notifySuccessTitle: "تم تصدير إعداد WireGuard",
      notifySuccessBody: "تم حفظ ملف .conf بنجاح.",
      notifyFailedTitle: "فشل تصدير إعداد WireGuard"
    },
    notify: {
      saveFailedTitle: "فشل حفظ نقاط النهاية",
      keypairFailedTitle: "فشل توليد زوج مفاتيح WireGuard",
      importFailedTitle: "فشل تحليل إعداد WireGuard",
      importSuccessTitle: "تم استيراد إعداد WireGuard",
      importSuccessBody: "تم ملء حقول الواجهة والنظراء.",
      resetStateSuccessTitle: "تم مسح حالة Tailscale",
      resetStateSuccessBody: "أعد المصادقة باستخدام مفتاح المصادقة أو رابط تسجيل الدخول في المتصفح.",
      resetStateFailedTitle: "فشل مسح حالة Tailscale"
    }
  },
  dns: {
    title: "DNS",
    stats: {
      servers: "خوادم DNS"
    },
    sections: {
      effective: "DNS الفعّال",
      overrides: "تجاوزات وقت التشغيل",
      maintenance: "صيانة الذاكرة المؤقتة"
    },
    tabs: {
      ariaLabel: "أقسام DNS",
      settings: "إعدادات DNS",
      hosts: "Hosts مخصصة"
    },
    hosts: {
      searchPlaceholder: "ابحث بالنطاق أو عنوان IP أو الملاحظة...",
      bannerTitle: "تعيينات Hosts المخصصة وقت التشغيل",
      bannerDesc: "أدرج تعيينات DNS محلية في sing-box دون تعديل ملف hosts للنظام. لها أولوية على MagicDNS وFakeIP وتعمل في وضعي TUN ووكيل النظام.",
      actions: {
        add: "إضافة تعيين",
        batchImport: "استيراد دفعي",
        copyText: "نسخ hosts"
      },
      empty: {
        title: "لا توجد تعيينات Hosts مخصصة",
        hint: "اربط النطاقات الداخلية (مثل gitlab.corp.local) بعناوين Tailscale أو WireGuard أو LAN دون تعديل ملف hosts للنظام."
      },
      modal: {
        addTitle: "إضافة تعيين مضيف",
        editTitle: "تعديل تعيين مضيف",
        subtitle: "يُدرج كخادم DNS من نوع hosts ومحلل توجيه في sing-box وقت التشغيل.",
        domainLabel: "اسم المضيف",
        domainPlaceholder: "مثال: gitlab.corp.local",
        ipsLabel: "عنوان/عناوين IP الهدف",
        ipsPlaceholder: "مثال: 100.64.0.12, fd7a:115c:a1e0::12",
        ipsHint: "افصل بين عناوين IPv4 أو IPv6 المتعددة بفواصل أو مسافات.",
        remarkLabel: "ملاحظة (اختياري)",
        remarkPlaceholder: "مثال: GitLab المكتب عبر Tailscale",
        enabledLabel: "تفعيل التعيين"
      },
      importModal: {
        title: "استيراد Hosts دفعة واحدة",
        subtitle: "الصق أسطر /etc/hosts القياسية لدمجها في تعيينات وقت التشغيل.",
        textLabel: "إدخالات Hosts",
        placeholder: "# شبكة المكتب\n100.64.0.12 gitlab.corp.local git.corp.local # GitLab\n10.10.0.5   db.internal",
        hint: "يدعم التعليقات (#) وأسماء مضيفين متعددة في السطر ودمج IPv4/IPv6 للنطاقات المكررة.",
        confirm: "استيراد ودمج"
      },
      deleteModal: {
        title: "حذف تعيين مضيف",
        subtitle: "يزيل تعيين DNS هذا من إعدادات Singland.",
        confirmPrefix: "هل أنت متأكد من حذف التعيين للنطاق ",
        confirmSuffix: "؟"
      },
      errors: {
        domainInvalid: "أدخل اسم مضيف دقيقاً وصالحاً دون مسافات أو أحرف بدل أو بروتوكول",
        domainDuplicate: "يوجد تعيين لهذا النطاق بالفعل",
        ipsRequired: "أدخل عنوان IPv4 أو IPv6 واحد على الأقل"
      },
      notify: {
        saveFailedTitle: "فشل حفظ تعيينات Hosts المخصصة",
        importSuccessTitle: "تم استيراد تعيينات Hosts",
        importSuccessBody: "تم استيراد ودمج {{count}} تعيينات."
      }
    }
  },
  updater: {
    badgeTooltip: "التحديث v{{version}} متاح",
    lastChecked: "آخر فحص {{time}}",
    status: {
      upToDate: "محدّث",
      ready: "جاهز للتثبيت",
      error: "فشل الفحص"
    },
    actions: {
      checkForUpdates: "التحقق من التحديثات",
      updateToVersion: "التحديث إلى v{{version}}",
      restartToVersion: "إعادة التشغيل إلى v{{version}}",
      downloadingProgress: "جارٍ التنزيل {{percent}}%",
      downloadAndInstall: "تنزيل وتثبيت",
      installAndRestart: "تثبيت وإعادة تشغيل",
      downloading: "جارٍ التنزيل...",
      installing: "جارٍ التثبيت...",
      downloadOnGithub: "تنزيل من GitHub",
      viewOnGithub: "عرض على GitHub",
      skipVersion: "تخطي هذا الإصدار",
      later: "لاحقاً",
      retry: "إعادة المحاولة"
    },
    modal: {
      checkingTitle: "جارٍ التحقق من التحديثات",
      checkingDesc: "جارٍ الاتصال بـ GitHub Releases للتحقق من أحدث إصدار لـ Singland...",
      upToDateTitle: "أنت تستخدم أحدث إصدار",
      upToDateDesc: "Singland v{{version}} هو أحدث إصدار متاح.",
      availableTitle: "يتوفر تحديث جديد",
      downloadingTitle: "جارٍ تنزيل التحديث",
      downloadingDesc: "جارٍ تنزيل حزمة التحديث والتحقق منها من GitHub...",
      readyTitle: "التحديث جاهز",
      readyDesc: "تم التحقق من التحديث وهو جاهز. سيوقف Singland خدمة sing-box ويعيد التشغيل لإكمال التثبيت.",
      installingTitle: "جارٍ تثبيت التحديث",
      installingDesc: "جارٍ إيقاف sing-box وتطبيق التحديث...",
      errorTitle: "فشل التحقق من التحديثات",
      errorFallback: "تعذّر التحقق من التحديثات عبر GitHub. يرجى التحقق من الشبكة والمحاولة مرة أخرى.",
      manualDownloadHint: "التثبيت التلقائي داخل التطبيق غير متاح لهذا الإصدار أو تنسيق الحزمة. يمكنك تنزيل المثبّت مباشرة من GitHub.",
      releaseNotes: "ملاحظات الإصدار",
      noReleaseNotes: "لم يتم توفير ملاحظات إصدار لهذه النسخة."
    },
    notify: {
      availableTitle: "يتوفر تحديث لـ Singland",
      availableBody: "الإصدار v{{version}} متاح على GitHub.",
      readyTitle: "تحديث Singland جاهز",
      readyBody: "تم تنزيل الإصدار v{{version}}. افتح Singland للتثبيت وإعادة التشغيل."
    }
  },
  duration: {
    justNow: "أقل من دقيقة",
    minuteOne: "منذ دقيقة واحدة",
    minuteOther: "منذ {{count}} دقائق",
    hourOne: "منذ ساعة واحدة",
    hourOther: "منذ {{count}} ساعات",
    dayOne: "منذ يوم واحد",
    dayOther: "منذ {{count}} أيام",
    monthOne: "منذ شهر واحد",
    monthOther: "منذ {{count}} أشهر",
    longAgo: "منذ وقت طويل"
  }
};
