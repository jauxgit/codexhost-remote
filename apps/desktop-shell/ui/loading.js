(function () {
  "use strict";

  var ui = window.CodexHostShellUI;
  if (!ui) {
    return;
  }

  var POLL_ACTIVE_MS = 1200;
  var POLL_ERROR_MS = 3000;

  var COPY = {
    "zh-CN": {
      pageTitle: {
        starting: "CodexHost — 正在启动",
        reconnecting: "CodexHost — 正在重连",
        error: "CodexHost — 连接失败",
      },
      remotePageTitle: {
        starting: "CodexHost — 正在连接远程主机",
        reconnecting: "CodexHost — 正在重连远程主机",
        error: "CodexHost — 远程连接失败",
      },
      remoteOnlyPageTitle: {
        starting: "CodexHost Remote — 正在连接",
        reconnecting: "CodexHost Remote — 正在重连",
        error: "CodexHost Remote — 连接失败",
      },
      title: {
        starting: "正在启动 CodexHost",
        reconnecting: "正在重新连接 Host",
        error: "无法连接到 Host",
      },
      remoteTitle: {
        starting: "正在连接远程主机",
        reconnecting: "正在重连远程主机",
        error: "无法连接到远程主机",
      },
      description: {
        starting: "正在连接 Host 服务并准备窗口，请稍候…",
        reconnecting: "Host 服务正在重启，正在等待恢复，请稍候…",
        error: "启动或连接过程中遇到问题。你可以尝试重试，或打开诊断控制台查看详情。",
      },
      remoteDescription: {
        starting: function (name) {
          return name
            ? "正在连接远程主机（" + name + "），本机仅作轻量窗口基座…"
            : "正在连接远程主机，本机仅作轻量窗口基座…";
        },
        reconnecting: function (name) {
          return name
            ? "正在重新连接远程主机（" + name + "），请稍候…"
            : "正在重新连接远程主机，请稍候…";
        },
        error: function (name) {
          return name
            ? "无法连接远程主机（" + name + "）。你可以重试，或返回启动页切换主机。"
            : "无法连接远程主机。你可以重试，或返回启动页切换主机。";
        },
      },
      errorLabel: "错误摘要",
      errorFallback: "Host 服务未能在预期时间内就绪，请检查日志或重试。",
      remoteErrorFallback: "无法连接到所选远程主机，请检查网络或配对链接后重试。",
      sshAuthErrorDescription:
        "该远程 SSH 主机需要输入密码或私钥口令。请返回启动页输入密码后连接，并可勾选保存到本机安全凭据库，方便下次自动连接。",
      retryBtn: "重试",
      retryingBtn: "正在重试…",
      openOnboardingBtn: "返回启动页 / 切换主机",
      openingOnboardingBtn: "正在返回…",
      consoleBtn: "打开诊断控制台",
      consoleOpeningBtn: "正在打开…",
      logsBtn: "打开日志目录",
      logsOpeningBtn: "正在打开…",
      reportIssueBtn: "提交 Issue",
      retryErrorPrefix: "重试失败：",
      onboardingErrorPrefix: "无法返回启动页：",
      consoleErrorPrefix: "无法打开诊断控制台：",
      logsErrorPrefix: "无法打开日志目录：",
      actionErrorFallback: "桌面壳未能响应请求。",
      previewConsoleNotice: "离线预览模式：已模拟触发打开诊断控制台（未连接桌面壳）。",
      previewLogsNotice: "离线预览模式：已模拟打开日志目录（未连接桌面壳）。",
      previewOnboardingNotice: "离线预览模式：已模拟返回启动引导页（未连接桌面壳）。",
      previewErrorSample: "Host 服务在 15 秒内未就绪：端口 4400 已被其他进程占用 (EADDRINUSE)。",
      previewRemoteErrorSample: "无法连接到远程主机（Mac Studio）：连接超时 (ETIMEDOUT)。",
      previewLabel: "预览",
      previewModeLocal: "本机",
      previewModeRemote: "远程",
      previewStarting: "启动中",
      previewReconnecting: "重连中",
      previewError: "错误态",
      previewThemeAuto: "跟随系统",
      previewThemeLight: "浅色",
      previewThemeDark: "深色",
      previewEditionFull: "完整版",
      previewEditionRemote: "轻量远程版",
    },
    en: {
      pageTitle: {
        starting: "CodexHost — Starting",
        reconnecting: "CodexHost — Reconnecting",
        error: "CodexHost — Connection Error",
      },
      remotePageTitle: {
        starting: "CodexHost — Connecting to Remote",
        reconnecting: "CodexHost — Reconnecting to Remote",
        error: "CodexHost — Remote Connection Error",
      },
      remoteOnlyPageTitle: {
        starting: "CodexHost Remote — Connecting",
        reconnecting: "CodexHost Remote — Reconnecting",
        error: "CodexHost Remote — Connection Error",
      },
      title: {
        starting: "Starting CodexHost",
        reconnecting: "Reconnecting to Host",
        error: "Unable to connect to Host",
      },
      remoteTitle: {
        starting: "Connecting to remote host",
        reconnecting: "Reconnecting to remote host",
        error: "Unable to connect to remote host",
      },
      description: {
        starting: "Connecting to Host and preparing your window…",
        reconnecting: "Host is restarting. Waiting for recovery…",
        error:
          "Something went wrong while starting or reconnecting. Retry or open the diagnostic console for details.",
      },
      remoteDescription: {
        starting: function (name) {
          return name
            ? "Connecting to remote host (" + name + "). Local Host stays off…"
            : "Connecting to remote host. Local Host stays off…";
        },
        reconnecting: function (name) {
          return name
            ? "Reconnecting to remote host (" + name + ")…"
            : "Reconnecting to remote host…";
        },
        error: function (name) {
          return name
            ? "Could not connect to remote host (" + name + "). Retry or return to the launcher."
            : "Could not connect to the remote host. Retry or return to the launcher.";
        },
      },
      errorLabel: "Error summary",
      errorFallback: "Host did not become ready in time. Check logs or try again.",
      remoteErrorFallback:
        "Could not connect to the selected remote host. Check your network or pairing link.",
      sshAuthErrorDescription:
        "This SSH host requires a password or key passphrase. Return to the launcher to enter it, and optionally save it in the system credential store for automatic connections.",
      retryBtn: "Retry",
      retryingBtn: "Retrying…",
      openOnboardingBtn: "Back to Launcher / Switch Host",
      openingOnboardingBtn: "Returning…",
      consoleBtn: "Open Diagnostic Console",
      consoleOpeningBtn: "Opening…",
      logsBtn: "Open Logs Folder",
      logsOpeningBtn: "Opening…",
      reportIssueBtn: "Report Issue",
      retryErrorPrefix: "Retry failed: ",
      onboardingErrorPrefix: "Could not return to launcher: ",
      consoleErrorPrefix: "Could not open diagnostic console: ",
      logsErrorPrefix: "Could not open logs folder: ",
      actionErrorFallback: "The desktop shell did not respond.",
      previewConsoleNotice:
        "Offline preview: simulated opening the diagnostic console (desktop shell bridge not connected).",
      previewLogsNotice:
        "Offline preview: simulated opening the logs folder (desktop shell bridge not connected).",
      previewOnboardingNotice:
        "Offline preview: simulated returning to the launcher (desktop shell bridge not connected).",
      previewErrorSample:
        "Host failed to become ready within 15s: port 4400 is already in use (EADDRINUSE).",
      previewRemoteErrorSample:
        "Could not connect to remote host (Mac Studio): connection timed out (ETIMEDOUT).",
      previewLabel: "Preview",
      previewModeLocal: "Local",
      previewModeRemote: "Remote",
      previewStarting: "Starting",
      previewReconnecting: "Reconnecting",
      previewError: "Error",
      previewThemeAuto: "System",
      previewThemeLight: "Light",
      previewThemeDark: "Dark",
      previewEditionFull: "Full",
      previewEditionRemote: "Remote",
    },
  };

  var params = ui.getSearchParams();
  var queryState = params.get("state") || params.get("status");
  var initialStatus =
    queryState === "starting" || queryState === "reconnecting" || queryState === "error"
      ? queryState
      : "starting";
  var queryMessage = params.get("message") || "";
  var queryRemote = params.get("remote") === "1" || params.get("remote") === "true";
  var queryTargetName = params.get("target") || "";

  var state = {
    locale: ui.detectInitialLocale(),
    localeLockedByUser: ui.getQueryLocale() !== null,
    version: "",
    platform: "",
    status: initialStatus,
    message: queryMessage,
    isRemoteLoading: queryRemote,
    loadingTargetName: queryTargetName || (queryRemote ? "Mac Studio" : ""),
    retrying: false,
    openingOnboarding: false,
    openingConsole: false,
    actionFeedbackKind: null,
    actionFeedbackMessage: "",
    previewTheme: ui.applyThemeFromQuery(),
    remoteOnlyEdition: params.get("edition") === "remote",
    pollTimerId: null,
    pollInFlight: false,
  };

  var els = {
    langToggle: document.getElementById("lang-toggle"),
    container: document.getElementById("loading-container"),
    title: document.getElementById("loading-title"),
    description: document.getElementById("loading-description"),
    hint: document.getElementById("loading-hint"),
    progressRegion: document.getElementById("progress-region"),
    errorPanel: document.getElementById("error-panel"),
    errorSummaryLabel: document.getElementById("error-summary-label"),
    errorSummaryMessage: document.getElementById("error-summary-message"),
    retryBtn: document.getElementById("btn-retry"),
    retrySpinner: document.getElementById("btn-retry-spinner"),
    retryIcon: document.getElementById("btn-retry-icon"),
    retryText: document.getElementById("btn-retry-text"),
    openOnboardingBtn: document.getElementById("btn-open-onboarding"),
    openOnboardingSpinner: document.getElementById("btn-open-onboarding-spinner"),
    openOnboardingIcon: document.getElementById("btn-open-onboarding-icon"),
    openOnboardingText: document.getElementById("btn-open-onboarding-text"),
    consoleBtn: document.getElementById("btn-console"),
    consoleSpinner: document.getElementById("btn-console-spinner"),
    consoleIcon: document.getElementById("btn-console-icon"),
    consoleText: document.getElementById("btn-console-text"),
    reportIssueBtn: document.getElementById("btn-report-issue"),
    reportIssueText: document.getElementById("btn-report-issue-text"),
    actionFeedback: document.getElementById("action-feedback"),
    actionFeedbackIconError: document.getElementById("action-feedback-icon-error"),
    actionFeedbackIconInfo: document.getElementById("action-feedback-icon-info"),
    actionFeedbackText: document.getElementById("action-feedback-text"),
    previewBar: document.getElementById("preview-bar"),
  };

  function getCopy() {
    return COPY[state.locale] || COPY["zh-CN"];
  }

  function safeRedact(text) {
    return typeof ui.redactTokens === "function" ? ui.redactTokens(text) : String(text || "");
  }

  function isActionBusy() {
    return state.retrying || state.openingConsole || state.openingOnboarding;
  }

  function render() {
    var t = getCopy();
    var currentStatus = state.status;
    var isError = currentStatus === "error";
    var isRemote = Boolean(state.isRemoteLoading);
    var remoteOnly = Boolean(state.remoteOnlyEdition);

    document.title =
      (remoteOnly
        ? t.remoteOnlyPageTitle[currentStatus]
        : isRemote
          ? t.remotePageTitle[currentStatus]
          : t.pageTitle[currentStatus]) || "CodexHost";
    ui.updateLocaleToggle(els.langToggle, state.locale);

    var rawMessage = safeRedact(state.message);
    var isSshAuthRequired = rawMessage.indexOf("[SSH_AUTH_REQUIRED]") === 0;
    var cleanMessage = isSshAuthRequired
      ? rawMessage.replace(/^\[SSH_AUTH_REQUIRED\]\s*/, "")
      : rawMessage;

    els.container.setAttribute("data-status", currentStatus);
    els.container.setAttribute("data-remote", isRemote ? "true" : "false");
    els.title.textContent = isRemote ? t.remoteTitle[currentStatus] : t.title[currentStatus];
    els.description.textContent =
      isRemote && isError && isSshAuthRequired
        ? t.sshAuthErrorDescription
        : isRemote
          ? t.remoteDescription[currentStatus](state.loadingTargetName)
          : t.description[currentStatus];

    if (!isError && cleanMessage) {
      ui.setHidden(els.hint, false);
      els.hint.textContent = cleanMessage;
    } else {
      ui.setHidden(els.hint, true);
      els.hint.textContent = "";
    }

    ui.setHidden(els.progressRegion, isError);
    ui.setHidden(els.errorPanel, !isError);

    if (isError) {
      var fallbackError = ui.hasNativeBridge()
        ? isRemote
          ? t.remoteErrorFallback
          : t.errorFallback
        : isRemote
          ? t.previewRemoteErrorSample
          : t.previewErrorSample;
      var displayedError = cleanMessage || fallbackError;
      els.errorSummaryLabel.textContent = t.errorLabel;
      els.errorSummaryMessage.textContent = displayedError;
      if (els.reportIssueBtn) {
        els.reportIssueBtn.href = ui.buildIssueUrl({
          error: state.actionFeedbackMessage || displayedError,
          version: state.version,
          platform: state.platform,
          surface: isRemote ? "remote-shell" : "native-shell",
        });
      }
      if (els.reportIssueText) {
        els.reportIssueText.textContent = t.reportIssueBtn;
      }
    }

    var busy = isActionBusy();
    els.retryBtn.disabled = busy;
    els.retryBtn.setAttribute("aria-busy", state.retrying ? "true" : "false");
    ui.setHidden(els.retrySpinner, !state.retrying);
    ui.setHidden(els.retryIcon, state.retrying);
    els.retryText.textContent = state.retrying ? t.retryingBtn : t.retryBtn;

    if (els.openOnboardingBtn) {
      els.openOnboardingBtn.disabled = busy;
      els.openOnboardingBtn.setAttribute("aria-busy", state.openingOnboarding ? "true" : "false");
      ui.setHidden(els.openOnboardingSpinner, !state.openingOnboarding);
      ui.setHidden(els.openOnboardingIcon, state.openingOnboarding);
      if (els.openOnboardingText) {
        els.openOnboardingText.textContent = state.openingOnboarding
          ? t.openingOnboardingBtn
          : t.openOnboardingBtn;
      }
    }

    els.consoleBtn.disabled = busy;
    els.consoleBtn.setAttribute("aria-busy", state.openingConsole ? "true" : "false");
    ui.setHidden(els.consoleSpinner, !state.openingConsole);
    ui.setHidden(els.consoleIcon, state.openingConsole);
    els.consoleText.textContent = remoteOnly
      ? state.openingConsole
        ? t.logsOpeningBtn
        : t.logsBtn
      : state.openingConsole
        ? t.consoleOpeningBtn
        : t.consoleBtn;

    if (isError && state.actionFeedbackMessage) {
      var isInfo = state.actionFeedbackKind === "info";
      ui.setHidden(els.actionFeedback, false);
      els.actionFeedback.className = isInfo
        ? "feedback-banner feedback-banner--info"
        : "feedback-banner feedback-banner--error";
      els.actionFeedback.setAttribute("role", isInfo ? "status" : "alert");
      ui.setHidden(els.actionFeedbackIconError, isInfo);
      ui.setHidden(els.actionFeedbackIconInfo, !isInfo);
      els.actionFeedbackText.textContent = state.actionFeedbackMessage;
    } else {
      ui.setHidden(els.actionFeedback, true);
      els.actionFeedbackText.textContent = "";
    }

    renderPreviewBar();
  }

  function scheduleNextPoll() {
    if (state.pollTimerId !== null) {
      window.clearTimeout(state.pollTimerId);
      state.pollTimerId = null;
    }
    if (!ui.hasNativeBridge()) {
      return;
    }
    var delay = state.status === "error" ? POLL_ERROR_MS : POLL_ACTIVE_MS;
    state.pollTimerId = window.setTimeout(function () {
      state.pollTimerId = null;
      pollState();
    }, delay);
  }

  function pollState() {
    if (state.pollInFlight) {
      return Promise.resolve();
    }
    state.pollInFlight = true;

    return ui
      .readShellState({
        codexDesktopInstalled: true,
        locale: state.locale,
        status: state.status,
        message: state.message,
        isRemoteLoading: state.isRemoteLoading,
        loadingTargetName: state.loadingTargetName,
      })
      .then(function (result) {
        state.pollInFlight = false;
        if (!result.isNative) {
          return;
        }
        if (!state.localeLockedByUser && result.state.locale) {
          state.locale = result.state.locale;
        }
        state.version = result.state.version;
        state.platform = result.state.platform;
        if (!result.bridgeError) {
          var prevStatus = state.status;
          state.status = result.state.status;
          state.message = result.state.message;
          state.isRemoteLoading = Boolean(result.state.isRemoteLoading);
          state.remoteOnlyEdition = Boolean(result.state.remoteOnlyEdition);
          state.loadingTargetName = result.state.loadingTargetName || "";
          if (prevStatus === "error" && state.status !== "error") {
            state.actionFeedbackKind = null;
            state.actionFeedbackMessage = "";
          }
          render();
        }
        scheduleNextPoll();
      });
  }

  function handleRetry() {
    if (isActionBusy()) {
      return;
    }
    state.retrying = true;
    state.actionFeedbackKind = null;
    state.actionFeedbackMessage = "";
    render();

    var bridge = ui.getNativeBridge();
    if (bridge && typeof bridge.retry === "function") {
      Promise.resolve()
        .then(function () {
          return bridge.retry();
        })
        .then(
          function () {
            state.retrying = false;
            state.status = "starting";
            state.message = "";
            render();
            return pollState();
          },
          function (err) {
            var t = getCopy();
            state.retrying = false;
            state.actionFeedbackKind = "error";
            state.actionFeedbackMessage =
              t.retryErrorPrefix + safeRedact(ui.formatError(err, t.actionErrorFallback));
            render();
          },
        );
      return;
    }

    window.setTimeout(function () {
      state.retrying = false;
      state.status = "starting";
      state.message = "";
      render();
    }, 420);
  }

  function handleOpenOnboarding() {
    if (isActionBusy()) {
      return;
    }
    state.openingOnboarding = true;
    state.actionFeedbackKind = null;
    state.actionFeedbackMessage = "";
    render();

    var bridge = ui.getNativeBridge();
    if (bridge && typeof bridge.openOnboarding === "function") {
      Promise.resolve()
        .then(function () {
          return bridge.openOnboarding();
        })
        .then(
          function () {
            state.openingOnboarding = false;
            render();
          },
          function (err) {
            var t = getCopy();
            state.openingOnboarding = false;
            state.actionFeedbackKind = "error";
            state.actionFeedbackMessage =
              t.onboardingErrorPrefix + safeRedact(ui.formatError(err, t.actionErrorFallback));
            render();
          },
        );
      return;
    }

    window.setTimeout(function () {
      var t = getCopy();
      state.openingOnboarding = false;
      state.actionFeedbackKind = "info";
      state.actionFeedbackMessage = t.previewOnboardingNotice;
      render();
    }, 320);
  }

  function handleOpenConsole() {
    if (isActionBusy()) {
      return;
    }
    var remoteOnly = Boolean(state.remoteOnlyEdition);
    state.openingConsole = true;
    state.actionFeedbackKind = null;
    state.actionFeedbackMessage = "";
    render();

    var bridge = ui.getNativeBridge();
    var actionName = remoteOnly ? "openLogsDir" : "openConsole";
    if (bridge && typeof bridge[actionName] === "function") {
      Promise.resolve()
        .then(function () {
          return bridge[actionName]();
        })
        .then(
          function () {
            state.openingConsole = false;
            render();
          },
          function (err) {
            var t = getCopy();
            state.openingConsole = false;
            state.actionFeedbackKind = "error";
            state.actionFeedbackMessage =
              (remoteOnly ? t.logsErrorPrefix : t.consoleErrorPrefix) +
              safeRedact(ui.formatError(err, t.actionErrorFallback));
            render();
          },
        );
      return;
    }

    window.setTimeout(function () {
      var t = getCopy();
      state.openingConsole = false;
      state.actionFeedbackKind = "info";
      state.actionFeedbackMessage = remoteOnly ? t.previewLogsNotice : t.previewConsoleNotice;
      render();
    }, 360);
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
        state.isRemoteLoading = true;
        if (!state.loadingTargetName) {
          state.loadingTargetName = "Mac Studio";
        }
        render();
      }),
    );

    var editionDivider = document.createElement("span");
    editionDivider.className = "preview-divider";
    els.previewBar.appendChild(editionDivider);

    els.previewBar.appendChild(
      createPreviewChip(t.previewModeLocal, !state.isRemoteLoading, function () {
        state.isRemoteLoading = false;
        render();
      }),
    );
    els.previewBar.appendChild(
      createPreviewChip(t.previewModeRemote, state.isRemoteLoading, function () {
        state.isRemoteLoading = true;
        if (!state.loadingTargetName) {
          state.loadingTargetName = "Mac Studio";
        }
        render();
      }),
    );

    var modeDivider = document.createElement("span");
    modeDivider.className = "preview-divider";
    els.previewBar.appendChild(modeDivider);

    var statuses = [
      { id: "starting", label: t.previewStarting },
      { id: "reconnecting", label: t.previewReconnecting },
      { id: "error", label: t.previewError },
    ];
    for (var i = 0; i < statuses.length; i += 1) {
      (function (item) {
        els.previewBar.appendChild(
          createPreviewChip(item.label, state.status === item.id, function () {
            state.status = item.id;
            state.actionFeedbackKind = null;
            state.actionFeedbackMessage = "";
            if (item.id !== "error") {
              state.message = "";
            }
            render();
          }),
        );
      })(statuses[i]);
    }

    var divider = document.createElement("span");
    divider.className = "preview-divider";
    els.previewBar.appendChild(divider);

    var themes = [
      { id: "system", label: t.previewThemeAuto },
      { id: "light", label: t.previewThemeLight },
      { id: "dark", label: t.previewThemeDark },
    ];
    for (var j = 0; j < themes.length; j += 1) {
      (function (themeItem) {
        els.previewBar.appendChild(
          createPreviewChip(themeItem.label, state.previewTheme === themeItem.id, function () {
            state.previewTheme = themeItem.id;
            ui.setThemeOverride(themeItem.id);
            render();
          }),
        );
      })(themes[j]);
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

  els.retryBtn.addEventListener("click", handleRetry);
  if (els.openOnboardingBtn) {
    els.openOnboardingBtn.addEventListener("click", handleOpenOnboarding);
  }
  els.consoleBtn.addEventListener("click", handleOpenConsole);

  document.addEventListener("visibilitychange", function () {
    if (document.visibilityState === "visible" && ui.hasNativeBridge()) {
      pollState();
    }
  });

  render();
  pollState();
})();
