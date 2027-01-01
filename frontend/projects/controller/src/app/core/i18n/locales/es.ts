import { TranslationSchema } from "../i18n.types";

export const es: TranslationSchema = {
  common: {
    confirm: "Confirmar",
    cancel: "Cancelar",
    close: "Cerrar",
    add: "Añadir",
    update: "Actualizar",
    edit: "Editar",
    delete: "Eliminar",
    export: "Exportar",
    clear: "Limpiar",
    loading: "Cargando",
    error: "Error",
    unknown: "Desconocido",
    language: "Idioma"
  },
  nav: {
    ariaLabel: "Navegación principal",
    home: "Resumen",
    profiles: "Perfiles",
    nodes: "Nodos",
    rules: "Reglas",
    connections: "Conexiones",
    logs: "Registros",
    dns: "DNS",
    endpoints: "Red Mesh",
    settings: "Ajustes",
    singboxStart: "Iniciar sing-box",
    singboxStop: "Detener sing-box",
    singboxRestart: "Reiniciar sing-box",
    singboxNoProfile: "Selecciona primero un perfil",
    singboxStartFailed: "No se pudo iniciar sing-box",
    singboxStopFailed: "No se pudo detener sing-box",
    singboxRestartFailed: "No se pudo reiniciar sing-box"
  },
  window: {
    minimize: "Minimizar",
    maximize: "Maximizar",
    restore: "Restaurar",
    close: "Cerrar"
  },
  home: {
    title: "Resumen",
    status: {
      running: "En ejecución",
      starting: "Iniciando...",
      restarting: "Reiniciando...",
      stopping: "Deteniendo...",
      stopped: "Detenido"
    },
    traffic: {
      title: "Tráfico en tiempo real",
      ariaLabel: "Gráfico de velocidad de descarga y subida en tiempo real",
      idle: "Inactivo",
      idleHint: "Inicia sing-box para ver el tráfico en tiempo real"
    },
    metrics: {
      downloadTotal: "Descarga total",
      uploadTotal: "Subida total",
      activeConnections: "Conexiones activas",
      viewConnections: "Ver conexiones",
      memory: "Uso de memoria",
      coreMemory: "Núcleo sing-box"
    },
    summary: {
      currentProfile: "Perfil activo",
      noProfile: "Sin perfil seleccionado",
      manageProfiles: "Gestionar",
      currentNode: "Nodo activo",
      directMode: "Modo directo",
      switchNode: "Nodos"
    },
    settings: {
      title: "Ajustes rápidos de proxy",
      moreSettings: "Todos los ajustes",
      openSystemProxySettings: "Ajustes de proxy del sistema y exclusiones",
      openTunSettings: "Ajustes avanzados de TUN",
      systemProxyShort: "Enrutar tráfico del sistema por proxy local",
      tunShort: "Capturar todo el tráfico mediante interfaz virtual",
      portShort: "Puerto local HTTP y SOCKS",
      allowLanShort: "Permitir conexiones desde la LAN"
    },
    devTools: {
      shellAriaLabel: "Formato de terminal",
      copyProxyCmd: "Copiar comando",
      copied: "Copiado"
    },
    lanShare: {
      inlineLabel: "Proxy en red local",
      copy: "Copiar",
      openGuide: "QR y guía",
      modalTitle: "Guía para compartir en LAN",
      modalSubtitle: "Conecta teléfonos, tabletas o consolas en la misma red local a Singland.",
      coreStoppedWarning: "sing-box está detenido. Inicia el núcleo antes de conectar desde otros dispositivos.",
      recommended: "Principal",
      ipLabel: "Servidor / Dirección IP",
      portLabel: "Puerto",
      formats: {
        http: "HTTP",
        socks5: "SOCKS5",
        hostPort: "IP:Puerto"
      },
      stepsTitle: "Configuración rápida",
      stepsIos: "Ajustes → Wi-Fi → (i) → Configurar proxy → Manual, e introduce Servidor y Puerto.",
      stepsAndroid: "Wi-Fi → Detalles de red → Editar → Proxy → Manual, e introduce Host y Puerto.",
      stepsConsole: "Ajustes de red → Servidor proxy → Activado, e introduce Dirección y Puerto.",
      firewallHint: "Si otros dispositivos no pueden conectarse, verifica que el firewall permita tráfico entrante en este puerto.",
      noAddressFound: "No se detectó ninguna dirección IPv4 de LAN activa."
    },
    profiles: {
      title: "Perfiles"
    },
    bookmarks: {
      ariaLabel: "Marcadores de secciones de inicio"
    }
  },
  profiles: {
    title: "Perfiles",
    actions: {
      add: "Añadir",
      importLocal: "Importar archivo"
    },
    status: {
      importing: "Importando...",
      updating: "Actualizando..."
    },
    drop: {
      title: "Suelta aquí tus archivos de configuración",
      hint: "Suelta para importar sing-box o convertir clash automáticamente"
    },
    empty: {
      title: "Aún no hay perfiles",
      hint: "Arrastra archivos de configuración de sing-box o clash aquí, o añade un archivo o suscripción abajo.",
      add: "Añadir perfil"
    },
    item: {
      active: "Activo",
      options: "Opciones del perfil",
      clashBadge: "Clash",
      clashConvertedTooltip: "Convertido desde Clash YAML",
      dragToReorder: "Arrastra para reordenar"
    },
    menu: {
      rename: "Renombrar",
      openInEditor: "Abrir en el editor",
      delete: "Eliminar"
    },
    renameModal: {
      title: "Renombrar perfil"
    },
    deleteModal: {
      title: "Eliminar perfil",
      subtitle: "Esta acción elimina el perfil y su archivo almacenado.",
      confirmPrefix: "¿Seguro que quieres eliminar ",
      confirmSuffix: "?"
    },
    form: {
      name: "Nombre",
      namePlaceholder: "Mi perfil",
      errorNameExists: "El nombre ya existe",
      errorNameRequired: "Introduce un nombre para el perfil"
    },
    subscription: {
      badge: "Remoto",
      addAction: "Importar URL",
      addTitle: "Importar suscripción",
      editTitle: "Ajustes de suscripción",
      deepLinkSubtitle: "Abierto desde un enlace del navegador. Revisa la URL antes de importar.",
      importAction: "Importar",
      importingStatus: "Descargando y convirtiendo suscripción...",
      urlLabel: "URL de suscripción",
      urlPlaceholder: "https://example.com/subscription",
      namePlaceholderOptional: "Opcional (se detecta automáticamente)",
      autoUpdateLabel: "Actualización automática",
      autoUpdateHint: "Actualizar esta suscripción periódicamente en segundo plano",
      intervalLabel: "Intervalo de actualización",
      hoursUnit: "horas",
      updateNow: "Actualizar suscripción",
      updateAll: "Actualizar todo",
      editSettings: "Ajustes de suscripción",
      expireLabel: "Caduca {{date}}",
      errorUrlRequired: "Introduce una URL de suscripción",
      errorInvalidUrl: "La URL debe comenzar con http:// o https://",
      errorIntervalRange: "El intervalo debe estar entre 1 y 720 horas",
      importSuccessTitle: "Suscripción importada",
      updateSuccessTitle: "Suscripción actualizada",
      updateFailedTitle: "Error al actualizar la suscripción",
      updateAllSuccessTitle: "Suscripciones actualizadas",
      updateAllSuccessBody: "Se actualizaron {{count}} suscripción(es).",
      updateAllPartialTitle: "Actualización finalizada con errores",
      updateAllPartialBody: "{{succeeded}} correctas, {{failed}} con error."
    },
    notify: {
      openEditorFailed: "No se pudo abrir el editor",
      deleteFailed: "No se pudo eliminar el perfil",
      changeFailed: "No se pudo cambiar el perfil",
      hotReloadFailed: "Falló la recarga en caliente del perfil",
      addProfileFailed: "No se pudo añadir el perfil",
      clashConvertedTitle: "Configuración de Clash convertida",
      clashConvertedBody: "{{name}} se convirtió a sing-box JSON.",
      clashConvertedWithWarnings: "{{name}} convertido (se omitieron {{count}} elementos incompatibles).",
      privilegeRequiredTitle: "Se requieren permisos de administrador",
      privilegeRequiredBody:
        "Este perfil utiliza TUN o funciones de red con privilegios. Aprueba la solicitud de permisos del sistema para activarlo."
    },
    error: {
      profileNotFound: "Perfil no encontrado",
      fileNotFound: "Archivo no encontrado"
    }
  },
  nodes: {
    title: "Nodos",
    searchPlaceholder: "Buscar nodos...",
    selected: "Seleccionado",
    countOne: "{{count}} nodo",
    countOther: "{{count}} nodos",
    actions: {
      testAll: "Probar todos",
      test: "Probar",
      testGroup: "Probar latencia del grupo",
      testNode: "Probar latencia del nodo",
      hideTimeout: "Ocultar sin respuesta",
      hideTimeoutTooltip: "Ocultar nodos que agotaron el tiempo en la prueba de latencia",
      collapseAll: "Contraer todo",
      expandAll: "Expandir todo",
      refresh: "Actualizar",
      retry: "Reintentar"
    },
    sort: {
      ariaLabel: "Ordenar nodos",
      default: "Predeterminado",
      latency: "Latencia"
    },
    groupTabs: {
      ariaLabel: "Marcadores de grupos proxy"
    },
    mode: {
      ariaLabel: "Modo de enrutamiento proxy",
      rule: "Reglas",
      global: "Global",
      direct: "Directo",
      directNotice: "El modo directo está activo. Todo el tráfico omite los nodos proxy y se conecta directamente.",
      globalBadge: "Global"
    },
    delay: {
      timeout: "Tiempo agotado"
    },
    empty: {
      stoppedTitle: "El servicio proxy no está en ejecución",
      stoppedHint: "Importa y selecciona primero un perfil en Perfiles.",
      stoppedHintReady: "Tu perfil está listo. Inicia sing-box aquí mismo para ver y cambiar nodos.",
      goHome: "Ir a Inicio",
      goProfiles: "Ir a Perfiles",
      connectingTitle: "Conectando con sing-box...",
      connectingHint: "Cargando grupos proxy y nodos disponibles.",
      errorTitle: "No se pudieron cargar los nodos",
      errorHint: "No se pudo conectar con el controlador Clash API de sing-box.",
      noGroupsTitle: "No hay grupos de nodos seleccionables",
      noGroupsHint: "El perfil activo no define grupos salientes selector o urltest.",
      noSearchResultsTitle: "No se encontraron nodos coincidentes",
      noSearchResultsHint: "Prueba ajustando o borrando tu búsqueda."
    },
    notify: {
      selectFailed: "No se pudo cambiar el nodo",
      delayFailed: "Falló la prueba de latencia",
      modeSwitchFailed: "No se pudo cambiar el modo proxy"
    }
  },
  rules: {
    title: "Reglas",
    searchPlaceholder: {
      active: "Buscar condición, tipo o destino de regla...",
      custom: "Buscar valor, destino o nota de regla personalizada...",
      ruleSets: "Buscar etiqueta, URL o ruta de conjunto de reglas..."
    },
    tabs: {
      ariaLabel: "Vista de reglas",
      active: "Reglas activas",
      custom: "Reglas personalizadas",
      ruleSets: "Conjuntos de reglas"
    },
    stats: {
      activeRules: "Reglas activas",
      customRules: "Reglas personalizadas",
      ruleSets: "Conjuntos de reglas",
      finalPrefix: "Final: {{target}}"
    },
    filter: {
      targetAriaLabel: "Filtrar por destino",
      allTargets: "Todos los destinos",
      ruleSetTypeAriaLabel: "Filtrar por tipo de conjunto de reglas",
      allTypes: "Todos los tipos"
    },
    actions: {
      add: "Añadir regla",
      refresh: "Actualizar",
      retry: "Reintentar",
      edit: "Editar",
      delete: "Eliminar",
      moveUp: "Subir",
      moveDown: "Bajar",
      dragToReorder: "Arrastra para reordenar",
      toggleEnable: "Activar o desactivar regla",
      copy: "Copiar",
      copied: "Copiado",
      applying: "Aplicando...",
      saved: "Aplicado"
    },
    types: {
      domain: "Dominio",
      domain_suffix: "Sufijo de dominio",
      domain_keyword: "Palabra clave de dominio",
      domain_regex: "Regex de dominio",
      ip_cidr: "IP CIDR",
      source_ip_cidr: "IP CIDR de origen",
      port: "Puerto",
      process_name: "Nombre de proceso",
      process_path: "Ruta de proceso",
      rule_set: "Conjunto de reglas"
    },
    ruleAction: {
      route: "Enrutar",
      reject: "Rechazar"
    },
    badges: {
      final: "FINAL",
      invert: "Invertir",
      disabled: "Desactivado",
      missingTarget: "Destino no está en el perfil",
      builtinGeoip: "GeoIP integrado",
      builtinGeosite: "Geosite integrado",
      inlineRulesCount: "{{count}} reglas",
      noCondition: "Coincide con todo"
    },
    ruleSetTypes: {
      remote: "Remoto",
      local: "Local",
      inline: "En línea"
    },
    form: {
      addTitle: "Añadir regla personalizada",
      editTitle: "Editar regla personalizada",
      subtitle: "Se inyecta antes de las reglas del perfil en modo Reglas sin modificar el archivo del perfil.",
      typeLabel: "Tipo de coincidencia",
      appTypeLabel: "Aplicación",
      processMatchByLabel: "Coincidir por",
      processMatchScopes: {
        process_name: "Nombre de proceso (Recomendado)",
        process_path: "Ruta completa"
      },
      processTips: {
        process_name: "Coincide por nombre del ejecutable y sigue funcionando tras actualizaciones. Separa varias entradas con comas.",
        process_path: "Coincide solo con la ruta exacta; útil para distinguir varias versiones o entornos como node/python."
      },
      valueLabel: "Valor de coincidencia",
      valueTip: "Separa varias entradas con comas.",
      actionLabel: "Acción",
      outboundLabel: "Salida de destino",
      outboundPlaceholder: "ej. direct, Proxy",
      outboundCustomOption: "Etiqueta personalizada...",
      invertLabel: "Invertir coincidencia",
      invertDesc: "Coincidir con tráfico que NO cumpla esta condición",
      enabledLabel: "Habilitar regla",
      remarkLabel: "Nota (opcional)",
      remarkPlaceholder: "ej. Dominios de trabajo directo",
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
        valueRequired: "Introduce al menos un valor de coincidencia",
        invalidPort: "Los puertos deben ser enteros entre 1 y 65535",
        invalidCidr: "Introduce entradas IP o CIDR válidas (ej. 1.1.1.1 o 10.0.0.0/8)",
        invalidRegex: "Sintaxis de expresión regular no válida",
        outboundRequired: "Elige o introduce una salida de destino"
      }
    },
    appPicker: {
      tabsAriaLabel: "Filtro de lista de aplicaciones",
      tabs: {
        apps: "Apps",
        recent: "Recientes",
        all: "Todos"
      },
      searchPlaceholder: "Buscar nombre de app, proceso o ruta...",
      browse: "Examinar...",
      browseTooltip: "Seleccionar un ejecutable local directamente",
      browseDialogTitle: "Seleccionar ejecutable de aplicación",
      browseFallback: "Examinar archivo...",
      exeFilterName: "Ejecutable",
      appFilterName: "Aplicación",
      loading: "Escaneando aplicaciones en ejecución...",
      emptySearch: "No se encontraron aplicaciones coincidentes",
      emptyRecent: "Aún no hay aplicaciones recientes",
      emptyList: "No se detectaron procesos en ejecución",
      badges: {
        active: "Activa",
        running: "En ejecución",
        hasRule: "Con regla",
        hasRuleTooltip: "Regla existente → {{target}}"
      }
    },
    detail: {
      title: "Detalles de la regla",
      order: "Prioridad",
      type: "Tipo de regla",
      matcher: "Criterio",
      payload: "Condición",
      action: "Acción",
      target: "Destino",
      rawProxy: "Destino del núcleo"
    },
    empty: {
      stoppedTitle: "El servicio proxy no está en ejecución",
      stoppedHint: "Importa y selecciona primero un perfil en Perfiles.",
      stoppedHintReady: "Tu perfil está listo. Inicia sing-box aquí mismo para ver las reglas activas.",
      goHome: "Ir a Inicio",
      goProfiles: "Ir a Perfiles",
      connectingTitle: "Conectando con sing-box...",
      connectingHint: "Cargando reglas de enrutamiento activas desde sing-box.",
      errorTitle: "No se pudieron cargar las reglas activas",
      errorHint: "No se pudo conectar con el controlador Clash API de sing-box.",
      noActiveTitle: "No hay reglas de enrutamiento activas",
      noActiveHint: "El perfil activo no define ninguna regla de enrutamiento.",
      noCustomTitle: "Aún no hay reglas personalizadas",
      noCustomHint: "Añade reglas personalizadas para anular el enrutamiento de dominios, IPs, puertos o procesos sin editar tu archivo de perfil.",
      noRuleSetsTitle: "No hay conjuntos de reglas configurados",
      noRuleSetsHint: "El perfil activo no define ninguna entrada en route.rule_set.",
      noProfileTitle: "No hay ningún perfil activo seleccionado",
      noProfileHint: "Selecciona un perfil en la página de Perfiles para ver sus conjuntos de reglas.",
      noSearchResultsTitle: "No se encontraron resultados",
      noSearchResultsHint: "Prueba ajustando o borrando tu filtro o búsqueda."
    },
    deleteModal: {
      title: "Eliminar regla personalizada",
      subtitle: "Al eliminar esta regla se recargarán las reglas activas de inmediato.",
      confirmPrefix: "¿Seguro que quieres eliminar la regla ",
      confirmSuffix: "?"
    },
    notify: {
      saveFailed: "No se pudieron guardar las reglas personalizadas",
      applyFailed: "Reglas personalizadas guardadas, pero falló la recarga"
    }
  },
  connections: {
    title: "Conexiones",
    searchPlaceholder: "Buscar host, IP, regla, cadena o proceso...",
    tabs: {
      ariaLabel: "Filtro de estado de conexión",
      active: "Activas",
      closed: "Cerradas",
      all: "Todas"
    },
    views: {
      ariaLabel: "Modo de vista de conexiones",
      list: "Lista",
      app: "Por app",
      domain: "Por dominio"
    },
    filters: {
      button: "Filtros",
      ariaLabel: "Filtrar conexiones",
      status: "Estado",
      network: "Protocolo",
      reset: "Restablecer filtros"
    },
    network: {
      ariaLabel: "Filtro de protocolo de red",
      all: "TODO",
      allOption: "Todos",
      tcp: "TCP",
      udp: "UDP"
    },
    sort: {
      ariaLabel: "Ordenar conexiones",
      latest: "Más recientes",
      download: "Descarga",
      upload: "Subida",
      speed: "Velocidad",
      host: "Host"
    },
    groupSort: {
      total: "Tráfico total",
      speed: "Velocidad",
      download: "Descarga",
      upload: "Subida",
      count: "Conexiones",
      name: "Nombre"
    },
    groups: {
      unknownApp: "Proceso desconocido",
      unknownDomain: "Host desconocido",
      countOne: "1 conexión",
      countOther: "{{count}} conexiones",
      subdomainsCount: "{{count}} subdominios",
      closeGroup: "Cerrar todas las conexiones activas de este grupo"
    },
    quickRule: {
      menuTooltip: "Regla rápida de enrutamiento",
      sectionTitle: "Regla rápida de enrutamiento",
      proxyTarget: "Proxy",
      targetDomain: "Dominio",
      targetIp: "IP",
      targetProcess: "Proceso",
      scopeDomainSuffix: "Sufijo",
      scopeExactDomain: "Exacto",
      scopeRootDomain: "Dominio raíz",
      scopeProcessName: "Nombre",
      scopeProcessPath: "Ruta completa",
      direct: "Directo",
      proxy: "Usar proxy",
      reject: "Bloquear",
      directShort: "Directo",
      proxyShort: "Proxy",
      rejectShort: "Bloquear",
      setProxyWithTarget: "Enrutar vía {{outbound}}",
      noProxyOutbound: "No hay salida proxy disponible en el perfil activo",
      addedFeedback: "Regla añadida y recargada: {{value}} → {{target}}",
      updatedFeedback: "Regla actualizada y recargada: {{value}} → {{target}}",
      viewRules: "Ver reglas",
      nonRuleModeHint: "El modo actual no es Reglas. Las reglas personalizadas solo se aplican en modo Reglas.",
      nonRuleModeShort: "Solo modo Reglas"
    },
    stats: {
      active: "Activas",
      upload: "Subida",
      download: "Descarga",
      paused: "En pausa"
    },
    actions: {
      pause: "Pausar",
      resume: "Reanudar",
      closeAll: "Cerrar todas",
      closeOne: "Cerrar conexión",
      clearClosed: "Limpiar",
      refresh: "Actualizar",
      retry: "Reintentar",
      copy: "Copiar",
      copied: "Copiado"
    },
    status: {
      active: "Activa",
      closed: "Cerrada"
    },
    detail: {
      title: "Detalles de la conexión",
      id: "ID",
      status: "Estado",
      host: "Host",
      destination: "Destino",
      source: "Origen",
      network: "Red",
      inboundType: "Entrada",
      dnsMode: "Modo DNS",
      process: "Proceso",
      rule: "Regla",
      chain: "Cadena proxy",
      upload: "Subida",
      download: "Descarga",
      startTime: "Inicio",
      duration: "Duración"
    },
    closeAllModal: {
      title: "Cerrar todas las conexiones",
      subtitle: "Las descargas activas, sesiones SSH o llamadas enrutadas por sing-box se interrumpirán.",
      body: "¿Cerrar ahora las {{count}} conexiones activas?"
    },
    empty: {
      stoppedTitle: "El servicio proxy no está en ejecución",
      stoppedHint: "Importa y selecciona primero un perfil en Perfiles.",
      stoppedHintReady: "Tu perfil está listo. Inicia sing-box aquí mismo para ver las conexiones en vivo.",
      goHome: "Ir a Inicio",
      goProfiles: "Ir a Perfiles",
      connectingTitle: "Conectando con sing-box...",
      connectingHint: "Cargando conexiones de red en tiempo real.",
      errorTitle: "No se pudieron cargar las conexiones",
      errorHint: "No se pudo conectar con el controlador Clash API de sing-box.",
      noActiveTitle: "No hay conexiones activas",
      noActiveHint: "El tráfico en vivo enrutado a través de sing-box aparecerá aquí automáticamente.",
      noClosedTitle: "No hay conexiones cerradas",
      noClosedHint: "Las conexiones que finalicen mientras esta página esté abierta aparecerán aquí.",
      noAllTitle: "No hay conexiones registradas",
      noAllHint: "Las conexiones activas y cerradas recientemente aparecerán aquí.",
      noSearchResultsTitle: "No se encontraron conexiones coincidentes",
      noSearchResultsHint: "Prueba ajustando o borrando tu filtro o búsqueda."
    },
    notify: {
      closeFailed: "No se pudo cerrar la conexión",
      closeAllFailed: "No se pudieron cerrar todas las conexiones"
    }
  },
  logs: {
    title: "Registros",
    searchPlaceholder: "Buscar registros por palabra clave, dominio o error...",
    entryCountOne: "{{count}} entrada",
    entryCountOther: "{{count}} entradas",
    filterAriaLabel: "Filtro de nivel de registro",
    levelAll: "TODO",
    levelAllOption: "Todos los niveles",
    paused: "En pausa",
    actions: {
      pause: "Pausar",
      resume: "Reanudar",
      copy: "Copiar línea",
      copied: "Copiado"
    },
    emptyTitle: "Aún no hay registros",
    emptySearchTitle: "No se encontraron registros",
    emptyFilteredTitle: "No hay registros de nivel {{level}}",
    emptyHint: "Inicia o cambia un perfil para ver los registros en tiempo real aquí.",
    emptyFilteredHint: "Prueba ajustando tu búsqueda o filtro de nivel.",
    exportDialogTitle: "Exportar registros",
    exportFilterName: "Archivo de registro",
    notify: {
      exportSuccessTitle: "Registros exportados correctamente",
      exportSuccessBody: "Registros guardados en {{path}}",
      exportFailed: "No se pudieron exportar los registros"
    }
  },
  settings: {
    title: "Ajustes",
    appDescription:
      "Una interfaz gráfica de escritorio ligera para sing-box, diseñada para cambiar perfiles, editar y supervisar registros con rapidez y sencillez.",
    actions: {
      resetDefaults: "Restablecer valores",
      applying: "Aplicando...",
      saved: "Aplicado"
    },
    general: {
      title: "General",
      themeTitle: "Apariencia",
      themeDesc: "Elige el modo claro, el modo oscuro o seguir la apariencia del sistema",
      themeAriaLabel: "Tema de apariencia",
      themes: {
        system: "Sistema",
        light: "Claro",
        dark: "Oscuro"
      },
      languageTitle: "Idioma",
      languageDesc: "Elige el idioma de visualización de Singland",
      followSystem: "Seguir al sistema ({{language}})",
      autostartTitle: "Iniciar al arrancar",
      autostartDesc: "Iniciar Singland automáticamente en segundo plano al iniciar sesión",
      trayStyleTitle: "Menú de bandeja",
      trayStyleDesc: "Mostrar el panel rápido interactivo o usar el menú contextual del sistema",
      trayStyleAriaLabel: "Estilo del menú de bandeja",
      trayStyles: {
        panel: "Panel rápido",
        native: "Menú del sistema"
      },
      trayHoverCardTitle: "Tarjeta flotante de bandeja",
      trayHoverCardDesc: "Mostrar una tarjeta compacta de estado y tráfico en vivo al pasar el cursor sobre el icono",
      cliTitle: "Herramienta CLI",
      cliDesc: "Instala singland-ctl en PATH para Raycast, Alfred, Waybar, SketchyBar y scripts de shell",
      cliInstalled: "Instalado",
      cliNotInstalled: "No instalado",
      cliNeedsUpdate: "Requiere actualización",
      cliInstall: "Instalar CLI",
      cliUpdate: "Actualizar enlace",
      cliUninstall: "Desinstalar",
      cliInstalling: "Instalando...",
      cliRemoving: "Eliminando...",
      cliBinaryMissing: "No se encontró el binario singland-ctl en esta compilación"
    },
    proxy: {
      title: "Proxy",
      modeTitle: "Modo proxy",
      modeDesc: "Elige cómo se enruta el tráfico: por reglas del perfil, proxy global o conexión directa",
      modeAriaLabel: "Modo de enrutamiento proxy",
      modes: {
        rule: "Reglas",
        global: "Global",
        direct: "Directo"
      },
      portTitle: "Puerto proxy local",
      portDesc: "Puerto utilizado para conexiones proxy locales HTTP y SOCKS",
      portError: "Introduce un número de puerto entre 1 y 65535",
      allowLanTitle: "Permitir LAN",
      allowLanDesc: "Permitir que otros dispositivos de tu red local se conecten a través del puerto proxy",
      systemProxyTitle: "Proxy del sistema",
      systemProxyDesc: "Configurar automáticamente el proxy del sistema y omitir direcciones locales y de LAN"
    },
    systemProxy: {
      title: "Proxy del sistema",
      enabledTitle: "Activar proxy del sistema",
      bypassTitle: "Lista personalizada de exclusiones",
      bypassDesc: "Añade dominios o direcciones IP que deban omitir el proxy del sistema. Las redes locales y privadas siempre se omiten automáticamente.",
      viewBuiltin: "Ver reglas integradas",
      hideBuiltin: "Ocultar reglas integradas",
      builtinLabel: "Excluidas automáticamente:",
      bypassPlaceholder: "*.corp.internal\ngitlab.example.com\n100.64.*",
      bypassHint: "Escribe un dominio, comodín o IP por línea (también se aceptan comas o puntos y comas). Se aplica al instante sin reiniciar sing-box."
    },
    shortcuts: {
      title: "Atajos globales",
      recording: "Pulsa teclas...",
      notSet: "Sin asignar",
      actions: {
        toggleSystemProxy: "Alternar proxy del sistema",
        toggleTun: "Alternar modo TUN",
        toggleMode: "Alternar modo Reglas / Global",
        toggleCore: "Iniciar / Detener núcleo"
      },
      descriptions: {
        toggleSystemProxy: "Activa o desactiva rápidamente el proxy del sistema desde cualquier ventana.",
        toggleTun: "Activa o desactiva rápidamente el modo de interfaz virtual TUN.",
        toggleMode: "Cambia entre el modo Reglas y el modo Global.",
        toggleCore: "Inicia o detiene el núcleo de sing-box."
      }
    },
    tun: {
      title: "Modo TUN",
      enabledTitle: "Activar modo TUN",
      enabledDesc: "Enrutar todo el tráfico de red del sistema a través de una interfaz de red virtual",
      stackTitle: "Pila de red",
      stackDesc: "Modo de procesamiento de paquetes para la interfaz de red virtual",
      stackAriaLabel: "Pila de red TUN",
      stacks: {
        mixed: "Mixed",
        system: "System",
        gvisor: "gVisor"
      },
      strictRouteTitle: "Ruta estricta",
      strictRouteDesc: "Evitar que el tráfico de red omita la interfaz de red virtual",
      mtuTitle: "MTU",
      mtuDesc: "Unidad máxima de transmisión para la interfaz de red virtual",
      mtuError: "Introduce un valor MTU entre 1280 y 65535"
    },
    dns: {
      title: "DNS y caché",
      status: {
        strategy: "Estrategia DNS",
        fakeip: "FakeIP",
        cacheDb: "cache.db",
        enabled: "Activado",
        disabled: "Desactivado",
        cacheEmpty: "Vacío",
        overridden: "Sobrescrito",
        noProfile: "Selecciona un perfil en Inicio para inspeccionar su estado efectivo de DNS y FakeIP."
      },
      strategies: {
        ipv4_only: "Solo IPv4",
        prefer_ipv4: "Preferir IPv4",
        prefer_ipv6: "Preferir IPv6",
        ipv6_only: "Solo IPv6",
        default: "Según perfil"
      },
      roles: {
        remote: "Remoto",
        direct: "Directo",
        fakeip: "FakeIP",
        bootstrap: "Bootstrap",
        special: "Especial",
        other: "DNS"
      },
      fakeipTunHint:
        "FakeIP está activo mientras el modo TUN está desactivado. Se recomienda activar TUN para que las aplicaciones del sistema usen FakeIP sin problemas.",
      disableIpv6Title: "Desactivar resolución IPv6",
      disableIpv6Desc:
        "Forzar consultas DNS solo IPv4 (ipv4_only) en tiempo de ejecución sin modificar el perfil original",
      fakeipModeTitle: "Modo FakeIP",
      fakeipModeDesc:
        "Sobrescribir FakeIP en tiempo de ejecución: seguir el perfil, forzar activación o forzar desactivación",
      fakeipModeAriaLabel: "Modo de ejecución FakeIP",
      fakeipModes: {
        profile: "Perfil",
        enabled: "Activado",
        disabled: "Desactivado"
      },
      disableCacheTitle: "Desactivar caché DNS",
      disableCacheDesc:
        "Omitir la caché DNS en memoria de sing-box para diagnosticar respuestas contaminadas u obsoletas",
      customUpstreamTitle: "Upstream DoH / DoT personalizado",
      customUpstreamDesc:
        "Sobrescribir los servidores DNS ascendentes en tiempo de ejecución sin modificar el perfil original",
      remoteServerLabel: "DNS remoto / proxy",
      directServerLabel: "DNS directo / local (opcional)",
      directServerPlaceholder: "Déjalo vacío para mantener el DNS directo del perfil (p. ej. https://dns.alidns.com/dns-query)",
      invalidUrlError:
        "Introduce una URL DNS válida que empiece por https://, tls://, quic://, h3://, udp:// o tcp://",
      upstreamRequiredError: "Introduce al menos una URL de DNS remoto o directo",
      upstreamHint:
        "Compatible con DoH (https://), DoH3 (h3://), DoT (tls://), DoQ (quic://), UDP y TCP. Los dominios obtienen un resolvedor bootstrap automático.",
      cacheActionsTitle: "Mantenimiento de FakeIP y cache.db",
      cacheActionsDesc:
        "Vacía la caché FakeIP en memoria al instante o elimina cache.db para corregir contaminación DNS o caché corrupta",
      actions: {
        refresh: "Actualizar",
        flushFakeip: "Vaciar FakeIP",
        clearCache: "Limpiar cache.db",
        clearCacheWithSize: "Limpiar cache.db ({{size}})"
      },
      feedback: {
        fakeipFlushed: "Caché FakeIP vaciada",
        cacheCleared: "cache.db eliminado",
        cacheClearedRestarted: "cache.db eliminado y núcleo reiniciado"
      },
      clearModal: {
        title: "Limpiar sing-box cache.db",
        subtitle: "Restablece las asignaciones FakeIP persistentes, nodos seleccionados y conjuntos de reglas en caché.",
        body: "Esta acción eliminará cache.db de los directorios local y del servicio privilegiado. Si sing-box está en ejecución, se detendrá y reiniciará automáticamente.",
        confirm: "Limpiar caché"
      },
      notify: {
        flushFakeipFailedTitle: "No se pudo vaciar la caché FakeIP",
        clearCacheFailedTitle: "No se pudo limpiar cache.db"
      }
    },
    proxySection: {
      title: "Proxy y proxy del sistema"
    },
    tools: {
      title: "Atajos y herramientas"
    },
    about: {
      title: "Actualizaciones y acerca de",
      coreVersion: "sing-box v{{version}}"
    },
    resetModal: {
      proxyTitle: "Restablecer proxy y proxy del sistema",
      proxySubtitle: "Restablece modo proxy, puerto, acceso LAN, proxy del sistema y lista de exclusiones.",
      proxyBody: "No afectará al modo TUN, apariencia, atajos ni actualizaciones. ¿Continuar?",
      tunTitle: "Restablecer modo TUN",
      tunSubtitle: "Restablece el interruptor TUN, pila de red, ruta estricta y MTU.",
      tunBody: "No afectará al puerto proxy, proxy del sistema ni otros ajustes. ¿Continuar?"
    },
    updates: {
      title: "Actualizaciones",
      autoCheckTitle: "Buscar actualizaciones automáticamente",
      autoCheckDesc: "Comprobar automáticamente nuevas versiones en GitHub Releases al iniciar y periódicamente",
      autoDownloadTitle: "Descargar actualizaciones automáticamente",
      autoDownloadDesc: "Descargar actualizaciones verificadas en segundo plano y avisarte antes de reiniciar",
      includePrereleaseTitle: "Incluir versiones preliminares",
      includePrereleaseDesc: "Recibir compilaciones previas y alfa publicadas como GitHub Pre-releases"
    },
    bookmarks: {
      ariaLabel: "Marcadores de secciones de ajustes"
    },
    notify: {
      saveFailedTitle: "No se pudieron guardar los ajustes",
      applyFailedTitle: "Ajustes guardados, pero no se pudieron aplicar",
      autostartFailedTitle: "No se pudo actualizar el inicio automático",
      systemProxyFailedTitle: "No se pudo alternar el proxy del sistema",
      updaterFailedTitle: "No se pudieron guardar los ajustes de actualización"
    }
  },
  endpoints: {
    title: "Red Mesh",
    subtitle: "Endpoints nativos Tailscale y WireGuard en sing-box que conviven limpiamente con el enrutamiento proxy.",
    searchPlaceholder: "Buscar etiqueta, par, nombre de host, URL de control o nota...",
    tabs: {
      ariaLabel: "Filtrar endpoints por tipo",
      all: "Todos",
      tailscale: "Tailscale",
      wireguard: "WireGuard"
    },
    stats: {
      active: "Endpoints activos",
      tailscale: "Tailscale",
      wireguard: "WireGuard"
    },
    actions: {
      addTailscale: "Añadir Tailscale",
      more: "Más acciones",
      addWireGuard: "Añadir WireGuard",
      importWgConf: "Importar .conf",
      exportWg: "Exportar",
      diagnose: "Diagnosticar",
      refresh: "Actualizar",
      edit: "Editar",
      delete: "Eliminar",
      resetState: "Restablecer sesión",
      openAuthUrl: "Abrir página de acceso",
      copyAuthUrl: "Copiar enlace",
      copied: "Copiado",
      applying: "Aplicando...",
      saved: "Aplicado",
      generateKeypair: "Generar par de claves",
      addPeer: "Añadir par",
      removePeer: "Quitar",
      openProfileEditor: "Editar en el perfil"
    },
    badges: {
      profile: "Del perfil",
      overridden: "Anulado",
      systemInterface: "Interfaz del sistema",
      needsAuth: "Requiere inicio de sesión",
      connected: "Conectado",
      error: "Error"
    },
    card: {
      controlUrl: "Servidor de control",
      hostname: "Nombre de host",
      exitNode: "Nodo de salida",
      addresses: "Dirección local",
      peers: "Pares",
      peerCountOne: "1 par",
      peerCountOther: "{{count}} pares",
      routeCidrs: "CIDR enrutados",
      detour: "Desvío",
      mtu: "MTU",
      authBannerTitle: "Se requiere autenticación de Tailscale",
      authBannerHint: "Abre la URL de autorización en tu navegador para vincular este dispositivo a tu tailnet.",
      overriddenHint: "Anulado por un endpoint gestionado con la misma etiqueta."
    },
    empty: {
      title: "No hay endpoints configurados",
      hint: "Añade un endpoint Tailscale o WireGuard para conectarte a tu tailnet o VPN privada junto con las reglas proxy de sing-box.",
      noMatchTitle: "No se encontraron endpoints coincidentes",
      noMatchHint: "Prueba borrando la búsqueda o cambiando el filtro de tipo."
    },
    tunGuide: {
      title: "Activa el modo TUN para acceder a los endpoints",
      desc: "Los endpoints activos en espacio de usuario se ejecutan dentro de sing-box sin crear una interfaz de red del sistema. Activa el modo TUN para acceder directamente a los CIDR y a MagicDNS sin proxy del sistema.",
      descWithSystemProxy: "El proxy del sistema omite la mayoría de las IP privadas/de malla y no cubre SSH, RDP ni herramientas CLI. Activa el modo TUN para acceder por completo a tus endpoints.",
      enableAction: "Activar modo TUN",
      enablingAction: "Activando TUN...",
      openSettings: "Ajustes de TUN",
      dismiss: "Descartar por ahora"
    },
    form: {
      addTitle: "Añadir endpoint",
      editTitle: "Editar endpoint",
      subtitle: "Se inyecta en el tiempo de ejecución de sing-box sin modificar tu archivo de perfil en disco.",
      typeLabel: "Tipo de endpoint",
      tagLabel: "Etiqueta de endpoint (Tag)",
      tagPlaceholder: "ej. ts-home o wg-office",
      tagTip: "Identificador de sing-box generado automáticamente para reglas de ruta o anular un endpoint del perfil. Normalmente no hace falta cambiarlo.",
      remarkLabel: "Nombre (opcional)",
      remarkPlaceholder: "ej. Red doméstica o VPN de oficina",
      enabledLabel: "Habilitar endpoint",
      detourLabel: "Desvío ascendente (opcional)",
      detourNone: "Directo (sin desvío)",
      detourCustom: "Etiqueta personalizada...",
      autoRouteLabel: "Inyectar reglas de ruta automáticamente",
      autoRouteDesc: "Enrutar automáticamente los CIDR coincidentes a este endpoint sin editar las reglas del perfil.",
      routeCidrsLabel: "CIDR de ruta",
      routeCidrsPlaceholder: "100.64.0.0/10, fd7a:115c:a1e0::/48",
      routeCidrsTip: "Bloques CIDR IPv4/IPv6 separados por comas enrutados a través de este endpoint.",
      tunHint: "El modo TUN está desactivado: tras guardar este endpoint en espacio de usuario, activa el modo TUN para que las aplicaciones locales accedan directamente a las direcciones de red y MagicDNS.",
      advancedTitle: "Opciones avanzadas",
      tailscale: {
        sectionTitle: "Conexión Tailscale / Headscale",
        controlUrlLabel: "URL del servidor de control",
        controlUrlPlaceholder: "https://controlplane.tailscale.com",
        controlUrlTip: "Deja el valor predeterminado para Tailscale oficial o introduce tu URL de Headscale.",
        authKeyLabel: "Clave de autenticación (opcional)",
        authKeyPlaceholder: "tskey-auth-...",
        authKeyTip: "Opcional. Déjalo vacío para autenticarte mediante el enlace de inicio de sesión tras iniciar sing-box.",
        hostnameLabel: "Nombre de host del dispositivo (opcional)",
        hostnamePlaceholder: "singland-desktop",
        magicDnsLabel: "Habilitar MagicDNS",
        magicDnsDesc: "Inyectar un servidor DNS de Tailscale y enrutar los sufijos de dominio del tailnet por él.",
        magicDnsDomainsLabel: "Sufijos de dominio MagicDNS",
        magicDnsDomainsPlaceholder: ".ts.net",
        acceptRoutesLabel: "Aceptar rutas de subred",
        acceptRoutesDesc: "Aceptar rutas de subred anunciadas por otros nodos en tu tailnet.",
        exitNodeLabel: "Nodo de salida (opcional)",
        exitNodePlaceholder: "Nombre del nodo o IP de Tailscale",
        exitNodeAllowLanLabel: "Permitir acceso LAN con nodo de salida",
        advertiseRoutesLabel: "Anunciar rutas de subred (opcional)",
        advertiseRoutesPlaceholder: "192.168.1.0/24",
        advertiseExitNodeLabel: "Anunciar como nodo de salida",
        ephemeralLabel: "Nodo efímero",
        ephemeralDesc: "Eliminar automáticamente este dispositivo del tailnet al desconectarse.",
        systemInterfaceLabel: "Usar interfaz de red del sistema",
        systemInterfaceDesc: "Crea una interfaz nativa del sistema operativo (requiere permisos de administrador). Déjalo desactivado para el modo espacio de usuario sin conflictos.",
        systemInterfaceNameLabel: "Nombre de interfaz (opcional)",
        systemInterfaceMtuLabel: "MTU de interfaz (0 = automático)",
        acceptDefaultResolversLabel: "Aceptar resolutores DNS predeterminados",
        udpTimeoutLabel: "Tiempo de espera UDP (opcional)"
      },
      wireguard: {
        sectionTitle: "Interfaz local",
        addressLabel: "Dirección(es) de interfaz local",
        addressPlaceholder: "10.0.0.2/32, fd00::2/128",
        privateKeyLabel: "Clave privada",
        privateKeyPlaceholder: "Clave privada WireGuard en Base64",
        generatedPublicKeyLabel: "Clave pública derivada (compartir con el par)",
        mtuLabel: "MTU",
        listenPortLabel: "Puerto de escucha (0 = automático)",
        peersTitle: "Pares",
        peerIndex: "Par #{{index}}",
        peerAddressLabel: "Dirección del servidor",
        peerAddressPlaceholder: "203.0.113.1 o vpn.example.com",
        peerPortLabel: "Puerto",
        peerPublicKeyLabel: "Clave pública",
        peerPublicKeyPlaceholder: "Clave pública del par en Base64",
        peerPskLabel: "Clave precompartida (opcional)",
        peerAllowedIpsLabel: "IPs permitidas",
        peerAllowedIpsPlaceholder: "0.0.0.0/0, ::/0",
        peerKeepaliveLabel: "Keepalive persistente (seg)",
        peerReservedLabel: "Bytes reservados (opcional, ej. 1, 2, 3)",
        systemLabel: "Usar interfaz de red del sistema",
        systemDesc: "Usar interfaz WireGuard nativa del sistema operativo (requiere permisos de administrador). Déjalo desactivado para el modo espacio de usuario.",
        interfaceNameLabel: "Nombre de interfaz (opcional)",
        udpTimeoutLabel: "Tiempo de espera UDP (opcional)"
      },
      errors: {
        tagRequired: "Introduce una etiqueta de endpoint única sin espacios",
        tagDuplicate: "Ya existe un endpoint con esta etiqueta",
        controlUrlInvalid: "Introduce una URL de servidor de control http:// o https:// válida",
        wgAddressRequired: "Introduce al menos una dirección IP/CIDR local válida",
        wgPrivateKeyRequired: "Se requiere la clave privada de WireGuard",
        wgPeerRequired: "Se requiere al menos un par",
        wgPeerInvalid: "Cada par requiere una dirección de servidor, un puerto válido (1-65535) y una clave pública",
        wgMtuInvalid: "El MTU debe estar entre 1280 y 65535",
        wgReservedInvalid: "Reserved debe estar vacío o tener 3 bytes separados por comas (0-255)"
      }
    },
    deleteModal: {
      title: "Eliminar endpoint",
      subtitle: "Esto elimina el endpoint gestionado de los ajustes de Singland.",
      confirmPrefix: "¿Seguro que quieres eliminar el endpoint ",
      confirmSuffix: "?"
    },
    resetModal: {
      title: "Restablecer estado de Tailscale",
      subtitle: "Borra las credenciales almacenadas del nodo Tailscale para volver a autenticarte o cambiar de cuenta.",
      confirmPrefix: "¿Restablecer el estado de inicio de sesión guardado de ",
      confirmSuffix: "?"
    },
    probe: {
      title: "Diagnóstico de conectividad",
      placeholder: "100.64.0.10:22, nas.ts.net o http://10.0.0.1:8080",
      test: "Probar",
      coreStopped: "Inicia sing-box primero para probar la conectividad a través de este endpoint.",
      endpointDisabled: "Habilita este endpoint primero para probar la conectividad.",
      reachable: "Accesible",
      unreachable: "Inaccesible",
      dnsResolved: "DNS resuelto",
      failed: "Error",
      resolvedTo: "Resuelto:",
      modes: {
        auto: "Auto",
        tcp: "TCP",
        http: "HTTP",
        dns: "DNS"
      }
    },
    exportModal: {
      title: "Exportar configuración WireGuard",
      subtitle: "Guarda como archivo wg-quick .conf estándar o escanea el código QR desde un cliente WireGuard.",
      secretWarning: "Esta configuración y código QR contienen tu clave privada de WireGuard. Mantenlos confidenciales.",
      qrAriaLabel: "Código QR de configuración WireGuard",
      qrHint: "Escanea con la app móvil de WireGuard para importar directamente.",
      showKey: "Mostrar clave",
      hideKey: "Ocultar clave",
      saveFile: "Guardar archivo .conf",
      copyText: "Copiar .conf",
      notifySuccessTitle: "Configuración WireGuard exportada",
      notifySuccessBody: "El archivo .conf se ha guardado correctamente.",
      notifyFailedTitle: "No se pudo exportar la configuración WireGuard"
    },
    notify: {
      saveFailedTitle: "No se pudieron guardar los endpoints",
      keypairFailedTitle: "No se pudo generar el par de claves WireGuard",
      importFailedTitle: "No se pudo analizar la configuración WireGuard",
      importSuccessTitle: "Configuración WireGuard importada",
      importSuccessBody: "Los campos de interfaz y pares se han rellenado.",
      resetStateSuccessTitle: "Estado de Tailscale borrado",
      resetStateSuccessBody: "Vuelve a autenticarte con tu clave de autenticación o el enlace de inicio de sesión.",
      resetStateFailedTitle: "No se pudo borrar el estado de Tailscale"
    }
  },
  dns: {
    title: "DNS",
    stats: {
      servers: "Servidores DNS"
    },
    sections: {
      effective: "DNS efectivo",
      overrides: "Anulaciones en ejecución",
      maintenance: "Mantenimiento de caché"
    },
    tabs: {
      ariaLabel: "Secciones de DNS",
      settings: "Ajustes de DNS",
      hosts: "Hosts personalizados"
    },
    hosts: {
      searchPlaceholder: "Buscar dominio, dirección IP o nota...",
      bannerTitle: "Hosts personalizados en ejecución",
      bannerDesc: "Inyecta asignaciones DNS locales en sing-box sin modificar el archivo hosts del sistema. Tiene prioridad sobre MagicDNS y FakeIP, y funciona en modo TUN y proxy del sistema.",
      actions: {
        add: "Añadir asignación",
        batchImport: "Importación masiva",
        copyText: "Copiar hosts"
      },
      empty: {
        title: "No hay hosts personalizados configurados",
        hint: "Asigna dominios internos (ej. gitlab.corp.local) a IPs de Tailscale, WireGuard o LAN sin tocar el archivo hosts del sistema."
      },
      modal: {
        addTitle: "Añadir asignación de host",
        editTitle: "Editar asignación de host",
        subtitle: "Se inyecta como servidor DNS hosts y resolutor de rutas de sing-box en tiempo de ejecución.",
        domainLabel: "Nombre de host",
        domainPlaceholder: "ej. gitlab.corp.local",
        ipsLabel: "Dirección(es) IP de destino",
        ipsPlaceholder: "ej. 100.64.0.12, fd7a:115c:a1e0::12",
        ipsHint: "Separa varias direcciones IPv4 o IPv6 con comas o espacios.",
        remarkLabel: "Nota (opcional)",
        remarkPlaceholder: "ej. GitLab de oficina vía Tailscale",
        enabledLabel: "Habilitar asignación"
      },
      importModal: {
        title: "Importación masiva de Hosts",
        subtitle: "Pega líneas en formato /etc/hosts estándar para combinarlas en tus asignaciones.",
        textLabel: "Entradas de Hosts",
        placeholder: "# Tailnet de oficina\n100.64.0.12 gitlab.corp.local git.corp.local # GitLab\n10.10.0.5   db.internal",
        hint: "Admite comentarios (#), varios nombres de host por línea y combinación de IPv4/IPv6 para dominios repetidos.",
        confirm: "Importar y combinar"
      },
      deleteModal: {
        title: "Eliminar asignación de host",
        subtitle: "Elimina esta asignación DNS en tiempo de ejecución de los ajustes de Singland.",
        confirmPrefix: "¿Seguro que quieres eliminar la asignación para ",
        confirmSuffix: "?"
      },
      errors: {
        domainInvalid: "Introduce un nombre de host exacto válido sin espacios, comodines ni protocolo",
        domainDuplicate: "Ya existe una asignación para este nombre de host",
        ipsRequired: "Introduce al menos una dirección IPv4 o IPv6"
      },
      notify: {
        saveFailedTitle: "No se pudieron guardar los hosts personalizados",
        importSuccessTitle: "Hosts personalizados importados",
        importSuccessBody: "Se importaron y combinaron {{count}} asignaciones de host."
      }
    }
  },
  updater: {
    badgeTooltip: "Actualización v{{version}} disponible",
    lastChecked: "Comprobado {{time}}",
    status: {
      upToDate: "Actualizado",
      ready: "Listo para instalar",
      error: "Error al comprobar"
    },
    actions: {
      checkForUpdates: "Buscar actualizaciones",
      updateToVersion: "Actualizar a v{{version}}",
      restartToVersion: "Reiniciar para v{{version}}",
      downloadingProgress: "Descargando {{percent}}%",
      downloadAndInstall: "Descargar e instalar",
      installAndRestart: "Instalar y reiniciar",
      downloading: "Descargando...",
      installing: "Instalando...",
      downloadOnGithub: "Descargar en GitHub",
      viewOnGithub: "Ver en GitHub",
      skipVersion: "Omitir esta versión",
      later: "Más tarde",
      retry: "Reintentar"
    },
    modal: {
      checkingTitle: "Buscando actualizaciones",
      checkingDesc: "Consultando GitHub Releases para comprobar la última versión de Singland...",
      upToDateTitle: "Estás al día",
      upToDateDesc: "Singland v{{version}} es la última versión disponible.",
      availableTitle: "Actualización disponible",
      downloadingTitle: "Descargando actualización",
      downloadingDesc: "Descargando y verificando el paquete de actualización desde GitHub...",
      readyTitle: "Actualización lista",
      readyDesc: "Actualización verificada y lista. Singland detendrá sing-box y se reiniciará para completar la instalación.",
      installingTitle: "Instalando actualización",
      installingDesc: "Deteniendo sing-box y aplicando la actualización...",
      errorTitle: "Error al buscar actualizaciones",
      errorFallback: "No se pudieron comprobar las actualizaciones desde GitHub. Revisa tu conexión e inténtalo de nuevo.",
      manualDownloadHint: "La instalación automática en la aplicación no está disponible para esta versión o formato de paquete. Puedes descargar el instalador directamente desde GitHub.",
      releaseNotes: "Notas de la versión",
      noReleaseNotes: "No se proporcionaron notas de la versión para este lanzamiento."
    },
    notify: {
      availableTitle: "Actualización de Singland disponible",
      availableBody: "La versión v{{version}} está disponible en GitHub.",
      readyTitle: "Actualización de Singland lista",
      readyBody: "La versión v{{version}} se ha descargado. Abre Singland para instalar y reiniciar."
    }
  },
  duration: {
    justNow: "hace menos de un minuto",
    minuteOne: "hace 1 minuto",
    minuteOther: "hace {{count}} minutos",
    hourOne: "hace 1 hora",
    hourOther: "hace {{count}} horas",
    dayOne: "hace 1 día",
    dayOther: "hace {{count}} días",
    monthOne: "hace 1 mes",
    monthOther: "hace {{count}} meses",
    longAgo: "hace mucho tiempo"
  }
};
