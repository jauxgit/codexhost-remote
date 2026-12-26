(function () {
  "use strict";

  var ui = window.CodexHostShellUI;
  if (!ui) {
    return;
  }

  var COPY = {
    "zh-CN": {
      pageTitle: "CodexHost — 选择启动方式",
      pageTitleRemote: "CodexHost Remote — 连接远程主机",
      title: "选择启动方式",
      titleRemote: "连接远程主机",
      brandName: "CodexHost",
      brandNameRemote: "CodexHost Remote",
      remoteOnlySubtitle: "轻量云端客户端：只连接远程主机，本机无需 Host 或 Node",
      modeLocal: "本机使用",
      modeRemote: "远程使用",
      remoteSubtitle: "本机仅作轻量窗口基座，不启动本机 Host 或 Agent",
      nativeBadge: "轻量",
      nativeTitle: "CodexHost 桌面端",
      nativeSummary: "独立低内存窗口，支持多 Agent 与扩展",
      desktopBadge: "官方",
      desktopTitle: "Codex Desktop",
      desktopSummary: "官方桌面界面，自动接入外部 Agent",
      desktopUnavailable: "未在本机检测到 Codex Desktop",
      webLabel: "Web 浏览器",
      webRunning: "运行中",
      webIdle: "任意设备",
      webSummary: "免装客户端，任意设备浏览器随时即用",
      webCopy: "复制链接",
      webCopying: "准备中…",
      webCopied: "已复制",
      webOpenedInfo: "已在系统默认浏览器中打开本机 Web。",
      webErrorPrefix: "无法启动或打开 Web：",
      webErrorFallback: "请稍后重试，或从系统托盘打开诊断控制台。",
      hubLabel: "Host",
      hubSub: "三端会话实时同步",
      rememberLabel: "记住本次选择",
      rememberRemoteOnlyLabel: "默认连接此主机",
      footnote: "系统托盘可随时切换窗口或完全退出",
      footnoteRemembered: "下次将直接打开，随时可在系统托盘切换",
      footnoteRemote: "本机不启动 Host，系统托盘可随时切换本机或远程",
      footnoteRemoteRemembered: "下次将直接连接所选远程主机，托盘可随时切换",
      footnoteRemoteOnly: "系统托盘可随时切换远程主机或退出 CodexHost Remote",
      footnoteRemoteOnlyRemembered: "下次启动将直接连接此远程主机",
      chooseErrorPrefix: "无法打开所选方式：",
      chooseErrorFallback: "请稍后重试，或从系统托盘打开诊断控制台。",
      reportIssue: "提交 Issue",
      remoteListTitle: "远程主机",
      remoteAddBtn: "添加远程主机",
      remoteRefreshAria: "刷新远程主机列表",
      remoteLoading: "正在读取远程主机列表…",
      remoteLoadRetry: "重试",
      remoteLoadErrorPrefix: "无法读取远程主机列表：",
      remoteLoadErrorFallback: "请稍后重试。",
      remoteEmptyTitle: "暂无远程主机",
      remoteEmptyDesc: "添加局域网、Tailscale、域名或配对链接后，本机将直接作为轻量窗口连接。",
      remoteFormAddTitle: "添加远程主机",
      remoteFormEditTitle: "编辑远程主机",
      remoteFormCloseAria: "关闭表单",
      remoteKindLabel: "连接方式",
      remoteKindUrl: "地址链接",
      remoteKindSsh: "SSH 隧道",
      remoteNameLabel: "名称",
      remoteNamePlaceholder: "Mac Studio",
      remoteUrlLabel: "远程地址或配对链接",
      remoteUrlPlaceholder: "https://host.example.com/#token=...",
      remoteUrlEditHint: "留空以保留原连接地址与凭据",
      remoteSshHostLabel: "主机或 SSH 别名",
      remoteSshHostPlaceholder: "192.168.1.50 或 my-cloud-box",
      remoteSshUserLabel: "用户名（可选）",
      remoteSshUserPlaceholder: "ubuntu",
      remoteSshPortLabel: "端口",
      remoteSshKeyLabel: "私钥路径（可选）",
      remoteSshKeyPlaceholder: "~/.ssh/id_ed25519",
      remoteSshAdvLabel: "高级选项",
      remoteSshAuthModeLabel: "认证方式",
      remoteSshAuthAuto: "自动",
      remoteSshAuthKey: "仅密钥",
      remoteSshAuthPassword: "密码",
      remoteSshDataDirLabel: "远端数据目录（可选）",
      remoteSshDataDirPlaceholder: "/home/user/.codexhost",
      remoteSshSecurityNote:
        "支持密钥或 ssh-agent 免密连接；密码或私钥口令可按需保存到本机系统安全凭据库。",
      remoteFormAuthLabel: "SSH 密码或私钥口令（可选）",
      remoteFormAuthHint: "仅在连接时使用；勾选下方选项可保存到本机系统安全凭据库",
      remoteFormAuthHintSaved: "已保存密码；留空则继续使用已保存的密码",
      remoteFormSavePasswordRequired: "请输入密码后再保存到凭据库",
      remoteSavePasswordLabel: "保存密码到本机安全凭据库",
      remoteRowSavePasswordLabel: "保存密码到本机安全凭据库（用于下次自动连接）",
      remoteSavedPasswordBadge: "已保存密码",
      remoteClearSavedPassword: "清除已保存密码",
      remoteClearingSavedPassword: "正在清除…",
      remoteClearSavedPasswordFailedPrefix: "无法清除已保存密码：",
      remoteSavedPasswordCleared: "已清除保存的密码",
      remoteAuthTargetHint: "上次连接需要 SSH 密码或私钥口令。输入后重试，或勾选保存以便下次自动连接。",
      remoteRowAuthLabel: "需要 SSH 密码或私钥口令（可保存到本机系统安全凭据库）",
      remoteRowAuthLabelTest: "需要 SSH 密码或私钥口令（仅用于本次测试，不会保存）",
      remoteRowAuthPlaceholder: "输入密码或口令",
      remoteRowAuthRetryConnect: "连接",
      remoteRowAuthRetryTest: "测试",
      remoteRowAuthCancel: "取消",
      remoteRowAuthRequiredMsg: "需要输入 SSH 密码或私钥口令",
      remoteRowAuthFailedMsg: "认证失败，请检查密码或密钥后重试",
      remoteCodexhostMissing: "远端主机未检测到 codexhost，请先在远端安装后再连接。",
      remoteFormTest: "测试连通性",
      remoteFormTesting: "测试中…",
      remoteFormCancel: "取消",
      remoteFormSave: "保存主机",
      remoteFormSaving: "保存中…",
      remoteNameRequired: "请输入远程主机名称",
      remoteUrlRequired: "请输入远程地址或配对链接",
      remoteUrlInvalid: "请输入有效的 http:// 或 https:// 地址",
      remoteSshHostRequired: "请输入主机地址或 SSH 别名",
      remoteSshHostInvalid: "主机地址格式无效（不能包含空白或以 - 开头）",
      remoteSshUserInvalid: "用户名格式无效（不能包含 @、空白或以 - 开头）",
      remoteSshPortInvalid: "端口需为 1–65535 之间的整数",
      remoteSshKeyInvalid: "私钥路径格式无效（不能以 - 开头）",
      remoteSshDataDirInvalid: "远端数据目录格式无效（请填写绝对路径，不要使用 ~）",
      remoteTestOk: function (latencyMs) {
        return typeof latencyMs === "number" && latencyMs >= 0
          ? "可达 " + Math.round(latencyMs) + " ms"
          : "可达";
      },
      remoteTestFailed: "无法连通",
      remoteConnect: "连接",
      remoteConnecting: "连接中…",
      remoteTest: "测试",
      remoteTesting: "测试中",
      remoteEditAria: function (name) {
        return "编辑 " + name;
      },
      remoteDeleteAria: function (name) {
        return "删除 " + name;
      },
      remoteDeleteConfirm: "确认删除",
      remoteDeleteCancel: "取消",
      remoteCurrentBadge: "上次使用",
      remoteSourcePeer: "已发现",
      remoteUnsupportedBadge: "暂不支持",
      remoteUnsupportedFallback: "该远程配置暂不可用，请检查配置或改用其他连接方式",
      remoteConnectErrorPrefix: "无法连接远程主机：",
      remoteSaveErrorPrefix: "保存失败：",
      remoteDeleteErrorPrefix: "删除失败：",
      remoteTransport: {
        direct: "直连",
        tailscale: "Tailscale",
        lan: "局域网",
        relay: "Relay",
        "relay-v2": "Relay v2",
        ssh: "SSH",
      },
      updateAvailableTitle: function (version) {
        return "发现新版本 v" + version;
      },
      updateSize: function (size) {
        return "更新包 " + size;
      },
      updateReadyHint: "立即更新以获取最新修复",
      updateInstall: "立即更新",
      updateInstalling: "正在更新…",
      updateDownloading: "正在下载并校验更新包…",
      updateRestartingLabel: "正在重启…",
      updateRestarting: "更新已就绪，正在重启…",
      updateManualTitle: "更新已下载",
      updateManualHint: "请手动完成安装。",
      updateRetry: "重试",
      updateErrorPrefix: "更新失败：",
      updateErrorFallback: "请稍后重试。",
      updateDismissAria: "关闭更新提示",
      previewUpdateAvailable: "模拟新版本",
      previewNotice: function (surfaceLabel) {
        return "离线预览模式：已模拟选择「" + surfaceLabel + "」（未连接桌面壳）。";
      },
      previewRemoteConnectNotice: function (name) {
        return "离线预览模式：已模拟连接远程主机「" + name + "」（未连接桌面壳）。";
      },
      previewErrorSample: "示例错误：无法启动所选界面（离线预览模拟）。",
      previewRemoteErrorSample: "示例错误：远端连接超时或凭据已失效（离线预览模拟）。",
      previewTestFailSample: "连接超时（5000 ms）",
      previewLabel: "预览",
      previewDesktopInstalled: "已安装 Codex Desktop",
      previewDesktopMissing: "未检测到 Codex Desktop",
      previewTargetsLoaded: "示例主机",
      previewTargetsEmpty: "空列表",
      previewSshAuth: "模拟 SSH 需密码",
      previewFail: "模拟失败",
      previewThemeAuto: "跟随系统",
      previewThemeLight: "浅色",
      previewThemeDark: "深色",
      previewEditionFull: "完整版",
      previewEditionRemote: "轻量远程版",
    },
    en: {
      pageTitle: "CodexHost — Choose how to start",
      pageTitleRemote: "CodexHost Remote — Connect to a Remote Host",
      title: "Choose how to start",
      titleRemote: "Connect to a remote host",
      brandName: "CodexHost",
      brandNameRemote: "CodexHost Remote",
      remoteOnlySubtitle:
        "Lightweight cloud client: connects to remote hosts only; no local Host or Node",
      modeLocal: "Use Locally",
      modeRemote: "Connect Remotely",
      remoteSubtitle: "Lightweight window only—no local Host or Agents run here",
      nativeBadge: "Lightweight",
      nativeTitle: "CodexHost Desktop",
      nativeSummary: "Low-memory native window for all Agents",
      desktopBadge: "Official",
      desktopTitle: "Codex Desktop",
      desktopSummary: "Official desktop UI with external Agents",
      desktopUnavailable: "Codex Desktop was not detected on this device",
      webLabel: "Web Browser",
      webRunning: "Running",
      webIdle: "Any Device",
      webSummary: "Zero install, open in any browser anywhere",
      webCopy: "Copy URL",
      webCopying: "Starting…",
      webCopied: "Copied",
      webOpenedInfo: "Opened local Web in your default browser.",
      webErrorPrefix: "Could not open Web: ",
      webErrorFallback: "Please try again or open diagnostics from the system tray.",
      hubLabel: "Host",
      hubSub: "Live 3-client session sync",
      rememberLabel: "Remember this choice",
      rememberRemoteOnlyLabel: "Connect to this host by default",
      footnote: "Switch windows or quit anytime from the system tray",
      footnoteRemembered: "Opens directly next time; switch anytime from the system tray",
      footnoteRemote: "Local Host stays off; switch anytime from the system tray",
      footnoteRemoteRemembered:
        "Connects directly to your chosen host next time; switch anytime from the tray",
      footnoteRemoteOnly:
        "Switch remote hosts or quit CodexHost Remote anytime from the system tray",
      footnoteRemoteOnlyRemembered:
        "Next launch connects directly to this remote host",
      chooseErrorPrefix: "Could not open selection: ",
      chooseErrorFallback: "Please try again or open the diagnostic console from the system tray.",
      reportIssue: "Report Issue",
      remoteListTitle: "Remote Hosts",
      remoteAddBtn: "Add Remote Host",
      remoteRefreshAria: "Refresh remote hosts",
      remoteLoading: "Loading remote hosts…",
      remoteLoadRetry: "Retry",
      remoteLoadErrorPrefix: "Could not load remote hosts: ",
      remoteLoadErrorFallback: "Please try again.",
      remoteEmptyTitle: "No remote hosts",
      remoteEmptyDesc: "Add a LAN, Tailscale, domain, or pairing link to connect directly.",
      remoteFormAddTitle: "Add Remote Host",
      remoteFormEditTitle: "Edit Remote Host",
      remoteFormCloseAria: "Close form",
      remoteKindLabel: "Connection type",
      remoteKindUrl: "URL / Relay",
      remoteKindSsh: "SSH Tunnel",
      remoteNameLabel: "Name",
      remoteNamePlaceholder: "Mac Studio",
      remoteUrlLabel: "Address or pairing link",
      remoteUrlPlaceholder: "https://host.example.com/#token=...",
      remoteUrlEditHint: "Leave blank to keep existing address and credentials",
      remoteSshHostLabel: "Host or SSH alias",
      remoteSshHostPlaceholder: "192.168.1.50 or my-cloud-box",
      remoteSshUserLabel: "Username (optional)",
      remoteSshUserPlaceholder: "ubuntu",
      remoteSshPortLabel: "Port",
      remoteSshKeyLabel: "Private key path (optional)",
      remoteSshKeyPlaceholder: "~/.ssh/id_ed25519",
      remoteSshAdvLabel: "Advanced options",
      remoteSshAuthModeLabel: "Authentication",
      remoteSshAuthAuto: "Auto",
      remoteSshAuthKey: "Key only",
      remoteSshAuthPassword: "Password",
      remoteSshDataDirLabel: "Remote data directory (optional)",
      remoteSshDataDirPlaceholder: "/home/user/.codexhost",
      remoteSshSecurityNote:
        "Supports SSH keys and ssh-agent. Passwords or key passphrases can be saved to this computer's system credential store when you choose.",
      remoteFormAuthLabel: "SSH password or key passphrase (optional)",
      remoteFormAuthHint:
        "Used for this connection; check below to save it in the system credential store",
      remoteFormAuthHintSaved: "Password saved; leave blank to keep using the saved password",
      remoteFormSavePasswordRequired: "Enter a password before saving it",
      remoteSavePasswordLabel: "Save password in the system credential store",
      remoteRowSavePasswordLabel:
        "Save password in the system credential store (used for automatic connections)",
      remoteSavedPasswordBadge: "Password saved",
      remoteClearSavedPassword: "Clear saved password",
      remoteClearingSavedPassword: "Clearing…",
      remoteClearSavedPasswordFailedPrefix: "Could not clear the saved password: ",
      remoteSavedPasswordCleared: "Saved password cleared",
      remoteAuthTargetHint:
        "The last connection needed an SSH password or key passphrase. Enter it to retry, or save it for automatic connections.",
      remoteRowAuthLabel:
        "SSH password or key passphrase (can be saved in the system credential store)",
      remoteRowAuthLabelTest:
        "SSH password or key passphrase (used only for this test, not saved)",
      remoteRowAuthPlaceholder: "Enter password or passphrase",
      remoteRowAuthRetryConnect: "Connect",
      remoteRowAuthRetryTest: "Test",
      remoteRowAuthCancel: "Cancel",
      remoteRowAuthRequiredMsg: "SSH password or key passphrase required",
      remoteRowAuthFailedMsg: "Authentication failed. Check your password or key and try again.",
      remoteCodexhostMissing: "codexhost was not found on the remote host. Install it there first.",
      remoteFormTest: "Test connection",
      remoteFormTesting: "Testing…",
      remoteFormCancel: "Cancel",
      remoteFormSave: "Save host",
      remoteFormSaving: "Saving…",
      remoteNameRequired: "Enter a host name",
      remoteUrlRequired: "Enter a remote address or pairing link",
      remoteUrlInvalid: "Enter a valid http:// or https:// address",
      remoteSshHostRequired: "Enter a host or SSH alias",
      remoteSshHostInvalid: "Invalid host (cannot contain spaces or start with -)",
      remoteSshUserInvalid: "Invalid username (cannot contain @, spaces, or start with -)",
      remoteSshPortInvalid: "Port must be an integer between 1 and 65535",
      remoteSshKeyInvalid: "Invalid private key path (cannot start with -)",
      remoteSshDataDirInvalid: "Invalid remote data directory (use an absolute path without ~)",
      remoteTestOk: function (latencyMs) {
        return typeof latencyMs === "number" && latencyMs >= 0
          ? "Reachable " + Math.round(latencyMs) + " ms"
          : "Reachable";
      },
      remoteTestFailed: "Unreachable",
      remoteConnect: "Connect",
      remoteConnecting: "Connecting…",
      remoteTest: "Test",
      remoteTesting: "Testing",
      remoteEditAria: function (name) {
        return "Edit " + name;
      },
      remoteDeleteAria: function (name) {
        return "Delete " + name;
      },
      remoteDeleteConfirm: "Confirm",
      remoteDeleteCancel: "Cancel",
      remoteCurrentBadge: "Last used",
      remoteSourcePeer: "Discovered",
      remoteUnsupportedBadge: "Unsupported",
      remoteUnsupportedFallback:
        "This remote target configuration is unavailable; check its settings or use another host",
      remoteConnectErrorPrefix: "Could not connect to remote host: ",
      remoteSaveErrorPrefix: "Could not save host: ",
      remoteDeleteErrorPrefix: "Could not delete host: ",
      remoteTransport: {
        direct: "Direct",
        tailscale: "Tailscale",
        lan: "LAN",
        relay: "Relay",
        "relay-v2": "Relay v2",
        ssh: "SSH",
      },
      updateAvailableTitle: function (version) {
        return "Update v" + version + " available";
      },
      updateSize: function (size) {
        return "Update " + size;
      },
      updateReadyHint: "Install now to get the latest fixes",
      updateInstall: "Update now",
      updateInstalling: "Updating…",
      updateDownloading: "Downloading and verifying the update…",
      updateRestartingLabel: "Restarting…",
      updateRestarting: "Update ready. Restarting…",
      updateManualTitle: "Update downloaded",
      updateManualHint: "Finish the installation manually.",
      updateRetry: "Retry",
      updateErrorPrefix: "Update failed: ",
      updateErrorFallback: "Please try again later.",
      updateDismissAria: "Dismiss update notice",
      previewUpdateAvailable: "Fake update",
      previewNotice: function (surfaceLabel) {
        return (
          'Offline preview: simulated selecting "' +
          surfaceLabel +
          '" (desktop shell bridge not connected).'
        );
      },
      previewRemoteConnectNotice: function (name) {
        return (
          'Offline preview: simulated connecting to "' +
          name +
          '" (desktop shell bridge not connected).'
        );
      },
      previewErrorSample: "Sample error: failed to launch surface (offline preview).",
      previewRemoteErrorSample:
        "Sample error: remote host timed out or credentials expired (offline preview).",
      previewTestFailSample: "Connection timed out (5000 ms)",
      previewLabel: "Preview",
      previewDesktopInstalled: "Desktop installed",
      previewDesktopMissing: "Desktop missing",
      previewTargetsLoaded: "Sample hosts",
      previewTargetsEmpty: "Empty list",
      previewSshAuth: "SSH auth prompt",
      previewFail: "Simulate error",
      previewThemeAuto: "System",
      previewThemeLight: "Light",
      previewThemeDark: "Dark",
      previewEditionFull: "Full",
      previewEditionRemote: "Remote",
    },
  };

  function setText(el, text) {
    if (el) {
      el.textContent = text;
    }
  }

  function prefersReducedMotion() {
    return (
      typeof window.matchMedia === "function" &&
      window.matchMedia("(prefers-reduced-motion: reduce)").matches
    );
  }

  var params = ui.getSearchParams();
  var initialRemoteOnly = params.get("edition") === "remote";
  var initialMode =
    params.get("mode") === "remote" || initialRemoteOnly ? "remote" : "local";
  var previewTargetsStore = [
    {
      id: "saved:mac-studio",
      kind: "url",
      name: "Mac Studio",
      displayOrigin: "https://studio.tailnet.ts.net",
      transportKind: "tailscale",
      source: "saved",
      supported: true,
      unsupportedReason: null,
      deletable: true,
    },
    {
      id: "peer:office-relay",
      kind: "url",
      name: "Office Workstation",
      displayOrigin: "https://relay.codexhost.dev/r/office",
      transportKind: "relay-v2",
      source: "peer",
      supported: true,
      unsupportedReason: null,
      deletable: false,
    },
    {
      id: "saved:cloud-ssh",
      kind: "ssh",
      name: "Cloud Dev (SSH)",
      displayOrigin: "ubuntu@10.20.0.8:22",
      transportKind: "ssh",
      source: "saved",
      supported: true,
      unsupportedReason: null,
      deletable: true,
      hasSavedPassword: true,
      ssh: {
        host: "10.20.0.8",
        port: 22,
        user: "ubuntu",
        identityFile: "~/.ssh/id_ed25519",
        authMode: "auto",
        remoteDataDir: "/home/ubuntu/.codexhost",
      },
    },
    {
      id: "peer:ssh-gpu",
      kind: "ssh",
      name: "GPU Lab (SSH)",
      displayOrigin: "research@gpu-lab:2222",
      transportKind: "ssh",
      source: "peer",
      supported: true,
      unsupportedReason: null,
      deletable: false,
      hasSavedPassword: false,
      ssh: {
        host: "gpu-lab",
        port: 2222,
        user: "research",
        authMode: "key",
      },
    },
    {
      id: "saved:lan-mini",
      kind: "url",
      name: "Home Mac mini",
      displayOrigin: "http://192.168.1.28:4400",
      transportKind: "lan",
      source: "saved",
      supported: true,
      unsupportedReason: null,
      deletable: true,
    },
  ];
  var previewNextId = 1;

  var state = {
    locale: ui.detectInitialLocale(),
    localeLockedByUser: ui.getQueryLocale() !== null,
    version: "",
    platform: "",
    codexDesktopInstalled: params.get("installed") !== "false",
    rememberChoice: params.get("remember") === "1" || params.get("remember") === "true",
    startupMode: initialMode,
    modeLockedByUser: params.get("mode") === "remote" || params.get("mode") === "local",
    remoteTargetId: null,
    submittingSurface: null,
    submittingTargetId: null,
    lastAttemptedSurface: "",
    webRunning: false,
    webUrl: "",
    webLoginUrl: "",
    webBusy: null,
    webCopied: false,
    remoteTargets: [],
    remoteTargetsLoaded: false,
    remoteTargetsLoading: false,
    remoteLoadError: "",
    remoteTestResults: {},
    testingTargetId: null,
    deletingTargetId: null,
    confirmDeleteId: null,
    sshAuthTargetId: null,
    sshAuthAction: "connect",
    sshAuthPassword: "",
    sshAuthError: "",
    sshAuthHint: "",
    sshAuthSavePassword: false,
    pendingSshAuthTargetId: null,
    clearingPasswordTargetId: null,
    remoteFormOpen: false,
    remoteFormEditId: null,
    remoteFormKind: "url",
    remoteFormName: "",
    remoteFormUrl: "",
    remoteFormSshHost: "",
    remoteFormSshUser: "",
    remoteFormSshPort: "22",
    remoteFormSshKey: "",
    remoteFormSshAuthMode: "auto",
    remoteFormSshDataDir: "",
    remoteFormAdvOpen: false,
    remoteFormAuthRequired: false,
    remoteFormHasSavedPassword: false,
    remoteFormSavePassword: false,
    remoteFormPassword: "",
    remoteFormTesting: false,
    remoteFormSaving: false,
    remoteFormFeedbackKind: null,
    remoteFormFeedback: "",
    feedbackKind: null,
    feedbackMessage: "",
    feedbackErrorDetail: "",
    previewTheme: ui.applyThemeFromQuery(),
    previewSimulateError: params.get("error") === "1" || params.get("error") === "true",
    previewEmptyRemote: params.get("empty") === "1" || params.get("empty") === "true",
    previewSshAuthRequired: params.get("sshAuth") === "1" || params.get("sshAuth") === "true",
    previewUpdate: params.get("update") === "1" || params.get("update") === "true",
    remoteOnlyEdition: initialRemoteOnly,
    updateInfo: null,
    updateState: "idle",
    updateMessage: "",
    updateDismissed: false,
    hovered: -1,
  };
  var copiedTimer = null;
  var formComposing = false;

  var els = {
    langToggle: document.getElementById("lang-toggle"),
    title: document.getElementById("onboarding-title"),
    brandName: document.getElementById("brand-name"),
    modeSwitchWrap: document.getElementById("mode-switch-wrap"),
    modeSwitch: document.getElementById("mode-switch"),
    modeTabLocal: document.getElementById("mode-tab-local"),
    modeTabLocalLabel: document.getElementById("mode-tab-local-label"),
    modeTabRemote: document.getElementById("mode-tab-remote"),
    modeTabRemoteLabel: document.getElementById("mode-tab-remote-label"),
    modeSubtitle: document.getElementById("mode-subtitle"),
    localPanel: document.getElementById("local-panel"),
    remotePanel: document.getElementById("remote-panel"),
    remoteListTitle: document.getElementById("remote-list-title"),
    remoteListCount: document.getElementById("remote-list-count"),
    remoteRefreshBtn: document.getElementById("remote-refresh-btn"),
    remoteRefreshIcon: document.getElementById("remote-refresh-icon"),
    remoteRefreshSpinner: document.getElementById("remote-refresh-spinner"),
    remoteAddBtn: document.getElementById("remote-add-btn"),
    remoteAddLabel: document.getElementById("remote-add-label"),
    remoteFormCard: document.getElementById("remote-form-card"),
    remoteFormTitle: document.getElementById("remote-form-title"),
    remoteFormClose: document.getElementById("remote-form-close"),
    remoteForm: document.getElementById("remote-form"),
    remoteKindLabel: document.getElementById("remote-kind-label"),
    remoteKindSwitch: document.getElementById("remote-kind-switch"),
    remoteKindUrl: document.getElementById("remote-kind-url"),
    remoteKindSsh: document.getElementById("remote-kind-ssh"),
    remoteNameLabel: document.getElementById("remote-name-label"),
    remoteNameInput: document.getElementById("remote-name-input"),
    remoteUrlFields: document.getElementById("remote-url-fields"),
    remoteUrlLabel: document.getElementById("remote-url-label"),
    remoteUrlInput: document.getElementById("remote-url-input"),
    remoteUrlHint: document.getElementById("remote-url-hint"),
    remoteSshFields: document.getElementById("remote-ssh-fields"),
    remoteSshHostLabel: document.getElementById("remote-ssh-host-label"),
    remoteSshHostInput: document.getElementById("remote-ssh-host-input"),
    remoteSshUserLabel: document.getElementById("remote-ssh-user-label"),
    remoteSshUserInput: document.getElementById("remote-ssh-user-input"),
    remoteSshPortLabel: document.getElementById("remote-ssh-port-label"),
    remoteSshPortInput: document.getElementById("remote-ssh-port-input"),
    remoteSshKeyLabel: document.getElementById("remote-ssh-key-label"),
    remoteSshKeyInput: document.getElementById("remote-ssh-key-input"),
    remoteSshAdvToggle: document.getElementById("remote-ssh-adv-toggle"),
    remoteSshAdvLabel: document.getElementById("remote-ssh-adv-label"),
    remoteSshAdvPanel: document.getElementById("remote-ssh-adv-panel"),
    remoteSshAuthModeLabel: document.getElementById("remote-ssh-auth-mode-label"),
    remoteSshAuthModeSwitch: document.getElementById("remote-ssh-auth-mode-switch"),
    remoteSshAuthAuto: document.getElementById("remote-ssh-auth-auto"),
    remoteSshAuthKey: document.getElementById("remote-ssh-auth-key"),
    remoteSshAuthPassword: document.getElementById("remote-ssh-auth-password"),
    remoteSshDataDirLabel: document.getElementById("remote-ssh-datadir-label"),
    remoteSshDataDirInput: document.getElementById("remote-ssh-datadir-input"),
    remoteSshSecurityNote: document.getElementById("remote-ssh-security-note"),
    remoteFormAuthBox: document.getElementById("remote-form-auth-box"),
    remoteFormAuthLabel: document.getElementById("remote-form-auth-label"),
    remoteFormAuthInput: document.getElementById("remote-form-auth-input"),
    remoteFormAuthHint: document.getElementById("remote-form-auth-hint"),
    remoteFormSavedPassword: document.getElementById("remote-form-saved-password"),
    remoteFormSavedPasswordText: document.getElementById("remote-form-saved-password-text"),
    remoteFormClearPasswordBtn: document.getElementById("remote-form-clear-password-btn"),
    remoteFormClearPasswordLabel: document.getElementById("remote-form-clear-password-label"),
    remoteFormSavePassword: document.getElementById("remote-form-save-password"),
    remoteFormSavePasswordLabel: document.getElementById("remote-form-save-password-label"),
    remoteFormFeedback: document.getElementById("remote-form-feedback"),
    remoteFormTestBtn: document.getElementById("remote-form-test-btn"),
    remoteFormTestSpinner: document.getElementById("remote-form-test-spinner"),
    remoteFormTestLabel: document.getElementById("remote-form-test-label"),
    remoteFormCancelBtn: document.getElementById("remote-form-cancel-btn"),
    remoteFormCancelLabel: document.getElementById("remote-form-cancel-label"),
    remoteFormSaveBtn: document.getElementById("remote-form-save-btn"),
    remoteFormSaveSpinner: document.getElementById("remote-form-save-spinner"),
    remoteFormSaveLabel: document.getElementById("remote-form-save-label"),
    remoteLoadingState: document.getElementById("remote-loading-state"),
    remoteLoadingText: document.getElementById("remote-loading-text"),
    remoteLoadErrorState: document.getElementById("remote-load-error-state"),
    remoteLoadErrorText: document.getElementById("remote-load-error-text"),
    remoteLoadRetryBtn: document.getElementById("remote-load-retry-btn"),
    remoteLoadRetryLabel: document.getElementById("remote-load-retry-label"),
    remoteEmptyState: document.getElementById("remote-empty-state"),
    remoteEmptyTitle: document.getElementById("remote-empty-title"),
    remoteEmptyDesc: document.getElementById("remote-empty-desc"),
    remoteEmptyAddBtn: document.getElementById("remote-empty-add-btn"),
    remoteEmptyAddLabel: document.getElementById("remote-empty-add-label"),
    remoteTargetsList: document.getElementById("remote-targets-list"),
    nativeCard: document.getElementById("card-native-shell"),
    nativeBadge: document.getElementById("native-badge"),
    nativeTitle: document.getElementById("native-title"),
    nativeSummary: document.getElementById("native-summary"),
    nativeSpinner: document.getElementById("native-spinner"),
    nativeArrow: document.getElementById("native-arrow"),
    desktopCard: document.getElementById("card-codex-desktop"),
    desktopBadge: document.getElementById("desktop-badge"),
    desktopTitle: document.getElementById("desktop-title"),
    desktopSummary: document.getElementById("desktop-summary"),
    desktopUnavailable: document.getElementById("desktop-unavailable"),
    desktopUnavailableText: document.getElementById("desktop-unavailable-text"),
    desktopSpinner: document.getElementById("desktop-spinner"),
    desktopArrow: document.getElementById("desktop-arrow"),
    webCard: document.getElementById("card-web-browser"),
    webLabel: document.getElementById("web-access-label"),
    webStatus: document.getElementById("web-access-status"),
    webSummary: document.getElementById("web-summary"),
    webCopyBtn: document.getElementById("web-copy-btn"),
    webCopySpinner: document.getElementById("web-copy-spinner"),
    webCopyIcon: document.getElementById("web-copy-icon"),
    webCopiedIcon: document.getElementById("web-copied-icon"),
    webCopyLabel: document.getElementById("web-copy-label"),
    webOpenSpinner: document.getElementById("web-open-spinner"),
    webOpenArrow: document.getElementById("web-open-arrow"),
    hubLabel: document.getElementById("hub-label"),
    hubSub: document.getElementById("hub-sub"),
    syncHub: document.getElementById("sync-hub"),
    feedbackBanner: document.getElementById("feedback-banner"),
    feedbackIconError: document.getElementById("feedback-icon-error"),
    feedbackIconInfo: document.getElementById("feedback-icon-info"),
    feedbackText: document.getElementById("feedback-text"),
    feedbackIssueLink: document.getElementById("feedback-issue-link"),
    feedbackIssueLabel: document.getElementById("feedback-issue-label"),
    rememberToggle: document.getElementById("remember-choice-toggle"),
    rememberLabel: document.getElementById("remember-choice-label"),
    footnoteText: document.getElementById("onboarding-footnote-text"),
    updateBanner: document.getElementById("update-banner"),
    updateBannerTitle: document.getElementById("update-banner-title"),
    updateBannerDetail: document.getElementById("update-banner-detail"),
    updateInstallBtn: document.getElementById("update-install-btn"),
    updateInstallSpinner: document.getElementById("update-install-spinner"),
    updateInstallLabel: document.getElementById("update-install-label"),
    updateDismissBtn: document.getElementById("update-dismiss-btn"),
    previewBar: document.getElementById("preview-bar"),
  };

  function getCopy() {
    return COPY[state.locale] || COPY["zh-CN"];
  }

  /* ---------------- Downward Converging Sync Beam Animation ---------------- */
  var cards = [els.nativeCard, els.desktopCard, els.webCard];
  var tracks = [0, 1, 2].map(function (i) {
    return document.getElementById("bt-" + i);
  });
  var hovers = [0, 1, 2].map(function (i) {
    return document.getElementById("bh-" + i);
  });
  var glows = [0, 1, 2].map(function (i) {
    return document.getElementById("bgl-" + i);
  });
  var cores = [0, 1, 2].map(function (i) {
    return document.getElementById("bco-" + i);
  });
  var grads = [0, 1, 2].map(function (i) {
    return document.getElementById("bg-" + i);
  });
  var lens = [80, 54, 80];

  function layoutBeams() {
    var band = document.getElementById("beam-band");
    var grid = document.getElementById("cards-grid");
    if (!band || !grid) {
      return;
    }
    var W = band.offsetWidth;
    var H = band.offsetHeight;
    if (!W || !H) {
      return;
    }
    var gr = grid.getBoundingClientRect();
    var cx = W / 2;
    var hubOff = [-20, 0, 20];
    for (var i = 0; i < 3; i += 1) {
      if (!cards[i] || !tracks[i]) {
        continue;
      }
      var r = cards[i].getBoundingClientRect();
      var xCard = r.left - gr.left + r.width / 2;
      var xHub = cx + hubOff[i];
      var d =
        i === 1
          ? "M " + xHub + " " + H + " L " + (xCard + 0.05) + " 0"
          : "M " +
            xHub +
            " " +
            H +
            " C " +
            xHub +
            " " +
            H * 0.48 +
            ", " +
            xCard +
            " " +
            H * 0.52 +
            ", " +
            xCard +
            " 0";
      tracks[i].setAttribute("d", d);
      hovers[i].setAttribute("d", d);
      glows[i].setAttribute("d", d);
      cores[i].setAttribute("d", d);
      lens[i] = tracks[i].getTotalLength() || 60;
      var pt = document.getElementById("bp-" + i);
      var rp = document.getElementById("br-" + i);
      if (pt) {
        pt.setAttribute("cx", String(xCard));
        pt.setAttribute("cy", "0");
      }
      if (rp) {
        rp.setAttribute("cx", String(xCard));
        rp.setAttribute("cy", "0");
      }
    }
  }

  function setBeam(i, tailF, headF, op) {
    var g = glows[i];
    var c = cores[i];
    var gr = grads[i];
    var tr = tracks[i];
    var L = lens[i];
    if (!g || !c || !gr || !tr) {
      return;
    }
    if (op <= 0.01 || Math.abs(headF - tailF) < 0.01) {
      g.style.opacity = "0";
      c.style.opacity = "0";
      return;
    }
    var p1 = tr.getPointAtLength(Math.max(0, Math.min(1, tailF)) * L);
    var p2 = tr.getPointAtLength(Math.max(0, Math.min(1, headF)) * L);
    gr.setAttribute("x1", String(p1.x));
    gr.setAttribute("y1", String(p1.y));
    gr.setAttribute("x2", String(p2.x));
    gr.setAttribute("y2", String(p2.y));
    var a = Math.min(tailF, headF) * L;
    var b = Math.max(tailF, headF) * L;
    var dash = Math.max(1, b - a) + " " + (L + 40);
    g.setAttribute("stroke-dasharray", dash);
    g.setAttribute("stroke-dashoffset", String(-a));
    g.style.opacity = String(op * 0.62);
    c.setAttribute("stroke-dasharray", dash);
    c.setAttribute("stroke-dashoffset", String(-a));
    c.style.opacity = String(op);
  }

  function setRip(i, p) {
    var rp = document.getElementById("br-" + i);
    if (!rp) {
      return;
    }
    if (p <= 0 || p >= 1) {
      rp.style.opacity = "0";
      return;
    }
    rp.setAttribute("r", String(3.2 + p * 8.5));
    rp.style.opacity = String((1 - p) * 0.72);
  }

  function pulseHub() {
    if (!els.syncHub) {
      return;
    }
    els.syncHub.classList.add("is-pulsing");
    window.setTimeout(function () {
      if (els.syncHub) {
        els.syncHub.classList.remove("is-pulsing");
      }
    }, 360);
  }

  function flashCard(i) {
    if (!cards[i]) {
      return;
    }
    cards[i].classList.add("is-synced");
    window.setTimeout(function () {
      if (cards[i]) {
        cards[i].classList.remove("is-synced");
      }
    }, 420);
  }

  var wave = {
    active: false,
    mode: "broadcast",
    src: 0,
    start: 0,
    dur: 1550,
    pulsed: false,
    hit: [false, false, false],
  };
  var nextAuto = performance.now() + 900;
  var cycle = 0;

  function startBroadcast() {
    wave = {
      active: true,
      mode: "broadcast",
      src: -1,
      start: performance.now(),
      dur: 1450,
      pulsed: false,
      hit: [false, false, false],
    };
    nextAuto = performance.now() + 2500;
  }

  function startRelay(src) {
    wave = {
      active: true,
      mode: "relay",
      src: src,
      start: performance.now(),
      dur: 1650,
      pulsed: false,
      hit: [false, false, false],
    };
    nextAuto = performance.now() + 2700;
  }

  function easeInOutCubic(x) {
    return x < 0.5 ? 4 * x * x * x : 1 - Math.pow(-2 * x + 2, 3) / 2;
  }

  var beamRafId = null;

  function isPageHidden() {
    return (
      Boolean(document.hidden) ||
      Boolean(window.__codexhostWindowHidden) ||
      Boolean(
        document.documentElement &&
        document.documentElement.hasAttribute("data-codexhost-window-hidden"),
      )
    );
  }

  function stopBeamLoop() {
    if (beamRafId !== null) {
      window.cancelAnimationFrame(beamRafId);
      beamRafId = null;
    }
  }

  function startBeamLoop() {
    if (
      beamRafId !== null ||
      prefersReducedMotion() ||
      isPageHidden() ||
      state.startupMode !== "local"
    ) {
      return;
    }
    beamRafId = window.requestAnimationFrame(tickBeams);
  }

  function syncBeamVisibility() {
    if (isPageHidden() || state.startupMode !== "local") {
      stopBeamLoop();
    } else {
      nextAuto = Math.max(nextAuto, performance.now() + 250);
      startBeamLoop();
    }
  }

  function tickBeams() {
    beamRafId = null;
    if (prefersReducedMotion() || isPageHidden()) {
      return;
    }
    var now = performance.now();
    if (!wave.active && now >= nextAuto) {
      if (cycle % 2 === 0) {
        startBroadcast();
      } else {
        startRelay(Math.floor(cycle / 2) % 3);
      }
      cycle += 1;
    }
    if (wave.active) {
      var p = (now - wave.start) / wave.dur;
      if (p >= 1) {
        wave.active = false;
        for (var k = 0; k < 3; k += 1) {
          setBeam(k, 0, 0, 0);
          setRip(k, 0);
        }
      } else if (wave.mode === "broadcast") {
        if (!wave.pulsed) {
          wave.pulsed = true;
          pulseHub();
        }
        var pb = easeInOutCubic(Math.min(1, p / 0.78));
        var fadeB = p < 0.08 ? p / 0.08 : p > 0.74 ? Math.max(0, (0.86 - p) / 0.12) : 1;
        for (var b = 0; b < 3; b += 1) {
          if (p <= 0.86) {
            setBeam(b, Math.max(0, pb - 0.38), pb, fadeB);
          } else {
            setBeam(b, 0, 0, 0);
          }
          if (p >= 0.72 && !wave.hit[b]) {
            wave.hit[b] = true;
            flashCard(b);
          }
          if (p >= 0.68) {
            setRip(b, Math.min(1, (p - 0.68) / 0.32));
          }
        }
      } else {
        if (p <= 0.44) {
          var pin = easeInOutCubic(Math.min(1, p / 0.41));
          var hd = 1 - pin;
          var tl = Math.min(1, hd + 0.36);
          setBeam(wave.src, tl, hd, p < 0.06 ? p / 0.06 : p > 0.39 ? (0.44 - p) / 0.05 : 1);
          for (var o = 0; o < 3; o += 1) {
            if (o !== wave.src) {
              setBeam(o, 0, 0, 0);
            }
          }
        }
        if (p >= 0.39 && !wave.pulsed) {
          wave.pulsed = true;
          pulseHub();
        }
        if (p >= 0.44) {
          var poutR = (p - 0.44) / 0.44;
          var pout = easeInOutCubic(Math.min(1, Math.max(0, poutR)));
          var fOut =
            poutR < 0.08 ? poutR / 0.08 : poutR > 0.85 ? Math.max(0, (1 - poutR) / 0.15) : 1;
          setBeam(wave.src, 0, 0, 0);
          for (var j = 0; j < 3; j += 1) {
            if (j === wave.src) {
              continue;
            }
            if (poutR <= 1) {
              setBeam(j, Math.max(0, pout - 0.36), pout, fOut);
            } else {
              setBeam(j, 0, 0, 0);
            }
            if (poutR >= 0.85 && !wave.hit[j]) {
              wave.hit[j] = true;
              flashCard(j);
            }
            if (poutR >= 0.8) {
              setRip(j, Math.min(1, (poutR - 0.8) / 0.4));
            }
          }
        }
      }
    }
    startBeamLoop();
  }

  function syncHover() {
    for (var i = 0; i < 3; i += 1) {
      var st = state.hovered === -1 ? "idle" : state.hovered === i ? "active" : "peer";
      if (hovers[i]) {
        hovers[i].setAttribute("data-state", st);
      }
      var pt = document.getElementById("bp-" + i);
      if (pt) {
        pt.setAttribute("data-state", st);
      }
    }
  }

  function isGlobalBusy() {
    return (
      state.submittingSurface !== null ||
      state.submittingTargetId !== null ||
      state.remoteFormSaving
    );
  }

  function createSvgIcon(paths, viewBox, strokeWidth) {
    var ns = "http://www.w3.org/2000/svg";
    var svg = document.createElementNS(ns, "svg");
    svg.setAttribute("viewBox", viewBox || "0 0 16 16");
    svg.setAttribute("fill", "none");
    svg.setAttribute("stroke", "currentColor");
    svg.setAttribute("stroke-width", String(strokeWidth || 1.7));
    svg.setAttribute("stroke-linecap", "round");
    svg.setAttribute("stroke-linejoin", "round");
    svg.setAttribute("aria-hidden", "true");
    for (var i = 0; i < paths.length; i += 1) {
      var spec = paths[i];
      var node = document.createElementNS(ns, spec.tag || "path");
      var keys = Object.keys(spec);
      for (var k = 0; k < keys.length; k += 1) {
        var key = keys[k];
        if (key !== "tag") {
          node.setAttribute(key, String(spec[key]));
        }
      }
      svg.appendChild(node);
    }
    return svg;
  }

  function safeRedact(text) {
    if (typeof ui.redactTokens === "function") {
      return ui.redactTokens(text);
    }
    return String(text || "");
  }

  function inferPreviewTransport(parsedUrl) {
    var host = (parsedUrl.hostname || "").toLowerCase();
    var path = (parsedUrl.pathname || "").toLowerCase();
    if (host.endsWith(".ts.net")) {
      return "tailscale";
    }
    if (
      host === "localhost" ||
      host === "127.0.0.1" ||
      host.indexOf("192.168.") === 0 ||
      host.indexOf("10.") === 0 ||
      host.endsWith(".local")
    ) {
      return "lan";
    }
    if (path.indexOf("/r/") !== -1 || host.indexOf("relay") !== -1) {
      return "relay-v2";
    }
    return "direct";
  }

  function parsePreviewUrl(rawUrl) {
    var trimmed = String(rawUrl || "").trim();
    if (!trimmed) {
      return null;
    }
    try {
      var parsed = new URL(trimmed);
      if (parsed.protocol !== "http:" && parsed.protocol !== "https:") {
        return null;
      }
      if (!parsed.hostname || parsed.username || parsed.password) {
        return null;
      }
      var displayOrigin = parsed.origin;
      if (parsed.pathname && parsed.pathname !== "/") {
        displayOrigin += parsed.pathname;
      }
      return {
        parsed: parsed,
        displayOrigin: displayOrigin,
        transportKind: inferPreviewTransport(parsed),
      };
    } catch {
      return null;
    }
  }

  function getPreviewTargets() {
    if (state.previewEmptyRemote) {
      return [];
    }
    return previewTargetsStore.slice();
  }

  function normalizeSshConfig(rawSsh) {
    if (!rawSsh || typeof rawSsh !== "object") {
      return null;
    }
    var host = typeof rawSsh.host === "string" ? rawSsh.host.trim() : "";
    if (!host) {
      return null;
    }
    var port =
      typeof rawSsh.port === "number" && Number.isInteger(rawSsh.port) && rawSsh.port >= 1 && rawSsh.port <= 65535
        ? rawSsh.port
        : 22;
    var authMode =
      rawSsh.authMode === "key" || rawSsh.authMode === "password" ? rawSsh.authMode : "auto";
    return {
      host: host,
      port: port,
      user: typeof rawSsh.user === "string" ? rawSsh.user.trim() : "",
      identityFile: typeof rawSsh.identityFile === "string" ? rawSsh.identityFile.trim() : "",
      authMode: authMode,
      remoteDataDir:
        typeof rawSsh.remoteDataDir === "string" ? rawSsh.remoteDataDir.trim() : "",
    };
  }

  function normalizeRemoteTarget(raw) {
    var item = raw && typeof raw === "object" ? raw : {};
    var sshCfg = normalizeSshConfig(item.ssh);
    var kind = item.kind === "ssh" || item.transportKind === "ssh" ? "ssh" : "url";
    return {
      id: typeof item.id === "string" ? item.id : "",
      kind: kind,
      name: typeof item.name === "string" ? item.name : "",
      displayOrigin: typeof item.displayOrigin === "string" ? item.displayOrigin : "",
      transportKind: typeof item.transportKind === "string" ? item.transportKind : "direct",
      source: item.source === "peer" ? "peer" : "saved",
      supported: item.supported !== false,
      unsupportedReason:
        typeof item.unsupportedReason === "string" ? item.unsupportedReason.trim() : "",
      deletable: item.deletable === true,
      hasSavedPassword: item.hasSavedPassword === true,
      ssh: sshCfg,
    };
  }

  function clearSshAuthPrompt(shouldRender) {
    state.sshAuthTargetId = null;
    state.sshAuthAction = "connect";
    state.sshAuthPassword = "";
    state.sshAuthError = "";
    state.sshAuthHint = "";
    state.sshAuthSavePassword = false;
    if (shouldRender) {
      render();
    }
  }

  function clearFormPassword() {
    state.remoteFormPassword = "";
    if (els.remoteFormAuthInput) {
      els.remoteFormAuthInput.value = "";
    }
  }

  function isSshAuthErrorText(text) {
    return typeof text === "string" && text.indexOf("[SSH_AUTH_REQUIRED]") !== -1;
  }

  function stripSshAuthPrefix(text) {
    return String(text || "").replace(/^\[SSH_AUTH_REQUIRED\]\s*/, "").trim();
  }

  function formatSshDisplayOrigin(sshCfg) {
    var hostPart = sshCfg.user ? sshCfg.user + "@" + sshCfg.host : sshCfg.host;
    return hostPart + ":" + String(sshCfg.port || 22);
  }

  function validateSshForm(t) {
    var host = (els.remoteSshHostInput ? els.remoteSshHostInput.value : state.remoteFormSshHost).trim();
    var user = (els.remoteSshUserInput ? els.remoteSshUserInput.value : state.remoteFormSshUser).trim();
    var portRaw = (els.remoteSshPortInput ? els.remoteSshPortInput.value : state.remoteFormSshPort).trim();
    var identityFile = (
      els.remoteSshKeyInput ? els.remoteSshKeyInput.value : state.remoteFormSshKey
    ).trim();
    var remoteDataDir = (
      els.remoteSshDataDirInput ? els.remoteSshDataDirInput.value : state.remoteFormSshDataDir
    ).trim();

    if (!host) {
      return { error: t.remoteSshHostRequired, focusEl: els.remoteSshHostInput };
    }
    if (host.charAt(0) === "-" || /[\s\u0000-\u001f\u007f]/.test(host) || host.length > 255) {
      return { error: t.remoteSshHostInvalid, focusEl: els.remoteSshHostInput };
    }
    if (
      user &&
      (user.charAt(0) === "-" || /[@\s\u0000-\u001f\u007f]/.test(user) || user.length > 128)
    ) {
      return { error: t.remoteSshUserInvalid, focusEl: els.remoteSshUserInput };
    }
    var port = 22;
    if (portRaw) {
      if (!/^\d+$/.test(portRaw)) {
        return { error: t.remoteSshPortInvalid, focusEl: els.remoteSshPortInput };
      }
      port = Number(portRaw);
      if (!Number.isInteger(port) || port < 1 || port > 65535) {
        return { error: t.remoteSshPortInvalid, focusEl: els.remoteSshPortInput };
      }
    }
    if (
      identityFile &&
      (identityFile.charAt(0) === "-" ||
        /[\u0000-\u001f\u007f]/.test(identityFile) ||
        identityFile.length > 1024)
    ) {
      return { error: t.remoteSshKeyInvalid, focusEl: els.remoteSshKeyInput };
    }
    if (
      remoteDataDir &&
      (remoteDataDir.charAt(0) === "~" ||
        /[\u0000-\u001f\u007f]/.test(remoteDataDir) ||
        remoteDataDir.length > 1024)
    ) {
      return { error: t.remoteSshDataDirInvalid, focusEl: els.remoteSshDataDirInput };
    }

    var ssh = {
      host: host,
      port: port,
      authMode: state.remoteFormSshAuthMode || "auto",
    };
    if (user) {
      ssh.user = user;
    }
    if (identityFile) {
      ssh.identityFile = identityFile;
    }
    if (remoteDataDir) {
      ssh.remoteDataDir = remoteDataDir;
    }
    return { ssh: ssh };
  }

  function loadRemoteTargets(force) {
    if (state.remoteTargetsLoading && !force) {
      return Promise.resolve();
    }
    state.remoteTargetsLoading = true;
    state.remoteLoadError = "";
    render();

    var bridge = ui.getNativeBridge();
    if (bridge && typeof bridge.listRemoteTargets === "function") {
      return Promise.resolve()
        .then(function () {
          return bridge.listRemoteTargets();
        })
        .then(
          function (items) {
            var list = Array.isArray(items) ? items.map(normalizeRemoteTarget) : [];
            state.remoteTargets = list.filter(function (x) {
              return Boolean(x.id);
            });
            state.remoteTargetsLoaded = true;
            state.remoteTargetsLoading = false;
            state.remoteLoadError = "";
            render();
          },
          function (err) {
            var t = getCopy();
            state.remoteTargetsLoading = false;
            state.remoteLoadError = safeRedact(ui.formatError(err, t.remoteLoadErrorFallback));
            render();
          },
        );
    }

    return new Promise(function (resolve) {
      window.setTimeout(function () {
        state.remoteTargets = getPreviewTargets();
        state.remoteTargetsLoaded = true;
        state.remoteTargetsLoading = false;
        state.remoteLoadError = "";
        render();
        resolve();
      }, 120);
    });
  }

  function openRemoteForm(target) {
    clearSshAuthPrompt(false);
    clearFormPassword();
    state.remoteFormOpen = true;
    state.remoteFormEditId = target ? target.id : null;
    state.remoteFormKind =
      target && (target.kind === "ssh" || target.transportKind === "ssh") ? "ssh" : "url";
    state.remoteFormName = target ? target.name : "";
    state.remoteFormUrl = "";
    var ssh = target && target.ssh ? target.ssh : null;
    state.remoteFormSshHost = ssh ? ssh.host : "";
    state.remoteFormSshUser = ssh && ssh.user ? ssh.user : "";
    state.remoteFormSshPort = ssh && ssh.port ? String(ssh.port) : "22";
    state.remoteFormSshKey = ssh && ssh.identityFile ? ssh.identityFile : "";
    state.remoteFormSshAuthMode = ssh && ssh.authMode ? ssh.authMode : "auto";
    state.remoteFormSshDataDir = ssh && ssh.remoteDataDir ? ssh.remoteDataDir : "";
    state.remoteFormAdvOpen = Boolean(
      ssh && ((ssh.authMode && ssh.authMode !== "auto") || ssh.remoteDataDir),
    );
    state.remoteFormAuthRequired = false;
    state.remoteFormSavePassword = false;
    state.remoteFormHasSavedPassword = Boolean(target && target.hasSavedPassword);
    state.remoteFormTesting = false;
    state.remoteFormSaving = false;
    state.remoteFormFeedbackKind = null;
    state.remoteFormFeedback = "";
    state.confirmDeleteId = null;

    if (els.remoteNameInput) {
      els.remoteNameInput.value = state.remoteFormName;
    }
    if (els.remoteUrlInput) {
      els.remoteUrlInput.value = "";
    }
    if (els.remoteSshHostInput) {
      els.remoteSshHostInput.value = state.remoteFormSshHost;
    }
    if (els.remoteSshUserInput) {
      els.remoteSshUserInput.value = state.remoteFormSshUser;
    }
    if (els.remoteSshPortInput) {
      els.remoteSshPortInput.value = state.remoteFormSshPort;
    }
    if (els.remoteSshKeyInput) {
      els.remoteSshKeyInput.value = state.remoteFormSshKey;
    }
    if (els.remoteSshDataDirInput) {
      els.remoteSshDataDirInput.value = state.remoteFormSshDataDir;
    }
    render();
    window.requestAnimationFrame(function () {
      if (els.remoteNameInput) {
        els.remoteNameInput.focus();
      }
    });
  }

  function closeRemoteForm() {
    clearFormPassword();
    state.remoteFormOpen = false;
    state.remoteFormEditId = null;
    state.remoteFormKind = "url";
    state.remoteFormName = "";
    state.remoteFormUrl = "";
    state.remoteFormSshHost = "";
    state.remoteFormSshUser = "";
    state.remoteFormSshPort = "22";
    state.remoteFormSshKey = "";
    state.remoteFormSshAuthMode = "auto";
    state.remoteFormSshDataDir = "";
    state.remoteFormAdvOpen = false;
    state.remoteFormAuthRequired = false;
    state.remoteFormSavePassword = false;
    state.remoteFormHasSavedPassword = false;
    state.remoteFormTesting = false;
    state.remoteFormSaving = false;
    state.remoteFormFeedbackKind = null;
    state.remoteFormFeedback = "";
    render();
  }

  function setFormKind(nextKind) {
    if (isGlobalBusy() || state.remoteFormEditId) {
      return;
    }
    if (nextKind !== "url" && nextKind !== "ssh") {
      return;
    }
    clearFormPassword();
    state.remoteFormKind = nextKind;
    state.remoteFormAuthRequired = false;
    state.remoteFormSavePassword = false;
    state.remoteFormHasSavedPassword = false;
    state.remoteFormFeedbackKind = null;
    state.remoteFormFeedback = "";
    render();
  }

  function setMode(nextMode, userInitiated) {
    if (nextMode !== "local" && nextMode !== "remote") {
      return;
    }
    if (isGlobalBusy()) {
      return;
    }
    clearSshAuthPrompt(false);
    clearFormPassword();
    state.startupMode = nextMode;
    if (userInitiated) {
      state.modeLockedByUser = true;
      state.feedbackKind = null;
      state.feedbackMessage = "";
      state.feedbackErrorDetail = "";
    }
    state.confirmDeleteId = null;
    render();
    syncBeamVisibility();
    if (nextMode === "local") {
      window.requestAnimationFrame(layoutBeams);
    } else if (!state.remoteTargetsLoaded && !state.remoteTargetsLoading) {
      loadRemoteTargets(false);
    }
  }

  function focusRowAuthInput(targetId) {
    window.requestAnimationFrame(function () {
      var input = document.querySelector(
        '.remote-ssh-auth-input[data-target-id="' + targetId.replace(/"/g, '\\"') + '"]',
      );
      if (input) {
        input.focus();
        var row = input.closest(".remote-row");
        if (row && typeof row.scrollIntoView === "function") {
          row.scrollIntoView({
            block: "center",
            behavior: prefersReducedMotion() ? "auto" : "smooth",
          });
        }
      }
    });
  }

  function openSshAuthPromptForTarget(targetId) {
    var target = null;
    for (var i = 0; i < state.remoteTargets.length; i += 1) {
      if (state.remoteTargets[i].id === targetId) {
        target = state.remoteTargets[i];
        break;
      }
    }
    if (!target || !target.supported) {
      return;
    }
    state.sshAuthTargetId = target.id;
    state.sshAuthAction = "connect";
    state.sshAuthPassword = "";
    state.sshAuthError = "";
    state.sshAuthSavePassword = false;
    state.sshAuthHint = getCopy().remoteAuthTargetHint;
    render();
    focusRowAuthInput(target.id);
  }

  function applySavedPasswordCleared(targetId) {
    var t = getCopy();
    for (var i = 0; i < state.remoteTargets.length; i += 1) {
      if (state.remoteTargets[i].id === targetId) {
        state.remoteTargets[i].hasSavedPassword = false;
      }
    }
    if (state.remoteFormEditId === targetId) {
      state.remoteFormHasSavedPassword = false;
    }
    state.feedbackKind = "info";
    state.feedbackMessage = t.remoteSavedPasswordCleared;
    state.feedbackErrorDetail = "";
    render();
  }

  function handleClearSavedPassword(target) {
    if (isGlobalBusy() || !target || !target.id || state.clearingPasswordTargetId !== null) {
      return;
    }
    var t = getCopy();
    state.clearingPasswordTargetId = target.id;
    state.feedbackKind = null;
    state.feedbackMessage = "";
    state.feedbackErrorDetail = "";
    render();

    var bridge = ui.getNativeBridge();
    if (bridge && typeof bridge.clearRemoteTargetPassword === "function") {
      Promise.resolve()
        .then(function () {
          return bridge.clearRemoteTargetPassword(target.id);
        })
        .then(
          function () {
            state.clearingPasswordTargetId = null;
            applySavedPasswordCleared(target.id);
          },
          function (err) {
            state.clearingPasswordTargetId = null;
            var detail = safeRedact(ui.formatError(err, t.chooseErrorFallback));
            state.feedbackKind = "error";
            state.feedbackMessage = t.remoteClearSavedPasswordFailedPrefix + detail;
            state.feedbackErrorDetail = detail;
            render();
          },
        );
      return;
    }

    window.setTimeout(function () {
      state.clearingPasswordTargetId = null;
      for (var i = 0; i < previewTargetsStore.length; i += 1) {
        if (previewTargetsStore[i].id === target.id) {
          previewTargetsStore[i].hasSavedPassword = false;
        }
      }
      applySavedPasswordCleared(target.id);
    }, 180);
  }

  function handleTestRowTarget(target, oneTimePassword) {
    if (isGlobalBusy() || state.testingTargetId !== null || !target.supported) {
      return;
    }
    var passwordToUse = typeof oneTimePassword === "string" ? oneTimePassword : "";
    if (!oneTimePassword && state.sshAuthTargetId !== target.id) {
      clearSshAuthPrompt(false);
    } else if (oneTimePassword) {
      state.sshAuthPassword = "";
    }

    state.testingTargetId = target.id;
    state.confirmDeleteId = null;
    render();

    var payload = { id: target.id };
    if (passwordToUse) {
      payload.password = passwordToUse;
    }

    var bridge = ui.getNativeBridge();
    if (bridge && typeof bridge.testRemoteTarget === "function") {
      Promise.resolve()
        .then(function () {
          return bridge.testRemoteTarget(payload);
        })
        .then(
          function (res) {
            var t = getCopy();
            state.testingTargetId = null;
            if (res && res.ok) {
              clearSshAuthPrompt(false);
              state.remoteTestResults[target.id] = {
                ok: true,
                latencyMs: typeof res.latencyMs === "number" ? res.latencyMs : null,
                message: "",
              };
            } else if (res && res.authRequired) {
              state.sshAuthTargetId = target.id;
              state.sshAuthAction = "test";
              state.sshAuthPassword = "";
              state.sshAuthError =
                passwordToUse || target.hasSavedPassword ? t.remoteRowAuthFailedMsg : "";
              state.remoteTestResults[target.id] = {
                ok: false,
                latencyMs: null,
                message: t.remoteRowAuthRequiredMsg,
              };
              render();
              focusRowAuthInput(target.id);
              return;
            } else {
              clearSshAuthPrompt(false);
              var msg =
                res && res.codexhostMissing
                  ? t.remoteCodexhostMissing
                  : safeRedact((res && res.message) || t.remoteTestFailed);
              state.remoteTestResults[target.id] = {
                ok: false,
                latencyMs: null,
                message: msg,
              };
            }
            render();
          },
          function (err) {
            var t = getCopy();
            state.testingTargetId = null;
            var rawMsg = safeRedact(ui.formatError(err, t.remoteTestFailed));
            if (isSshAuthErrorText(rawMsg)) {
              state.sshAuthTargetId = target.id;
              state.sshAuthAction = "test";
              state.sshAuthPassword = "";
              state.sshAuthError =
                passwordToUse || target.hasSavedPassword ? t.remoteRowAuthFailedMsg : "";
              state.remoteTestResults[target.id] = {
                ok: false,
                latencyMs: null,
                message: t.remoteRowAuthRequiredMsg,
              };
              render();
              focusRowAuthInput(target.id);
              return;
            }
            clearSshAuthPrompt(false);
            state.remoteTestResults[target.id] = {
              ok: false,
              latencyMs: null,
              message: rawMsg,
            };
            render();
          },
        );
      return;
    }

    window.setTimeout(function () {
      var t = getCopy();
      state.testingTargetId = null;
      if (state.previewSimulateError) {
        clearSshAuthPrompt(false);
        state.remoteTestResults[target.id] = {
          ok: false,
          latencyMs: null,
          message: t.previewTestFailSample,
        };
      } else if (
        target.kind === "ssh" &&
        state.previewSshAuthRequired &&
        !passwordToUse &&
        !target.hasSavedPassword
      ) {
        state.sshAuthTargetId = target.id;
        state.sshAuthAction = "test";
        state.sshAuthPassword = "";
        state.sshAuthError = "";
        state.remoteTestResults[target.id] = {
          ok: false,
          latencyMs: null,
          message: t.remoteRowAuthRequiredMsg,
        };
        render();
        focusRowAuthInput(target.id);
        return;
      } else {
        clearSshAuthPrompt(false);
        state.remoteTestResults[target.id] = {
          ok: true,
          latencyMs: target.transportKind === "lan" ? 8 : target.kind === "ssh" ? 42 : 34,
          message: "",
        };
      }
      render();
    }, 320);
  }

  function handleChooseRemoteTarget(target, oneTimePassword) {
    if (isGlobalBusy() || !target || !target.supported) {
      return;
    }
    var passwordToUse = typeof oneTimePassword === "string" ? oneTimePassword : "";
    if (!oneTimePassword && state.sshAuthTargetId !== target.id) {
      clearSshAuthPrompt(false);
    } else if (oneTimePassword) {
      state.sshAuthPassword = "";
    }

    state.submittingTargetId = target.id;
    state.lastAttemptedSurface = "remote:" + target.id;
    state.confirmDeleteId = null;
    state.feedbackKind = null;
    state.feedbackMessage = "";
    state.feedbackErrorDetail = "";
    render();

    var bridge = ui.getNativeBridge();
    if (bridge && typeof bridge.chooseRemoteTarget === "function") {
      Promise.resolve()
        .then(function () {
          if (passwordToUse) {
            return bridge.chooseRemoteTarget(target.id, state.rememberChoice, {
              password: passwordToUse,
              savePassword: Boolean(state.sshAuthSavePassword),
            });
          }
          return bridge.chooseRemoteTarget(target.id, state.rememberChoice);
        })
        .catch(function (err) {
          var t = getCopy();
          var detail = safeRedact(ui.formatError(err, t.chooseErrorFallback));
          state.submittingTargetId = null;
          if (isSshAuthErrorText(detail)) {
            state.sshAuthTargetId = target.id;
            state.sshAuthAction = "connect";
            state.sshAuthPassword = "";
            state.sshAuthError =
              passwordToUse || target.hasSavedPassword
                ? t.remoteRowAuthFailedMsg
                : stripSshAuthPrefix(detail) || "";
            render();
            focusRowAuthInput(target.id);
            return;
          }
          clearSshAuthPrompt(false);
          state.feedbackKind = "error";
          state.feedbackMessage = t.remoteConnectErrorPrefix + detail;
          state.feedbackErrorDetail = detail;
          render();
        });
      return;
    }

    window.setTimeout(function () {
      var t = getCopy();
      state.submittingTargetId = null;
      if (state.previewSimulateError) {
        clearSshAuthPrompt(false);
        state.feedbackKind = "error";
        state.feedbackMessage = t.remoteConnectErrorPrefix + t.previewRemoteErrorSample;
        state.feedbackErrorDetail = t.previewRemoteErrorSample;
      } else if (
        target.kind === "ssh" &&
        state.previewSshAuthRequired &&
        !passwordToUse &&
        !target.hasSavedPassword
      ) {
        state.sshAuthTargetId = target.id;
        state.sshAuthAction = "connect";
        state.sshAuthPassword = "";
        state.sshAuthError = target.hasSavedPassword ? t.remoteRowAuthFailedMsg : "";
        render();
        focusRowAuthInput(target.id);
        return;
      } else {
        var shouldSavePreviewPassword = Boolean(passwordToUse && state.sshAuthSavePassword);
        clearSshAuthPrompt(false);
        if (shouldSavePreviewPassword) {
          for (var pi = 0; pi < previewTargetsStore.length; pi += 1) {
            if (previewTargetsStore[pi].id === target.id) {
              previewTargetsStore[pi].hasSavedPassword = true;
            }
          }
          target.hasSavedPassword = true;
        }
        state.remoteTargetId = target.id;
        state.feedbackKind = "info";
        state.feedbackMessage = t.previewRemoteConnectNotice(target.name || target.displayOrigin);
        state.feedbackErrorDetail = "";
      }
      render();
    }, 420);
  }

  function handleDeleteRemoteTarget(target) {
    if (isGlobalBusy() || state.deletingTargetId !== null || !target.deletable) {
      return;
    }
    if (state.sshAuthTargetId === target.id) {
      clearSshAuthPrompt(false);
    }
    state.deletingTargetId = target.id;
    state.confirmDeleteId = null;
    render();

    var bridge = ui.getNativeBridge();
    if (bridge && typeof bridge.deleteRemoteTarget === "function") {
      Promise.resolve()
        .then(function () {
          return bridge.deleteRemoteTarget(target.id);
        })
        .then(
          function () {
            state.deletingTargetId = null;
            if (state.remoteFormEditId === target.id) {
              closeRemoteForm();
            }
            delete state.remoteTestResults[target.id];
            return loadRemoteTargets(true);
          },
          function (err) {
            var t = getCopy();
            var detail = safeRedact(ui.formatError(err, t.chooseErrorFallback));
            state.deletingTargetId = null;
            state.feedbackKind = "error";
            state.feedbackMessage = t.remoteDeleteErrorPrefix + detail;
            state.feedbackErrorDetail = detail;
            render();
          },
        );
      return;
    }

    window.setTimeout(function () {
      state.deletingTargetId = null;
      previewTargetsStore = previewTargetsStore.filter(function (item) {
        return item.id !== target.id;
      });
      if (state.remoteFormEditId === target.id) {
        closeRemoteForm();
      }
      delete state.remoteTestResults[target.id];
      loadRemoteTargets(true);
    }, 180);
  }

  function handleTestFormRemoteTarget() {
    if (isGlobalBusy() || state.remoteFormTesting) {
      return;
    }
    var t = getCopy();
    var isEditing = Boolean(state.remoteFormEditId);
    var payload = {};
    var formPassword = "";

    if (state.remoteFormKind === "ssh") {
      var sshCheck = validateSshForm(t);
      if (sshCheck.error) {
        state.remoteFormFeedbackKind = "error";
        state.remoteFormFeedback = sshCheck.error;
        render();
        if (sshCheck.focusEl) {
          sshCheck.focusEl.focus();
        }
        return;
      }
      payload.ssh = sshCheck.ssh;
      if (isEditing) {
        payload.id = state.remoteFormEditId;
      }
      formPassword = els.remoteFormAuthInput
        ? els.remoteFormAuthInput.value
        : state.remoteFormPassword;
      if (formPassword) {
        payload.password = formPassword;
      }
      clearFormPassword();
    } else {
      var rawUrl = (els.remoteUrlInput ? els.remoteUrlInput.value : state.remoteFormUrl).trim();
      if (!isEditing && !rawUrl) {
        state.remoteFormFeedbackKind = "error";
        state.remoteFormFeedback = t.remoteUrlRequired;
        render();
        if (els.remoteUrlInput) {
          els.remoteUrlInput.focus();
        }
        return;
      }
      if (rawUrl) {
        payload.url = rawUrl;
      } else if (isEditing) {
        payload.id = state.remoteFormEditId;
      }
    }

    state.remoteFormTesting = true;
    state.remoteFormFeedbackKind = null;
    state.remoteFormFeedback = "";
    render();

    var bridge = ui.getNativeBridge();
    if (bridge && typeof bridge.testRemoteTarget === "function") {
      Promise.resolve()
        .then(function () {
          return bridge.testRemoteTarget(payload);
        })
        .then(
          function (res) {
            var copy = getCopy();
            state.remoteFormTesting = false;
            if (res && res.ok) {
              state.remoteFormAuthRequired = false;
              state.remoteFormFeedbackKind = "ok";
              state.remoteFormFeedback = copy.remoteTestOk(res.latencyMs);
            } else if (res && res.authRequired) {
              state.remoteFormAuthRequired = true;
              state.remoteFormFeedbackKind = "error";
              state.remoteFormFeedback =
                formPassword || state.remoteFormHasSavedPassword
                  ? copy.remoteRowAuthFailedMsg
                  : copy.remoteRowAuthRequiredMsg;
              render();
              window.requestAnimationFrame(function () {
                if (els.remoteFormAuthInput) {
                  els.remoteFormAuthInput.focus();
                }
              });
              return;
            } else {
              state.remoteFormFeedbackKind = "error";
              state.remoteFormFeedback =
                res && res.codexhostMissing
                  ? copy.remoteCodexhostMissing
                  : safeRedact((res && res.message) || copy.remoteTestFailed);
            }
            render();
          },
          function (err) {
            var copy = getCopy();
            state.remoteFormTesting = false;
            var msg = safeRedact(ui.formatError(err, copy.remoteTestFailed));
            if (isSshAuthErrorText(msg)) {
              state.remoteFormAuthRequired = true;
              state.remoteFormFeedbackKind = "error";
              state.remoteFormFeedback =
                formPassword || state.remoteFormHasSavedPassword
                  ? copy.remoteRowAuthFailedMsg
                  : copy.remoteRowAuthRequiredMsg;
              render();
              window.requestAnimationFrame(function () {
                if (els.remoteFormAuthInput) {
                  els.remoteFormAuthInput.focus();
                }
              });
              return;
            }
            state.remoteFormFeedbackKind = "error";
            state.remoteFormFeedback = msg;
            render();
          },
        );
      return;
    }

    window.setTimeout(function () {
      var copy = getCopy();
      state.remoteFormTesting = false;
      if (state.remoteFormKind === "url" && payload.url && !parsePreviewUrl(payload.url)) {
        state.remoteFormFeedbackKind = "error";
        state.remoteFormFeedback = copy.remoteUrlInvalid;
        render();
        return;
      }
      if (state.previewSimulateError) {
        state.remoteFormFeedbackKind = "error";
        state.remoteFormFeedback = copy.previewTestFailSample;
      } else if (
        state.remoteFormKind === "ssh" &&
        state.previewSshAuthRequired &&
        !formPassword &&
        !state.remoteFormHasSavedPassword
      ) {
        state.remoteFormAuthRequired = true;
        state.remoteFormFeedbackKind = "error";
        state.remoteFormFeedback = copy.remoteRowAuthRequiredMsg;
        render();
        window.requestAnimationFrame(function () {
          if (els.remoteFormAuthInput) {
            els.remoteFormAuthInput.focus();
          }
        });
        return;
      } else {
        state.remoteFormAuthRequired = false;
        state.remoteFormFeedbackKind = "ok";
        state.remoteFormFeedback = copy.remoteTestOk(state.remoteFormKind === "ssh" ? 41 : 29);
      }
      render();
    }, 300);
  }

  function handleSaveRemoteTarget() {
    if (isGlobalBusy() || state.remoteFormTesting) {
      return;
    }
    var t = getCopy();
    var name = (els.remoteNameInput ? els.remoteNameInput.value : state.remoteFormName).trim();
    var isEditing = Boolean(state.remoteFormEditId);

    if (!name) {
      state.remoteFormFeedbackKind = "error";
      state.remoteFormFeedback = t.remoteNameRequired;
      render();
      if (els.remoteNameInput) {
        els.remoteNameInput.focus();
      }
      return;
    }

    var payload = {
      kind: state.remoteFormKind,
      name: name,
    };
    if (isEditing) {
      payload.id = state.remoteFormEditId;
    }

    if (state.remoteFormKind === "ssh") {
      var sshCheck = validateSshForm(t);
      if (sshCheck.error) {
        state.remoteFormFeedbackKind = "error";
        state.remoteFormFeedback = sshCheck.error;
        render();
        if (sshCheck.focusEl) {
          sshCheck.focusEl.focus();
        }
        return;
      }
      payload.ssh = sshCheck.ssh;
      var formPassword = els.remoteFormAuthInput
        ? els.remoteFormAuthInput.value
        : state.remoteFormPassword;
      if (formPassword) {
        payload.password = formPassword;
        if (state.remoteFormSavePassword) {
          payload.savePassword = true;
        }
      } else if (state.remoteFormSavePassword) {
        state.remoteFormFeedbackKind = "error";
        state.remoteFormFeedback = t.remoteFormSavePasswordRequired;
        render();
        if (els.remoteFormAuthInput) {
          els.remoteFormAuthInput.focus();
        }
        return;
      }
    } else {
      var url = (els.remoteUrlInput ? els.remoteUrlInput.value : state.remoteFormUrl).trim();
      if (!isEditing && !url) {
        state.remoteFormFeedbackKind = "error";
        state.remoteFormFeedback = t.remoteUrlRequired;
        render();
        if (els.remoteUrlInput) {
          els.remoteUrlInput.focus();
        }
        return;
      }
      state.remoteFormUrl = url;
      if (url) {
        payload.url = url;
      }
    }

    clearFormPassword();
    state.remoteFormName = name;
    state.remoteFormSaving = true;
    state.remoteFormFeedbackKind = null;
    state.remoteFormFeedback = "";
    render();

    var bridge = ui.getNativeBridge();
    if (bridge && typeof bridge.saveRemoteTarget === "function") {
      Promise.resolve()
        .then(function () {
          return bridge.saveRemoteTarget(payload);
        })
        .then(
          function () {
            state.remoteFormSaving = false;
            closeRemoteForm();
            return loadRemoteTargets(true);
          },
          function (err) {
            var copy = getCopy();
            state.remoteFormSaving = false;
            state.remoteFormFeedbackKind = "error";
            state.remoteFormFeedback =
              copy.remoteSaveErrorPrefix +
              safeRedact(ui.formatError(err, copy.chooseErrorFallback));
            render();
          },
        );
      return;
    }

    window.setTimeout(function () {
      var copy = getCopy();
      state.remoteFormSaving = false;
      if (state.remoteFormKind === "url") {
        var parsedInfo = payload.url ? parsePreviewUrl(payload.url) : null;
        if (payload.url && !parsedInfo) {
          state.remoteFormFeedbackKind = "error";
          state.remoteFormFeedback = copy.remoteUrlInvalid;
          render();
          return;
        }
        if (isEditing) {
          for (var i = 0; i < previewTargetsStore.length; i += 1) {
            if (previewTargetsStore[i].id === state.remoteFormEditId) {
              previewTargetsStore[i].name = name;
              if (parsedInfo) {
                previewTargetsStore[i].displayOrigin = parsedInfo.displayOrigin;
                previewTargetsStore[i].transportKind = parsedInfo.transportKind;
              }
              break;
            }
          }
        } else {
          previewTargetsStore.unshift({
            id: "saved:preview-" + String(previewNextId),
            kind: "url",
            name: name,
            displayOrigin: parsedInfo.displayOrigin,
            transportKind: parsedInfo.transportKind,
            source: "saved",
            supported: true,
            unsupportedReason: null,
            deletable: true,
          });
          previewNextId += 1;
          state.previewEmptyRemote = false;
        }
      } else {
        var sshDisplay = formatSshDisplayOrigin(payload.ssh);
        var savesPreviewPassword = Boolean(payload.password && payload.savePassword);
        if (isEditing) {
          for (var j = 0; j < previewTargetsStore.length; j += 1) {
            if (previewTargetsStore[j].id === state.remoteFormEditId) {
              previewTargetsStore[j].name = name;
              previewTargetsStore[j].displayOrigin = sshDisplay;
              previewTargetsStore[j].ssh = payload.ssh;
              if (savesPreviewPassword) {
                previewTargetsStore[j].hasSavedPassword = true;
              }
              break;
            }
          }
        } else {
          previewTargetsStore.unshift({
            id: "saved:preview-ssh-" + String(previewNextId),
            kind: "ssh",
            name: name,
            displayOrigin: sshDisplay,
            transportKind: "ssh",
            source: "saved",
            supported: true,
            unsupportedReason: null,
            deletable: true,
            hasSavedPassword: savesPreviewPassword,
            ssh: payload.ssh,
          });
          previewNextId += 1;
          state.previewEmptyRemote = false;
        }
      }
      closeRemoteForm();
      loadRemoteTargets(true);
    }, 220);
  }

  function renderRemoteTargets() {
    var t = getCopy();
    var busy = isGlobalBusy();
    var targets = state.remoteTargets;
    var hasTargets = targets.length > 0;

    setText(els.remoteListCount, String(targets.length));

    ui.setHidden(els.remoteLoadingState, !state.remoteTargetsLoading || hasTargets);
    ui.setHidden(
      els.remoteLoadErrorState,
      !state.remoteLoadError || state.remoteTargetsLoading,
    );
    if (state.remoteLoadError) {
      setText(els.remoteLoadErrorText, t.remoteLoadErrorPrefix + state.remoteLoadError);
    }

    var showEmpty =
      !state.remoteTargetsLoading && !state.remoteLoadError && state.remoteTargetsLoaded && !hasTargets;
    ui.setHidden(els.remoteEmptyState, !showEmpty);
    ui.setHidden(els.remoteTargetsList, !hasTargets || Boolean(state.remoteLoadError));

    if (!els.remoteTargetsList) {
      return;
    }
    els.remoteTargetsList.textContent = "";
    if (!hasTargets || state.remoteLoadError) {
      return;
    }

    for (var i = 0; i < targets.length; i += 1) {
      (function (target) {
        var row = document.createElement("div");
        row.className = "remote-row";
        row.setAttribute("role", "listitem");
        if (!target.supported) {
          row.setAttribute("data-unsupported", "true");
        }
        if (state.remoteTargetId && state.remoteTargetId === target.id) {
          row.setAttribute("data-selected-target", "true");
        }
        var rowDeleting = state.deletingTargetId === target.id;
        var rowTesting = state.testingTargetId === target.id;
        var rowConnecting = state.submittingTargetId === target.id;
        var rowClearing = state.clearingPasswordTargetId === target.id;
        var rowActionDisabled = busy || rowDeleting;

        var main = document.createElement("div");
        main.className = "remote-row-main";

        var head = document.createElement("div");
        head.className = "remote-row-head";

        var nameEl = document.createElement("span");
        nameEl.className = "remote-row-name";
        nameEl.textContent = target.name || target.displayOrigin;
        head.appendChild(nameEl);

        var transportBadge = document.createElement("span");
        transportBadge.className = "remote-badge";
        transportBadge.textContent =
          (t.remoteTransport && t.remoteTransport[target.transportKind]) || target.transportKind;
        head.appendChild(transportBadge);

        if (target.source === "peer") {
          var sourceBadge = document.createElement("span");
          sourceBadge.className = "remote-badge";
          sourceBadge.textContent = t.remoteSourcePeer;
          head.appendChild(sourceBadge);
        }

        if (target.kind === "ssh" && target.hasSavedPassword) {
          var savedBadge = document.createElement("span");
          savedBadge.className = "remote-badge remote-badge--saved";
          savedBadge.textContent = t.remoteSavedPasswordBadge;
          head.appendChild(savedBadge);

          var clearSavedBtn = document.createElement("button");
          clearSavedBtn.type = "button";
          clearSavedBtn.className = "remote-inline-action";
          clearSavedBtn.disabled = rowActionDisabled || rowClearing;
          clearSavedBtn.textContent = rowClearing
            ? t.remoteClearingSavedPassword
            : t.remoteClearSavedPassword;
          clearSavedBtn.addEventListener("click", function () {
            handleClearSavedPassword(target);
          });
          head.appendChild(clearSavedBtn);
        }

        if (state.remoteTargetId && state.remoteTargetId === target.id) {
          var currentBadge = document.createElement("span");
          currentBadge.className = "remote-badge remote-badge--accent";
          currentBadge.textContent = t.remoteCurrentBadge;
          head.appendChild(currentBadge);
        }

        var testResult = state.remoteTestResults[target.id];
        if (testResult && target.supported) {
          var testPill = document.createElement("span");
          testPill.className = testResult.ok
            ? "remote-badge remote-badge--accent remote-test-pill"
            : "remote-badge remote-badge--error remote-test-pill";
          testPill.textContent = testResult.ok
            ? t.remoteTestOk(testResult.latencyMs)
            : t.remoteTestFailed;
          head.appendChild(testPill);
        }

        main.appendChild(head);

        var originEl = document.createElement("div");
        originEl.className = "remote-row-origin";
        originEl.textContent = target.displayOrigin;
        originEl.title = target.displayOrigin;
        main.appendChild(originEl);

        if (!target.supported) {
          var noteEl = document.createElement("p");
          noteEl.className = "remote-row-note";
          noteEl.textContent = target.unsupportedReason || t.remoteUnsupportedFallback;
          main.appendChild(noteEl);
        } else if (testResult && !testResult.ok && testResult.message) {
          var errNote = document.createElement("p");
          errNote.className = "remote-row-note";
          errNote.setAttribute("data-kind", "error");
          errNote.textContent = testResult.message;
          main.appendChild(errNote);
        }

        row.appendChild(main);

        var actions = document.createElement("div");
        actions.className = "remote-row-actions";

        if (state.confirmDeleteId === target.id && target.deletable) {
          var cancelDelBtn = document.createElement("button");
          cancelDelBtn.type = "button";
          cancelDelBtn.className = "r-btn r-btn--ghost";
          cancelDelBtn.textContent = t.remoteDeleteCancel;
          cancelDelBtn.disabled = rowActionDisabled;
          cancelDelBtn.addEventListener("click", function () {
            state.confirmDeleteId = null;
            render();
          });
          actions.appendChild(cancelDelBtn);

          var confirmDelBtn = document.createElement("button");
          confirmDelBtn.type = "button";
          confirmDelBtn.className = "r-btn r-btn--danger";
          confirmDelBtn.textContent = t.remoteDeleteConfirm;
          confirmDelBtn.disabled = rowActionDisabled;
          confirmDelBtn.addEventListener("click", function () {
            handleDeleteRemoteTarget(target);
          });
          actions.appendChild(confirmDelBtn);
        } else if (target.supported) {
          var testBtn = document.createElement("button");
          testBtn.type = "button";
          testBtn.className = "r-btn r-btn--ghost";
          testBtn.disabled = rowActionDisabled || rowTesting;
          testBtn.setAttribute("aria-busy", rowTesting ? "true" : "false");
          if (rowTesting) {
            var testSpin = document.createElement("span");
            testSpin.className = "spinner";
            testSpin.setAttribute("aria-hidden", "true");
            testBtn.appendChild(testSpin);
          }
          var testText = document.createElement("span");
          testText.textContent = rowTesting ? t.remoteTesting : t.remoteTest;
          testBtn.appendChild(testText);
          testBtn.addEventListener("click", function () {
            handleTestRowTarget(target);
          });
          actions.appendChild(testBtn);

          if (target.deletable) {
            var editBtn = document.createElement("button");
            editBtn.type = "button";
            editBtn.className = "icon-btn";
            editBtn.disabled = rowActionDisabled;
            editBtn.setAttribute("aria-label", t.remoteEditAria(target.name || target.displayOrigin));
            editBtn.title = t.remoteEditAria(target.name || target.displayOrigin);
            editBtn.appendChild(
              createSvgIcon([
                { d: "M11.3 2.7a1.5 1.5 0 0 1 2.1 2.1L5.8 12.4l-2.8.7.7-2.8 7.6-7.6Z" },
              ]),
            );
            editBtn.addEventListener("click", function () {
              openRemoteForm(target);
            });
            actions.appendChild(editBtn);

            var delBtn = document.createElement("button");
            delBtn.type = "button";
            delBtn.className = "icon-btn icon-btn--danger";
            delBtn.disabled = rowActionDisabled;
            delBtn.setAttribute(
              "aria-label",
              t.remoteDeleteAria(target.name || target.displayOrigin),
            );
            delBtn.title = t.remoteDeleteAria(target.name || target.displayOrigin);
            delBtn.appendChild(
              createSvgIcon([
                { d: "M3 4.5h10" },
                { d: "M6.2 4.5V3.2h3.6v1.3" },
                { d: "M4.5 4.5l.6 8.3a1 1 0 0 0 1 .9h3.8a1 1 0 0 0 1-.9l.6-8.3" },
              ]),
            );
            delBtn.addEventListener("click", function () {
              state.confirmDeleteId = target.id;
              render();
            });
            actions.appendChild(delBtn);
          }

          var connectBtn = document.createElement("button");
          connectBtn.type = "button";
          connectBtn.className = "r-btn r-btn--primary";
          connectBtn.disabled = rowActionDisabled;
          connectBtn.setAttribute("aria-busy", rowConnecting ? "true" : "false");
          if (rowConnecting) {
            var connSpin = document.createElement("span");
            connSpin.className = "spinner";
            connSpin.setAttribute("aria-hidden", "true");
            connectBtn.appendChild(connSpin);
          }
          var connLabel = document.createElement("span");
          connLabel.textContent = rowConnecting ? t.remoteConnecting : t.remoteConnect;
          connectBtn.appendChild(connLabel);
          if (!rowConnecting) {
            connectBtn.appendChild(
              createSvgIcon([
                { d: "M3.5 8h9" },
                { d: "M8.5 4 12.5 8 8.5 12" },
              ]),
            );
          }
          connectBtn.addEventListener("click", function () {
            handleChooseRemoteTarget(target);
          });
          actions.appendChild(connectBtn);
        } else {
          var unsupBadge = document.createElement("span");
          unsupBadge.className = "remote-badge remote-badge--warn";
          unsupBadge.textContent = t.remoteUnsupportedBadge;
          actions.appendChild(unsupBadge);
        }

        row.appendChild(actions);

        if (state.sshAuthTargetId === target.id && target.supported) {
          var authBox = document.createElement("div");
          authBox.className = "remote-ssh-auth-box";

          var authLabel = document.createElement("label");
          authLabel.className = "remote-label";
          var authInputId = "ssh-auth-input-" + target.id.replace(/[^a-zA-Z0-9_-]/g, "_");
          authLabel.setAttribute("for", authInputId);
          authLabel.textContent =
            state.sshAuthAction === "test" ? t.remoteRowAuthLabelTest : t.remoteRowAuthLabel;
          authBox.appendChild(authLabel);

          if (state.sshAuthHint) {
            var authHint = document.createElement("p");
            authHint.className = "remote-field-hint";
            authHint.textContent = state.sshAuthHint;
            authBox.appendChild(authHint);
          }

          var authRow = document.createElement("div");
          authRow.className = "remote-ssh-auth-row";

          var authInput = document.createElement("input");
          authInput.id = authInputId;
          authInput.className = "remote-input remote-ssh-auth-input";
          authInput.type = "password";
          authInput.autocomplete = "off";
          authInput.placeholder = t.remoteRowAuthPlaceholder;
          authInput.setAttribute("data-target-id", target.id);
          authInput.value = state.sshAuthPassword;
          authInput.disabled = rowActionDisabled || rowTesting;
          var authComposing = false;
          authInput.addEventListener("compositionstart", function () {
            authComposing = true;
          });
          authInput.addEventListener("compositionend", function () {
            authComposing = false;
          });
          authInput.addEventListener("input", function () {
            state.sshAuthPassword = authInput.value;
          });
          authInput.addEventListener("keydown", function (event) {
            if (event.key === "Escape") {
              event.preventDefault();
              clearSshAuthPrompt(true);
              return;
            }
            if (
              event.key === "Enter" &&
              (authComposing || event.isComposing || event.keyCode === 229)
            ) {
              event.preventDefault();
              return;
            }
            if (event.key === "Enter") {
              event.preventDefault();
              var pw = authInput.value;
              if (!pw) {
                state.sshAuthError = t.remoteRowAuthRequiredMsg;
                render();
                focusRowAuthInput(target.id);
                return;
              }
              authInput.value = "";
              if (state.sshAuthAction === "test") {
                handleTestRowTarget(target, pw);
              } else {
                handleChooseRemoteTarget(target, pw);
              }
            }
          });
          authRow.appendChild(authInput);

          var authActions = document.createElement("div");
          authActions.className = "remote-ssh-auth-actions";

          var cancelAuthBtn = document.createElement("button");
          cancelAuthBtn.type = "button";
          cancelAuthBtn.className = "r-btn r-btn--ghost";
          cancelAuthBtn.textContent = t.remoteRowAuthCancel;
          cancelAuthBtn.disabled = rowActionDisabled || rowTesting;
          cancelAuthBtn.addEventListener("click", function () {
            clearSshAuthPrompt(true);
          });
          authActions.appendChild(cancelAuthBtn);

          var submitAuthBtn = document.createElement("button");
          submitAuthBtn.type = "button";
          submitAuthBtn.className = "r-btn r-btn--primary";
          submitAuthBtn.disabled = rowActionDisabled || rowTesting;
          submitAuthBtn.textContent =
            state.sshAuthAction === "test"
              ? rowTesting
                ? t.remoteTesting
                : t.remoteRowAuthRetryTest
              : rowConnecting
                ? t.remoteConnecting
                : t.remoteRowAuthRetryConnect;
          submitAuthBtn.addEventListener("click", function () {
            var pw = authInput.value;
            if (!pw) {
              state.sshAuthError = t.remoteRowAuthRequiredMsg;
              render();
              focusRowAuthInput(target.id);
              return;
            }
            authInput.value = "";
            if (state.sshAuthAction === "test") {
              handleTestRowTarget(target, pw);
            } else {
              handleChooseRemoteTarget(target, pw);
            }
          });
          authActions.appendChild(submitAuthBtn);

          authRow.appendChild(authActions);
          authBox.appendChild(authRow);

          if (state.sshAuthAction !== "test") {
            var saveRow = document.createElement("label");
            saveRow.className = "remote-check";
            var saveCheck = document.createElement("input");
            saveCheck.type = "checkbox";
            saveCheck.checked = state.sshAuthSavePassword;
            saveCheck.disabled = rowActionDisabled || rowTesting;
            saveCheck.addEventListener("change", function () {
              state.sshAuthSavePassword = saveCheck.checked;
            });
            var saveText = document.createElement("span");
            saveText.textContent = t.remoteRowSavePasswordLabel;
            saveRow.appendChild(saveCheck);
            saveRow.appendChild(saveText);
            authBox.appendChild(saveRow);
          }

          if (state.sshAuthError) {
            var authErrEl = document.createElement("p");
            authErrEl.className = "remote-row-note";
            authErrEl.setAttribute("data-kind", "error");
            authErrEl.textContent = state.sshAuthError;
            authBox.appendChild(authErrEl);
          }

          row.appendChild(authBox);
        }

        els.remoteTargetsList.appendChild(row);
      })(targets[i]);
    }
  }

  /* ---------------- Render & Interactions ---------------- */
  var PREVIEW_UPDATE_INFO = {
    latestVersion: "0.58.0",
    notes: "",
    assetBytes: 4219388,
    assetName: "codexhost-remote-0.58.0-linux-x64.tar.gz",
  };

  function formatUpdateSize(bytes) {
    if (typeof bytes !== "number" || !isFinite(bytes) || bytes <= 0) {
      return "";
    }
    if (bytes >= 1024 * 1024) {
      return (bytes / (1024 * 1024)).toFixed(1) + " MB";
    }
    return Math.max(1, Math.round(bytes / 1024)) + " KB";
  }

  function currentUpdateInfo() {
    if (state.updateInfo) {
      return state.updateInfo;
    }
    if (state.previewUpdate) {
      return PREVIEW_UPDATE_INFO;
    }
    return null;
  }

  function renderUpdateBanner(t) {
    if (!els.updateBanner) {
      return;
    }
    var info = currentUpdateInfo();
    var visible = Boolean(state.remoteOnlyEdition) && !state.updateDismissed && Boolean(info);
    ui.setHidden(els.updateBanner, !visible);
    if (!visible) {
      return;
    }
    var phase = state.updateState || "idle";
    var title = t.updateAvailableTitle(info.latestVersion || "");
    var detail = "";
    var label = t.updateInstall;
    var busy = phase === "installing" || phase === "restarting";
    if (phase === "installing") {
      detail = t.updateDownloading;
      label = t.updateInstalling;
    } else if (phase === "restarting") {
      detail = t.updateRestarting;
      label = t.updateRestartingLabel;
    } else if (phase === "manual") {
      title = t.updateManualTitle;
      detail = state.updateMessage || t.updateManualHint;
      label = "";
    } else if (phase === "error") {
      detail = state.updateMessage || t.updateErrorFallback;
      label = t.updateRetry;
    } else {
      var parts = [];
      var size = formatUpdateSize(info.assetBytes);
      if (size) {
        parts.push(t.updateSize(size));
      }
      var notes = typeof info.notes === "string" ? info.notes.trim() : "";
      parts.push(notes || t.updateReadyHint);
      detail = parts.join(" · ");
    }
    setText(els.updateBannerTitle, title);
    setText(els.updateBannerDetail, detail);
    setText(els.updateInstallLabel, label);
    els.updateBanner.setAttribute("data-state", phase);
    ui.setHidden(els.updateInstallSpinner, !busy);
    ui.setHidden(els.updateInstallBtn, phase === "manual");
    if (els.updateInstallBtn) {
      els.updateInstallBtn.disabled = busy;
    }
    if (els.updateDismissBtn) {
      els.updateDismissBtn.setAttribute("aria-label", t.updateDismissAria);
    }
  }

  function requestRemoteUpdateCheck() {
    var bridge = ui.getNativeBridge();
    if (!state.remoteOnlyEdition || state.previewUpdate) {
      return;
    }
    if (!bridge || typeof bridge.checkRemoteUpdate !== "function") {
      return;
    }
    Promise.resolve(bridge.checkRemoteUpdate()).then(
      function (result) {
        if (!result || result.status !== "update-available") {
          return;
        }
        state.updateInfo = {
          latestVersion: result.latestVersion || "",
          notes: result.notes || "",
          assetBytes: result.assetBytes || 0,
          assetName: result.assetName || "",
        };
        render();
      },
      function () {
        // Silent: the update banner must never interrupt launching.
      },
    );
  }

  function handleInstallUpdate() {
    if (!state.remoteOnlyEdition) {
      return;
    }
    if (state.updateState === "installing" || state.updateState === "restarting") {
      return;
    }
    var bridge = ui.getNativeBridge();
    state.updateState = "installing";
    state.updateMessage = "";
    render();
    if (!bridge || typeof bridge.installRemoteUpdate !== "function") {
      // Offline preview: simulate the download and restart hand-off.
      window.setTimeout(function () {
        if (state.updateState !== "installing") {
          return;
        }
        state.updateState = "restarting";
        render();
      }, 900);
      return;
    }
    Promise.resolve(bridge.installRemoteUpdate()).then(
      function (result) {
        if (result && result.outcome === "manual-required") {
          state.updateState = "manual";
          state.updateMessage = [result.message, result.downloadPath]
            .filter(function (part) {
              return typeof part === "string" && part.trim();
            })
            .join("\n");
        } else {
          state.updateState = "restarting";
        }
        render();
      },
      function (error) {
        var t = getCopy();
        state.updateState = "error";
        state.updateMessage = t.updateErrorPrefix + ui.formatError(error, t.updateErrorFallback);
        render();
      },
    );
  }

  function handleDismissUpdate() {
    state.updateDismissed = true;
    render();
  }

  function render() {
    var t = getCopy();
    var remoteOnly = Boolean(state.remoteOnlyEdition);
    document.title = remoteOnly ? t.pageTitleRemote : t.pageTitle;
    ui.updateLocaleToggle(els.langToggle, state.locale);
    renderUpdateBanner(t);

    var isRemoteMode = state.startupMode === "remote" || remoteOnly;
    var isBusy = isGlobalBusy();

    setText(els.brandName, remoteOnly ? t.brandNameRemote : t.brandName);
    setText(els.title, remoteOnly ? t.titleRemote : t.title);
    ui.setHidden(els.modeSwitchWrap, remoteOnly);
    setText(els.modeTabLocalLabel, t.modeLocal);
    setText(els.modeTabRemoteLabel, t.modeRemote);
    if (els.modeTabLocal) {
      els.modeTabLocal.setAttribute("aria-selected", !isRemoteMode ? "true" : "false");
      els.modeTabLocal.disabled = isBusy;
    }
    if (els.modeTabRemote) {
      els.modeTabRemote.setAttribute("aria-selected", isRemoteMode ? "true" : "false");
      els.modeTabRemote.disabled = isBusy;
    }
    ui.setHidden(els.modeSubtitle, !isRemoteMode);
    if (isRemoteMode) {
      setText(els.modeSubtitle, remoteOnly ? t.remoteOnlySubtitle : t.remoteSubtitle);
    }

    ui.setHidden(els.localPanel, isRemoteMode);
    ui.setHidden(els.remotePanel, !isRemoteMode);

    setText(els.nativeBadge, t.nativeBadge);
    setText(els.nativeTitle, t.nativeTitle);
    setText(els.nativeSummary, t.nativeSummary);

    setText(els.desktopBadge, t.desktopBadge);
    setText(els.desktopTitle, t.desktopTitle);
    setText(els.desktopSummary, t.desktopSummary);
    setText(els.desktopUnavailableText, t.desktopUnavailable);

    setText(els.webLabel, t.webLabel);
    setText(els.webSummary, t.webSummary);
    if (els.webStatus) {
      els.webStatus.textContent = state.webRunning ? t.webRunning : t.webIdle;
      els.webStatus.setAttribute("data-running", state.webRunning ? "true" : "false");
    }

    setText(els.hubLabel, t.hubLabel);
    setText(els.hubSub, t.hubSub);
    setText(els.rememberLabel, remoteOnly ? t.rememberRemoteOnlyLabel : t.rememberLabel);
    if (els.rememberToggle) {
      els.rememberToggle.setAttribute("aria-checked", state.rememberChoice ? "true" : "false");
      els.rememberToggle.disabled = isBusy;
    }
    if (isRemoteMode) {
      if (remoteOnly) {
        setText(
          els.footnoteText,
          state.rememberChoice ? t.footnoteRemoteOnlyRemembered : t.footnoteRemoteOnly,
        );
      } else {
        setText(els.footnoteText, state.rememberChoice ? t.footnoteRemoteRemembered : t.footnoteRemote);
      }
    } else {
      setText(els.footnoteText, state.rememberChoice ? t.footnoteRemembered : t.footnote);
    }

    var nativePending = state.submittingSurface === "native-shell";
    var desktopPending = state.submittingSurface === "codex-desktop";
    var desktopUnavailable = !state.codexDesktopInstalled;

    if (els.nativeCard) {
      els.nativeCard.disabled = isBusy;
      els.nativeCard.setAttribute("aria-busy", nativePending ? "true" : "false");
      els.nativeCard.setAttribute("data-pending", nativePending ? "true" : "false");
      els.nativeCard.setAttribute("data-dimmed", isBusy && !nativePending ? "true" : "false");
    }
    ui.setHidden(els.nativeSpinner, !nativePending);
    ui.setHidden(els.nativeArrow, nativePending);

    if (els.desktopCard) {
      els.desktopCard.disabled = isBusy || desktopUnavailable;
      els.desktopCard.setAttribute("aria-disabled", desktopUnavailable ? "true" : "false");
      els.desktopCard.setAttribute("aria-busy", desktopPending ? "true" : "false");
      els.desktopCard.setAttribute("data-unavailable", desktopUnavailable ? "true" : "false");
      els.desktopCard.setAttribute("data-pending", desktopPending ? "true" : "false");
      els.desktopCard.setAttribute(
        "data-dimmed",
        isBusy && !desktopPending && !desktopUnavailable ? "true" : "false",
      );
    }
    ui.setHidden(els.desktopUnavailable, !desktopUnavailable);
    ui.setHidden(els.desktopSpinner, !desktopPending);
    ui.setHidden(els.desktopArrow, desktopPending || desktopUnavailable);

    var webDisabled = isBusy || state.webBusy !== null;
    var copying = state.webBusy === "copy";
    var opening = state.webBusy === "open";
    if (els.webCard) {
      els.webCard.setAttribute("aria-disabled", webDisabled ? "true" : "false");
      els.webCard.setAttribute("aria-busy", opening ? "true" : "false");
      els.webCard.setAttribute("data-pending", opening ? "true" : "false");
      els.webCard.setAttribute("data-dimmed", isBusy ? "true" : "false");
    }
    ui.setHidden(els.webOpenSpinner, !opening);
    ui.setHidden(els.webOpenArrow, opening);

    if (els.webCopyBtn) {
      els.webCopyBtn.disabled = webDisabled;
      setText(els.webCopyLabel, copying ? t.webCopying : state.webCopied ? t.webCopied : t.webCopy);
      ui.setHidden(els.webCopySpinner, !copying);
      ui.setHidden(els.webCopyIcon, copying || state.webCopied);
      ui.setHidden(els.webCopiedIcon, copying || !state.webCopied);
    }

    if (isRemoteMode) {
      setText(els.remoteListTitle, t.remoteListTitle);
      setText(els.remoteAddLabel, t.remoteAddBtn);
      setText(els.remoteLoadingText, t.remoteLoading);
      setText(els.remoteLoadRetryLabel, t.remoteLoadRetry);
      setText(els.remoteEmptyTitle, t.remoteEmptyTitle);
      setText(els.remoteEmptyDesc, t.remoteEmptyDesc);
      setText(els.remoteEmptyAddLabel, t.remoteAddBtn);

      if (els.remoteRefreshBtn) {
        els.remoteRefreshBtn.disabled = isBusy || state.remoteTargetsLoading;
        els.remoteRefreshBtn.setAttribute("aria-label", t.remoteRefreshAria);
        els.remoteRefreshBtn.title = t.remoteRefreshAria;
      }
      ui.setHidden(els.remoteRefreshIcon, state.remoteTargetsLoading);
      ui.setHidden(els.remoteRefreshSpinner, !state.remoteTargetsLoading);
      if (els.remoteAddBtn) {
        els.remoteAddBtn.disabled = isBusy;
      }
      if (els.remoteEmptyAddBtn) {
        els.remoteEmptyAddBtn.disabled = isBusy;
      }
      if (els.remoteLoadRetryBtn) {
        els.remoteLoadRetryBtn.disabled = isBusy || state.remoteTargetsLoading;
      }

      ui.setHidden(els.remoteFormCard, !state.remoteFormOpen);
      if (state.remoteFormOpen) {
        var isEditing = Boolean(state.remoteFormEditId);
        var isSshForm = state.remoteFormKind === "ssh";
        setText(els.remoteFormTitle, isEditing ? t.remoteFormEditTitle : t.remoteFormAddTitle);
        if (els.remoteFormClose) {
          els.remoteFormClose.setAttribute("aria-label", t.remoteFormCloseAria);
          els.remoteFormClose.disabled = isBusy;
        }
        setText(els.remoteKindLabel, t.remoteKindLabel);
        setText(els.remoteKindUrl, t.remoteKindUrl);
        setText(els.remoteKindSsh, t.remoteKindSsh);
        if (els.remoteKindUrl) {
          els.remoteKindUrl.setAttribute("aria-checked", !isSshForm ? "true" : "false");
          els.remoteKindUrl.disabled = isEditing || state.remoteFormSaving;
        }
        if (els.remoteKindSsh) {
          els.remoteKindSsh.setAttribute("aria-checked", isSshForm ? "true" : "false");
          els.remoteKindSsh.disabled = isEditing || state.remoteFormSaving;
        }

        setText(els.remoteNameLabel, t.remoteNameLabel);
        if (els.remoteNameInput) {
          els.remoteNameInput.placeholder = t.remoteNamePlaceholder;
          els.remoteNameInput.disabled = state.remoteFormSaving;
        }

        ui.setHidden(els.remoteUrlFields, isSshForm);
        ui.setHidden(els.remoteSshFields, !isSshForm);
        ui.setHidden(els.remoteFormAuthBox, !isSshForm);

        setText(els.remoteUrlLabel, t.remoteUrlLabel);
        if (els.remoteUrlInput) {
          els.remoteUrlInput.placeholder = isEditing
            ? t.remoteUrlEditHint
            : t.remoteUrlPlaceholder;
          els.remoteUrlInput.disabled = state.remoteFormSaving;
        }
        ui.setHidden(els.remoteUrlHint, !isEditing || isSshForm);
        if (isEditing && !isSshForm) {
          setText(els.remoteUrlHint, t.remoteUrlEditHint);
        }

        if (isSshForm) {
          setText(els.remoteSshHostLabel, t.remoteSshHostLabel);
          if (els.remoteSshHostInput) {
            els.remoteSshHostInput.placeholder = t.remoteSshHostPlaceholder;
            els.remoteSshHostInput.disabled = state.remoteFormSaving;
          }
          setText(els.remoteSshUserLabel, t.remoteSshUserLabel);
          if (els.remoteSshUserInput) {
            els.remoteSshUserInput.placeholder = t.remoteSshUserPlaceholder;
            els.remoteSshUserInput.disabled = state.remoteFormSaving;
          }
          setText(els.remoteSshPortLabel, t.remoteSshPortLabel);
          if (els.remoteSshPortInput) {
            els.remoteSshPortInput.disabled = state.remoteFormSaving;
          }
          setText(els.remoteSshKeyLabel, t.remoteSshKeyLabel);
          if (els.remoteSshKeyInput) {
            els.remoteSshKeyInput.placeholder = t.remoteSshKeyPlaceholder;
            els.remoteSshKeyInput.disabled = state.remoteFormSaving;
          }
          setText(els.remoteSshAdvLabel, t.remoteSshAdvLabel);
          if (els.remoteSshAdvToggle) {
            els.remoteSshAdvToggle.setAttribute(
              "aria-expanded",
              state.remoteFormAdvOpen ? "true" : "false",
            );
            els.remoteSshAdvToggle.disabled = state.remoteFormSaving;
          }
          ui.setHidden(els.remoteSshAdvPanel, !state.remoteFormAdvOpen);
          setText(els.remoteSshAuthModeLabel, t.remoteSshAuthModeLabel);
          setText(els.remoteSshAuthAuto, t.remoteSshAuthAuto);
          setText(els.remoteSshAuthKey, t.remoteSshAuthKey);
          setText(els.remoteSshAuthPassword, t.remoteSshAuthPassword);
          var authModeBtns = [
            els.remoteSshAuthAuto,
            els.remoteSshAuthKey,
            els.remoteSshAuthPassword,
          ];
          for (var ai = 0; ai < authModeBtns.length; ai += 1) {
            var ab = authModeBtns[ai];
            if (ab) {
              ab.setAttribute(
                "aria-checked",
                ab.getAttribute("data-auth-mode") === state.remoteFormSshAuthMode ? "true" : "false",
              );
              ab.disabled = state.remoteFormSaving;
            }
          }
          setText(els.remoteSshDataDirLabel, t.remoteSshDataDirLabel);
          if (els.remoteSshDataDirInput) {
            els.remoteSshDataDirInput.placeholder = t.remoteSshDataDirPlaceholder;
            els.remoteSshDataDirInput.disabled = state.remoteFormSaving;
          }
          setText(els.remoteSshSecurityNote, t.remoteSshSecurityNote);
          ui.setHidden(els.remoteFormAuthBox, false);
          ui.setHidden(
            els.remoteFormSavedPassword,
            !(isEditing && state.remoteFormHasSavedPassword),
          );
          if (isEditing && state.remoteFormHasSavedPassword) {
            setText(els.remoteFormSavedPasswordText, t.remoteSavedPasswordBadge);
            if (els.remoteFormClearPasswordBtn) {
              els.remoteFormClearPasswordBtn.disabled =
                isBusy ||
                state.remoteFormSaving ||
                state.remoteFormTesting ||
                state.clearingPasswordTargetId !== null;
              setText(
                els.remoteFormClearPasswordLabel,
                state.clearingPasswordTargetId === state.remoteFormEditId
                  ? t.remoteClearingSavedPassword
                  : t.remoteClearSavedPassword,
              );
            }
          }
          setText(els.remoteFormAuthLabel, t.remoteFormAuthLabel);
          setText(
            els.remoteFormAuthHint,
            state.remoteFormHasSavedPassword
              ? t.remoteFormAuthHintSaved
              : t.remoteFormAuthHint,
          );
          if (els.remoteFormAuthInput) {
            els.remoteFormAuthInput.placeholder = t.remoteRowAuthPlaceholder;
            els.remoteFormAuthInput.disabled = state.remoteFormSaving || state.remoteFormTesting;
          }
          if (els.remoteFormSavePassword) {
            els.remoteFormSavePassword.checked = state.remoteFormSavePassword;
            els.remoteFormSavePassword.disabled =
              state.remoteFormSaving ||
              state.remoteFormTesting ||
              state.clearingPasswordTargetId !== null;
          }
          setText(els.remoteFormSavePasswordLabel, t.remoteSavePasswordLabel);
        }

        ui.setHidden(els.remoteFormFeedback, !state.remoteFormFeedback);
        if (state.remoteFormFeedback && els.remoteFormFeedback) {
          els.remoteFormFeedback.setAttribute(
            "data-kind",
            state.remoteFormFeedbackKind || "error",
          );
          setText(els.remoteFormFeedback, state.remoteFormFeedback);
        }
        if (els.remoteFormTestBtn) {
          els.remoteFormTestBtn.disabled = isBusy || state.remoteFormTesting;
          ui.setHidden(els.remoteFormTestSpinner, !state.remoteFormTesting);
          setText(
            els.remoteFormTestLabel,
            state.remoteFormTesting ? t.remoteFormTesting : t.remoteFormTest,
          );
        }
        if (els.remoteFormCancelBtn) {
          els.remoteFormCancelBtn.disabled = state.remoteFormSaving;
          setText(els.remoteFormCancelLabel, t.remoteFormCancel);
        }
        if (els.remoteFormSaveBtn) {
          els.remoteFormSaveBtn.disabled = isBusy || state.remoteFormTesting;
          ui.setHidden(els.remoteFormSaveSpinner, !state.remoteFormSaving);
          setText(
            els.remoteFormSaveLabel,
            state.remoteFormSaving ? t.remoteFormSaving : t.remoteFormSave,
          );
        }
      }

      renderRemoteTargets();
    }

    if (state.feedbackMessage && els.feedbackBanner) {
      var isInfo = state.feedbackKind === "info";
      ui.setHidden(els.feedbackBanner, false);
      els.feedbackBanner.className = isInfo
        ? "feedback-banner feedback-banner--info"
        : "feedback-banner feedback-banner--error";
      els.feedbackBanner.setAttribute("role", isInfo ? "status" : "alert");
      ui.setHidden(els.feedbackIconError, isInfo);
      ui.setHidden(els.feedbackIconInfo, !isInfo);
      setText(els.feedbackText, state.feedbackMessage);
      if (els.feedbackIssueLink) {
        ui.setHidden(els.feedbackIssueLink, isInfo);
        if (!isInfo) {
          els.feedbackIssueLink.href = ui.buildIssueUrl({
            error: state.feedbackErrorDetail || state.feedbackMessage,
            version: state.version,
            platform: state.platform,
            surface: state.lastAttemptedSurface || "onboarding",
          });
          setText(els.feedbackIssueLabel, t.reportIssue);
        }
      }
    } else if (els.feedbackBanner) {
      ui.setHidden(els.feedbackBanner, true);
      setText(els.feedbackText, "");
      ui.setHidden(els.feedbackIssueLink, true);
    }

    renderPreviewBar();
    if (!isRemoteMode) {
      window.requestAnimationFrame(layoutBeams);
    }
  }

  function handleChooseSurface(surface) {
    if (state.submittingSurface !== null) {
      return;
    }
    if (surface === "codex-desktop" && !state.codexDesktopInstalled) {
      return;
    }

    state.submittingSurface = surface;
    state.lastAttemptedSurface = surface;
    state.feedbackKind = null;
    state.feedbackMessage = "";
    state.feedbackErrorDetail = "";
    render();

    var bridge = ui.getNativeBridge();
    if (bridge && typeof bridge.chooseSurface === "function") {
      Promise.resolve()
        .then(function () {
          return bridge.chooseSurface(surface, state.rememberChoice);
        })
        .catch(function (err) {
          var t = getCopy();
          var detail = ui.formatError(err, t.chooseErrorFallback);
          state.submittingSurface = null;
          state.feedbackKind = "error";
          state.feedbackMessage = t.chooseErrorPrefix + detail;
          state.feedbackErrorDetail = detail;
          render();
        });
      return;
    }

    window.setTimeout(function () {
      var t = getCopy();
      state.submittingSurface = null;
      if (state.previewSimulateError) {
        state.feedbackKind = "error";
        state.feedbackMessage = t.chooseErrorPrefix + t.previewErrorSample;
        state.feedbackErrorDetail = t.previewErrorSample;
      } else {
        var label = surface === "native-shell" ? t.nativeTitle : t.desktopTitle;
        state.feedbackKind = "info";
        state.feedbackMessage = t.previewNotice(label);
        state.feedbackErrorDetail = "";
      }
      render();
    }, 420);
  }

  function createPreviewChip(text, active, onClick) {
    var btn = document.createElement("button");
    btn.type = "button";
    btn.className = "preview-chip";
    btn.textContent = text;
    btn.setAttribute("data-active", active ? "true" : "false");
    btn.addEventListener("click", onClick);
    return btn;
  }

  function renderPreviewBar() {
    if (!els.previewBar) {
      return;
    }
    if (!ui.shouldShowPreviewBar()) {
      els.previewBar.hidden = true;
      return;
    }

    var t = getCopy();
    els.previewBar.hidden = false;
    els.previewBar.textContent = "";

    var label = document.createElement("span");
    label.className = "preview-label";
    label.textContent = t.previewLabel;
    els.previewBar.appendChild(label);

    els.previewBar.appendChild(
      createPreviewChip(t.previewEditionFull, !state.remoteOnlyEdition, function () {
        state.remoteOnlyEdition = false;
        render();
      }),
    );
    els.previewBar.appendChild(
      createPreviewChip(t.previewEditionRemote, state.remoteOnlyEdition, function () {
        state.remoteOnlyEdition = true;
        state.startupMode = "remote";
        render();
        if (!state.remoteTargetsLoaded && !state.remoteTargetsLoading) {
          loadRemoteTargets(false);
        }
      }),
    );
    els.previewBar.appendChild(
      createPreviewChip(t.previewUpdateAvailable, state.previewUpdate, function () {
        state.previewUpdate = !state.previewUpdate;
        if (state.previewUpdate) {
          state.remoteOnlyEdition = true;
          state.startupMode = "remote";
        }
        state.updateState = "idle";
        state.updateMessage = "";
        state.updateDismissed = false;
        render();
      }),
    );
    var editionDivider = document.createElement("span");
    editionDivider.className = "preview-divider";
    els.previewBar.appendChild(editionDivider);

    if (state.startupMode === "local") {
      els.previewBar.appendChild(
        createPreviewChip(t.previewDesktopInstalled, state.codexDesktopInstalled, function () {
          state.codexDesktopInstalled = true;
          render();
        }),
      );
      els.previewBar.appendChild(
        createPreviewChip(t.previewDesktopMissing, !state.codexDesktopInstalled, function () {
          state.codexDesktopInstalled = false;
          render();
        }),
      );
    } else {
      els.previewBar.appendChild(
        createPreviewChip(t.previewTargetsLoaded, !state.previewEmptyRemote, function () {
          state.previewEmptyRemote = false;
          loadRemoteTargets(true);
        }),
      );
      els.previewBar.appendChild(
        createPreviewChip(t.previewTargetsEmpty, state.previewEmptyRemote, function () {
          state.previewEmptyRemote = true;
          loadRemoteTargets(true);
        }),
      );
      els.previewBar.appendChild(
        createPreviewChip(t.previewSshAuth, state.previewSshAuthRequired, function () {
          state.previewSshAuthRequired = !state.previewSshAuthRequired;
          render();
        }),
      );
    }
    els.previewBar.appendChild(
      createPreviewChip(t.previewFail, state.previewSimulateError, function () {
        state.previewSimulateError = !state.previewSimulateError;
        render();
      }),
    );

    var divider = document.createElement("span");
    divider.className = "preview-divider";
    els.previewBar.appendChild(divider);

    var themes = [
      { id: "system", label: t.previewThemeAuto },
      { id: "light", label: t.previewThemeLight },
      { id: "dark", label: t.previewThemeDark },
    ];
    for (var i = 0; i < themes.length; i += 1) {
      (function (themeItem) {
        els.previewBar.appendChild(
          createPreviewChip(themeItem.label, state.previewTheme === themeItem.id, function () {
            state.previewTheme = themeItem.id;
            ui.setThemeOverride(themeItem.id);
            render();
          }),
        );
      })(themes[i]);
    }
  }

  ui.bindLocaleToggle(
    els.langToggle,
    function () {
      return state.locale;
    },
    function (nextLocale) {
      state.locale = nextLocale;
      state.localeLockedByUser = true;
      render();
    },
  );

  function copyTextToClipboard(text) {
    if (navigator.clipboard && typeof navigator.clipboard.writeText === "function") {
      return navigator.clipboard.writeText(text).catch(function () {
        fallbackCopy(text);
      });
    }
    fallbackCopy(text);
    return Promise.resolve();
  }

  function fallbackCopy(text) {
    var area = document.createElement("textarea");
    area.value = text;
    area.setAttribute("readonly", "");
    area.style.position = "fixed";
    area.style.opacity = "0";
    document.body.appendChild(area);
    area.select();
    try {
      document.execCommand("copy");
    } finally {
      document.body.removeChild(area);
    }
  }

  function flashCopied() {
    state.webCopied = true;
    render();
    if (copiedTimer) {
      window.clearTimeout(copiedTimer);
    }
    copiedTimer = window.setTimeout(function () {
      copiedTimer = null;
      state.webCopied = false;
      render();
    }, 2000);
  }

  function applyWebInfo(info) {
    if (info && typeof info.webUrl === "string" && info.webUrl) {
      state.webRunning = true;
      state.webUrl = info.webUrl;
    }
    if (info && typeof info.webLoginUrl === "string" && info.webLoginUrl) {
      state.webLoginUrl = info.webLoginUrl;
    }
  }

  function handleCopyWebUrl(event) {
    if (event) {
      event.stopPropagation();
    }
    if (state.submittingSurface !== null || state.webBusy !== null) {
      return;
    }
    state.feedbackKind = null;
    state.feedbackMessage = "";

    if (state.webLoginUrl || state.webUrl) {
      copyTextToClipboard(state.webLoginUrl || state.webUrl).then(flashCopied);
      return;
    }

    var bridge = ui.getNativeBridge();
    if (bridge && typeof bridge.ensureWebAccess === "function") {
      state.webBusy = "copy";
      render();
      Promise.resolve()
        .then(function () {
          return bridge.ensureWebAccess();
        })
        .then(function (info) {
          applyWebInfo(info);
          state.webBusy = null;
          return copyTextToClipboard(state.webLoginUrl || state.webUrl).then(flashCopied);
        })
        .catch(function (err) {
          var t = getCopy();
          var detail = ui.formatError(err, t.webErrorFallback);
          state.webBusy = null;
          state.lastAttemptedSurface = "web-copy";
          state.feedbackKind = "error";
          state.feedbackMessage = t.webErrorPrefix + detail;
          state.feedbackErrorDetail = detail;
          render();
        });
      return;
    }

    state.webRunning = true;
    state.webUrl = "http://127.0.0.1:4400";
    state.webLoginUrl = "http://127.0.0.1:4400/?token=preview";
    copyTextToClipboard(state.webUrl).then(flashCopied);
  }

  function handleOpenWebBrowser() {
    if (state.submittingSurface !== null || state.webBusy !== null) {
      return;
    }
    state.feedbackKind = null;
    state.feedbackMessage = "";
    state.feedbackErrorDetail = "";

    var bridge = ui.getNativeBridge();
    if (bridge && typeof bridge.openWebBrowser === "function") {
      state.webBusy = "open";
      render();
      Promise.resolve()
        .then(function () {
          return bridge.openWebBrowser();
        })
        .then(function (info) {
          var t = getCopy();
          applyWebInfo(info);
          state.webBusy = null;
          state.feedbackKind = "info";
          state.feedbackMessage = t.webOpenedInfo;
          state.feedbackErrorDetail = "";
          render();
        })
        .catch(function (err) {
          var t = getCopy();
          var detail = ui.formatError(err, t.webErrorFallback);
          state.webBusy = null;
          state.lastAttemptedSurface = "web-open";
          state.feedbackKind = "error";
          state.feedbackMessage = t.webErrorPrefix + detail;
          state.feedbackErrorDetail = detail;
          render();
        });
      return;
    }

    var t = getCopy();
    state.webRunning = true;
    state.webUrl = "http://127.0.0.1:4400";
    state.feedbackKind = "info";
    state.feedbackMessage = t.webOpenedInfo;
    render();
  }

  for (var idx = 0; idx < cards.length; idx += 1) {
    (function (i) {
      if (!cards[i]) {
        return;
      }
      cards[i].addEventListener("pointerenter", function () {
        state.hovered = i;
        syncHover();
        startRelay(i);
      });
      cards[i].addEventListener("pointerleave", function () {
        state.hovered = -1;
        syncHover();
      });
    })(idx);
  }

  if (els.modeTabLocal) {
    els.modeTabLocal.addEventListener("click", function () {
      setMode("local", true);
    });
  }
  if (els.modeTabRemote) {
    els.modeTabRemote.addEventListener("click", function () {
      setMode("remote", true);
    });
  }
  if (els.modeSwitch) {
    els.modeSwitch.addEventListener("keydown", function (event) {
      if (event.key === "ArrowRight" || event.key === "ArrowLeft") {
        event.preventDefault();
        var next = state.startupMode === "local" ? "remote" : "local";
        setMode(next, true);
        var focusTarget = next === "local" ? els.modeTabLocal : els.modeTabRemote;
        if (focusTarget) {
          focusTarget.focus();
        }
      } else if (event.key === "Home") {
        event.preventDefault();
        setMode("local", true);
        if (els.modeTabLocal) {
          els.modeTabLocal.focus();
        }
      } else if (event.key === "End") {
        event.preventDefault();
        setMode("remote", true);
        if (els.modeTabRemote) {
          els.modeTabRemote.focus();
        }
      }
    });
  }

  if (els.remoteRefreshBtn) {
    els.remoteRefreshBtn.addEventListener("click", function () {
      loadRemoteTargets(true);
    });
  }
  if (els.remoteLoadRetryBtn) {
    els.remoteLoadRetryBtn.addEventListener("click", function () {
      loadRemoteTargets(true);
    });
  }
  if (els.remoteAddBtn) {
    els.remoteAddBtn.addEventListener("click", function () {
      openRemoteForm(null);
    });
  }
  if (els.remoteEmptyAddBtn) {
    els.remoteEmptyAddBtn.addEventListener("click", function () {
      openRemoteForm(null);
    });
  }
  if (els.remoteFormClose) {
    els.remoteFormClose.addEventListener("click", closeRemoteForm);
  }
  if (els.remoteFormCancelBtn) {
    els.remoteFormCancelBtn.addEventListener("click", closeRemoteForm);
  }
  if (els.remoteFormTestBtn) {
    els.remoteFormTestBtn.addEventListener("click", handleTestFormRemoteTarget);
  }
  if (els.remoteForm) {
    els.remoteForm.addEventListener("submit", function (event) {
      event.preventDefault();
      handleSaveRemoteTarget();
    });
    els.remoteForm.addEventListener("keydown", function (event) {
      if (event.key === "Escape") {
        event.preventDefault();
        closeRemoteForm();
      }
    });
  }
  if (els.remoteKindUrl) {
    els.remoteKindUrl.addEventListener("click", function () {
      setFormKind("url");
    });
  }
  if (els.remoteKindSsh) {
    els.remoteKindSsh.addEventListener("click", function () {
      setFormKind("ssh");
    });
  }
  if (els.remoteSshAdvToggle) {
    els.remoteSshAdvToggle.addEventListener("click", function () {
      if (state.remoteFormSaving) {
        return;
      }
      state.remoteFormAdvOpen = !state.remoteFormAdvOpen;
      render();
    });
  }
  if (els.remoteFormSavePassword) {
    els.remoteFormSavePassword.addEventListener("change", function () {
      state.remoteFormSavePassword = els.remoteFormSavePassword.checked;
    });
  }
  if (els.remoteFormClearPasswordBtn) {
    els.remoteFormClearPasswordBtn.addEventListener("click", function () {
      if (!state.remoteFormEditId) {
        return;
      }
      handleClearSavedPassword({ id: state.remoteFormEditId });
    });
  }
  var authModeRadios = [
    els.remoteSshAuthAuto,
    els.remoteSshAuthKey,
    els.remoteSshAuthPassword,
  ];
  for (var ami = 0; ami < authModeRadios.length; ami += 1) {
    (function (btn) {
      if (!btn) {
        return;
      }
      btn.addEventListener("click", function () {
        if (state.remoteFormSaving) {
          return;
        }
        var nextMode = btn.getAttribute("data-auth-mode");
        if (nextMode === "auto" || nextMode === "key" || nextMode === "password") {
          state.remoteFormSshAuthMode = nextMode;
          render();
        }
      });
    })(authModeRadios[ami]);
  }

  var formInputs = [
    els.remoteNameInput,
    els.remoteUrlInput,
    els.remoteSshHostInput,
    els.remoteSshUserInput,
    els.remoteSshPortInput,
    els.remoteSshKeyInput,
    els.remoteSshDataDirInput,
    els.remoteFormAuthInput,
  ];
  for (var fi = 0; fi < formInputs.length; fi += 1) {
    (function (inputEl) {
      if (!inputEl) {
        return;
      }
      inputEl.addEventListener("compositionstart", function () {
        formComposing = true;
      });
      inputEl.addEventListener("compositionend", function () {
        formComposing = false;
      });
      inputEl.addEventListener("input", function () {
        if (inputEl === els.remoteNameInput) {
          state.remoteFormName = inputEl.value;
        } else if (inputEl === els.remoteUrlInput) {
          state.remoteFormUrl = inputEl.value;
        } else if (inputEl === els.remoteSshHostInput) {
          state.remoteFormSshHost = inputEl.value;
        } else if (inputEl === els.remoteSshUserInput) {
          state.remoteFormSshUser = inputEl.value;
        } else if (inputEl === els.remoteSshPortInput) {
          state.remoteFormSshPort = inputEl.value;
        } else if (inputEl === els.remoteSshKeyInput) {
          state.remoteFormSshKey = inputEl.value;
        } else if (inputEl === els.remoteSshDataDirInput) {
          state.remoteFormSshDataDir = inputEl.value;
        } else if (inputEl === els.remoteFormAuthInput) {
          state.remoteFormPassword = inputEl.value;
        }
      });
      inputEl.addEventListener("keydown", function (event) {
        if (
          event.key === "Enter" &&
          (formComposing || event.isComposing || event.keyCode === 229)
        ) {
          event.preventDefault();
          return;
        }
        if (
          event.key === "Enter" &&
          inputEl === els.remoteFormAuthInput
        ) {
          event.preventDefault();
          handleTestFormRemoteTarget();
        }
      });
    })(formInputs[fi]);
  }

  window.addEventListener("pagehide", function () {
    clearSshAuthPrompt(false);
    clearFormPassword();
  });
  window.addEventListener("beforeunload", function () {
    clearSshAuthPrompt(false);
    clearFormPassword();
  });

  if (els.nativeCard) {
    els.nativeCard.addEventListener("click", function () {
      handleChooseSurface("native-shell");
    });
  }
  if (els.desktopCard) {
    els.desktopCard.addEventListener("click", function () {
      handleChooseSurface("codex-desktop");
    });
  }
  if (els.webCard) {
    els.webCard.addEventListener("click", handleOpenWebBrowser);
    els.webCard.addEventListener("keydown", function (event) {
      if (event.key === "Enter" || event.key === " ") {
        event.preventDefault();
        handleOpenWebBrowser();
      }
    });
  }
  if (els.webCopyBtn) {
    els.webCopyBtn.addEventListener("click", handleCopyWebUrl);
  }
  if (els.rememberToggle) {
    els.rememberToggle.addEventListener("click", function () {
      if (isGlobalBusy()) {
        return;
      }
      state.rememberChoice = !state.rememberChoice;
      render();
    });
  }
  if (els.updateInstallBtn) {
    els.updateInstallBtn.addEventListener("click", handleInstallUpdate);
  }
  if (els.updateDismissBtn) {
    els.updateDismissBtn.addEventListener("click", handleDismissUpdate);
  }

  window.addEventListener("resize", function () {
    if (state.startupMode === "local") {
      layoutBeams();
    }
  });
  document.addEventListener("visibilitychange", syncBeamVisibility);
  window.addEventListener("codexhost:window-hidden-change", syncBeamVisibility);

  render();
  if (state.startupMode === "local") {
    layoutBeams();
    startBeamLoop();
  } else {
    loadRemoteTargets(false);
  }

  ui.readShellState({
    codexDesktopInstalled: state.codexDesktopInstalled,
    locale: state.locale,
    status: "starting",
    message: "",
    webRunning: false,
    webUrl: "",
    webLoginUrl: "",
    startupMode: state.startupMode,
    remoteTargetId: null,
    initialMessage: null,
  }).then(function (result) {
    if (!result.isNative) {
      return;
    }
    if (!state.localeLockedByUser && result.state.locale) {
      state.locale = result.state.locale;
    }
    state.version = result.state.version;
    state.platform = result.state.platform;
    state.codexDesktopInstalled = result.state.codexDesktopInstalled;
    state.webRunning = result.state.webRunning;
    state.webUrl = result.state.webUrl;
    state.webLoginUrl = result.state.webLoginUrl;
    state.remoteTargetId = result.state.remoteTargetId;
    var sshAuthTargetId = result.state.sshAuthTargetId || null;

    if (!state.modeLockedByUser && result.state.startupMode) {
      state.startupMode = result.state.startupMode;
    }
    if (result.state.remoteOnlyEdition) {
      state.remoteOnlyEdition = true;
      state.startupMode = "remote";
    }
    if (sshAuthTargetId) {
      state.startupMode = "remote";
      state.pendingSshAuthTargetId = sshAuthTargetId;
    }

    var bannerMsg =
      result.state.initialMessage ||
      (result.state.status === "error" && result.state.message ? result.state.message : "");
    if (bannerMsg) {
      state.feedbackKind = "error";
      state.feedbackMessage = safeRedact(bannerMsg);
      state.feedbackErrorDetail = safeRedact(bannerMsg);
    }

    render();
    syncBeamVisibility();
    requestRemoteUpdateCheck();
    var finishPendingAuth = function () {
      if (!state.pendingSshAuthTargetId) {
        return;
      }
      var pendingId = state.pendingSshAuthTargetId;
      state.pendingSshAuthTargetId = null;
      openSshAuthPromptForTarget(pendingId);
    };
    if (state.startupMode === "local") {
      window.requestAnimationFrame(layoutBeams);
    } else if (state.pendingSshAuthTargetId) {
      loadRemoteTargets(true).then(finishPendingAuth);
    } else if (!state.remoteTargetsLoaded && !state.remoteTargetsLoading) {
      loadRemoteTargets(false);
    }
  });
})();
