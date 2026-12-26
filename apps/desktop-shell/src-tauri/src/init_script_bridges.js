    const normalizeOrigin = (raw) => {
      if (typeof raw !== "string" || raw.length === 0) return null;
      try {
        const parsed = new URL(raw);
        if (parsed.protocol !== "http:" && parsed.protocol !== "https:") return null;
        if (parsed.username !== "" || parsed.password !== "") return null;
        return parsed.origin && parsed.origin !== "null" ? parsed.origin : null;
      } catch {
        return null;
      }
    };
    const currentOrigin = normalizeOrigin(location.href);
    const matchesExactOrigin = (expectedOrigin) => {
      const normalized = normalizeOrigin(expectedOrigin);
      return currentOrigin !== null && normalized !== null && currentOrigin === normalized;
    };

    let activeWebBridgesInstalled = false;
    let activeWebAllowStreamDownloads = false;
    let localOnlyBridgesInstalled = false;
    let documentIsHomeOrigin = false;
    let activeOriginSequence = -1;
    let stopLocalStartupDiagnostics = null;
    let localDropListener = null;

    const installLocalStartupDiagnostics = () => {
      const redacted = "[redacted]";
      const stripControls = (value) => value.replace(/[\p{Cc}\p{Cs}]/gu, "");
      const limitField = (value) => Array.from(stripControls(value)).slice(0, 2048).join("");
      const sanitizeUrl = (value) => {
        if (typeof value !== "string" || !value) return "";
        if (value.length > 16384) return redacted;
        try {
          const url = new URL(value, document.baseURI);
          if (url.protocol === "http:" || url.protocol === "https:") {
            return limitField(url.origin + url.pathname);
          }
        } catch {}
        return redacted;
      };
      const sanitizeText = (value) => {
        if (typeof value !== "string") return "";
        if (value.length > 16384) return redacted;
        const clean = stripControls(value)
          .split(/\s+/)
          .map((word) => {
            const slash = word.indexOf("//");
            if (slash !== -1) {
              const match = word.slice(0, slash).match(/^([(\[{"']*)(https?:)$/i);
              return match ? match[1] + sanitizeUrl(word.slice(match[1].length)) : redacted;
            }
            return word.split(/[?#]/, 1)[0];
          })
          .join(" ");
        const credentialCheck = clean.replace(/\s/g, "").toLowerCase();
        if (/token(?:=|%3d)|bearer/i.test(credentialCheck)) return redacted;
        return limitField(clean);
      };

      const maxReports = 10;
      let reports = 0;
      const mounted = () => Boolean(document.getElementById("root")?.firstChild);
      const observer = new MutationObserver(() => {
        if (mounted()) stopReporting();
      });
      const stopReporting = () => {
        observer.disconnect();
        window.removeEventListener("error", onStartupError, true);
        window.removeEventListener("unhandledrejection", onStartupRejection);
      };
      const position = (value) =>
        Number.isInteger(value) && value > 0 && value <= 0xffffffff ? value : null;
      const report = (kind, readDetails) => {
        if (mounted() || reports >= maxReports) {
          stopReporting();
          return;
        }
        if (++reports === maxReports) stopReporting();
        try {
          const { source, message, stack, line, column } = readDetails();
          const request = invoke("startup_diagnostic_report", {
            diagnostic: {
              kind,
              page: sanitizeUrl(location.href),
              source: sanitizeUrl(source),
              message: sanitizeText(message),
              stack: sanitizeText(stack),
              line: position(line),
              column: position(column),
            },
          });
          if (!request) throw new Error("Desktop IPC unavailable");
          request.catch(() => console.warn("Desktop startup diagnostic could not be reported"));
        } catch {
          console.warn("Desktop startup diagnostic could not be reported");
        }
      };
      const onStartupError = (event) => {
        if (event instanceof ErrorEvent) {
          report("error", () => ({
            source: event.filename,
            message: event.message,
            stack: event.error?.stack,
            line: event.lineno,
            column: event.colno,
          }));
        } else if (event.target instanceof Element) {
          report("resource-error", () => ({
            source: event.target.getAttribute("src") || event.target.getAttribute("href"),
            message: "Startup resource failed to load",
          }));
        }
      };
      const onStartupRejection = (event) => {
        report("unhandled-rejection", () => ({
          message: typeof event.reason === "string" ? event.reason : event.reason?.message,
          stack: event.reason?.stack,
        }));
      };
      if (!mounted()) {
        window.addEventListener("error", onStartupError, true);
        window.addEventListener("unhandledrejection", onStartupRejection);
        observer.observe(document, { childList: true, subtree: true });
      }
      return stopReporting;
    };

    // Bridges available to any registered active Web origin: the local home
    // Web UI and an authenticated remote session (pure remote or SSH tunnel).
    const installActiveWebBridges = (allowStreamDownloads) => {
      if (activeWebBridgesInstalled && activeWebAllowStreamDownloads === allowStreamDownloads) return;
      if (activeWebBridgesInstalled) uninstallActiveWebBridges();
      activeWebBridgesInstalled = true;
      activeWebAllowStreamDownloads = allowStreamDownloads;

      window.__codexhostSetDraftInMemory = createMemoryDraftReporter(invoke);

      const notificationClickListeners = new Set();
      let pendingNotificationClick = null;

      const normalizePermission = (value) =>
        value === "granted" || value === "denied" || value === "prompt" || value === "unsupported"
          ? value
          : "unsupported";

      const normalizeMode = (value) => (value === "badge" || value === "both" ? value : "banner");

      const dispatchNotificationClick = (payload) => {
        const normalized = {};
        if (payload && typeof payload === "object") {
          if (typeof payload.sessionId === "string" && payload.sessionId.length > 0) {
            normalized.sessionId = payload.sessionId;
          }
          if (typeof payload.roomId === "string" && payload.roomId.length > 0) {
            normalized.roomId = payload.roomId;
          }
        }
        try {
          window.dispatchEvent(
            new CustomEvent("codexhost://notification-click", { detail: normalized }),
          );
        } catch {}
        if (notificationClickListeners.size === 0) {
          pendingNotificationClick = normalized;
          return;
        }
        for (const listener of [...notificationClickListeners]) {
          try {
            listener(normalized);
          } catch {}
        }
      };

      window.__codexhostDispatchNotificationClick = dispatchNotificationClick;
      const takeNotificationClick = async () => {
        if (notificationClickListeners.size === 0) return;
        try {
          const payload = await invoke("notification_take_click");
          if (payload) dispatchNotificationClick(payload);
        } catch {}
      };
      window.__codexhostTakeNotificationClick = takeNotificationClick;
      window.__codexhostNotifications = Object.freeze({
        getState: async () => {
          const raw = await invoke("notification_get_state");
          return {
            enabled: Boolean(raw?.enabled),
            permission: normalizePermission(raw?.permission),
            mode: normalizeMode(raw?.mode),
            badgeSupported: raw?.badgeSupported === true,
          };
        },
        requestPermission: async () =>
          normalizePermission(await invoke("notification_request_permission")),
        setEnabled: async (enabled) =>
          Boolean(await invoke("notification_set_enabled", { enabled: Boolean(enabled) })),
        setMode: async (mode) =>
          normalizeMode(await invoke("notification_set_mode", { mode: normalizeMode(mode) })),
        setBadgeCount: async (count) => {
          const value = Math.floor(Number(count));
          return Boolean(
            await invoke("notification_set_badge_count", {
              count: Number.isFinite(value) && value > 0 ? value : 0,
            }),
          );
        },
        send: async (payload) =>
          Boolean(
            await invoke("notification_send", {
              payload: {
                title: String(payload?.title ?? ""),
                body: String(payload?.body ?? ""),
                tag: typeof payload?.tag === "string" ? payload.tag : null,
                sessionId: typeof payload?.sessionId === "string" ? payload.sessionId : null,
                roomId: typeof payload?.roomId === "string" ? payload.roomId : null,
                kind: typeof payload?.kind === "string" ? payload.kind : null,
              },
            }),
          ),
        onClick: (listener) => {
          if (typeof listener !== "function") return () => {};
          notificationClickListeners.add(listener);
          void takeNotificationClick();
          if (pendingNotificationClick !== null) {
            const queued = pendingNotificationClick;
            pendingNotificationClick = null;
            try {
              listener(queued);
            } catch {}
          }
          return () => {
            notificationClickListeners.delete(listener);
          };
        },
        openSystemSettings: async () => {
          await invoke("notification_open_settings");
        },
      });

      window.__codexhostFonts = Object.freeze({
        listFamilies() {
          return invoke("list_system_fonts");
        },
      });

      if (supportsNativeDownloads !== false && allowStreamDownloads) {
        const downloadListeners = new Set();
        const pendingDownloadEvents = [];
        const isTerminalDownloadPhase = (phase) =>
          phase === "completed" || phase === "failed" || phase === "cancelled";

        const dispatchDownloadEvent = (payload) => {
          if (!payload || typeof payload !== "object" || typeof payload.id !== "string") return;
          if (downloadListeners.size === 0) {
            if (!isTerminalDownloadPhase(payload.phase)) {
              const existingIdx = pendingDownloadEvents.findIndex(
                (event) => event.id === payload.id && !isTerminalDownloadPhase(event.phase),
              );
              if (existingIdx !== -1) {
                pendingDownloadEvents[existingIdx] = payload;
                return;
              }
            }
            pendingDownloadEvents.push(payload);
            while (pendingDownloadEvents.length > 32) {
              const evictIdx = pendingDownloadEvents.findIndex(
                (event) => !isTerminalDownloadPhase(event.phase),
              );
              if (evictIdx !== -1) pendingDownloadEvents.splice(evictIdx, 1);
              else pendingDownloadEvents.shift();
            }
            return;
          }
          for (const listener of [...downloadListeners]) {
            try {
              listener(payload);
            } catch {}
          }
        };

        window.__codexhostDispatchDownloadEvent = dispatchDownloadEvent;
        window.__codexhostDownloads = Object.freeze({
          start: async (params) => {
            await invoke("download_start", {
              id: String(params?.id ?? ""),
              sessionId: String(params?.sessionId ?? ""),
              path: String(params?.path ?? ""),
              suggestedName:
                typeof params?.suggestedName === "string" && params.suggestedName.length > 0
                  ? params.suggestedName
                  : null,
            });
          },
          cancel: async (id) => Boolean(await invoke("download_cancel", { id: String(id ?? "") })),
          reveal: async (id) => {
            await invoke("download_reveal", { id: String(id ?? "") });
          },
          subscribe: (listener) => {
            if (typeof listener !== "function") return () => {};
            downloadListeners.add(listener);
            if (pendingDownloadEvents.length > 0) {
              const queued = pendingDownloadEvents.splice(0, pendingDownloadEvents.length);
              for (const event of queued) {
                try {
                  listener(event);
                } catch {}
              }
            }
            return () => {
              downloadListeners.delete(listener);
            };
          },
        });
      }

      if (supportsSidebarBrowser) {
        const sidebarBrowserListeners = new Set();
        const normalizeSidebarBounds = (bounds) => ({
          x: Number(bounds?.x ?? 0),
          y: Number(bounds?.y ?? 0),
          width: Number(bounds?.width ?? 0),
          height: Number(bounds?.height ?? 0),
          visible: Boolean(bounds?.visible),
          viewportWidth:
            typeof bounds?.viewportWidth === "number" && Number.isFinite(bounds.viewportWidth)
              ? bounds.viewportWidth
              : window.innerWidth,
          viewportHeight:
            typeof bounds?.viewportHeight === "number" && Number.isFinite(bounds.viewportHeight)
              ? bounds.viewportHeight
              : window.innerHeight,
        });

        const dispatchSidebarBrowserEvent = (payload) => {
          if (!payload || typeof payload !== "object" || typeof payload.tabId !== "string") return;
          try {
            window.dispatchEvent(
              new CustomEvent("codexhost:sidebar-browser-state", { detail: payload }),
            );
          } catch {}
          for (const listener of [...sidebarBrowserListeners]) {
            try {
              listener(payload);
            } catch {}
          }
        };

        window.__codexhostDispatchSidebarBrowserEvent = dispatchSidebarBrowserEvent;
        window.__codexhostShell = Object.freeze({
          sidebarBrowser: Object.freeze({
            version:
              typeof sidebarBrowserVersion === "number" && Number.isFinite(sidebarBrowserVersion)
                ? sidebarBrowserVersion
                : 1,
            ensure: async (tabId, bounds, url) => {
              await invoke("sidebar_browser_ensure", {
                tabId: String(tabId ?? ""),
                bounds: normalizeSidebarBounds(bounds),
                url: typeof url === "string" && url.length > 0 ? url : null,
              });
            },
            navigate: async (tabId, url) => {
              await invoke("sidebar_browser_navigate", {
                tabId: String(tabId ?? ""),
                url: String(url ?? ""),
              });
            },
            setBounds: async (tabId, bounds) => {
              await invoke("sidebar_browser_set_bounds", {
                tabId: String(tabId ?? ""),
                bounds: normalizeSidebarBounds(bounds),
              });
            },
            navAction: async (tabId, action) => {
              await invoke("sidebar_browser_nav_action", {
                tabId: String(tabId ?? ""),
                action: String(action ?? ""),
              });
            },
            close: async (tabId) => {
              await invoke("sidebar_browser_close", {
                tabId: String(tabId ?? ""),
              });
            },
            subscribe: (listener) => {
              if (typeof listener !== "function") return () => {};
              sidebarBrowserListeners.add(listener);
              return () => {
                sidebarBrowserListeners.delete(listener);
              };
            },
          }),
        });
      }
    };

    const uninstallActiveWebBridges = () => {
      if (!activeWebBridgesInstalled) return;
      activeWebBridgesInstalled = false;
      delete window.__codexhostSetDraftInMemory;
      delete window.__codexhostDispatchNotificationClick;
      delete window.__codexhostTakeNotificationClick;
      delete window.__codexhostNotifications;
      delete window.__codexhostFonts;
      delete window.__codexhostDispatchDownloadEvent;
      delete window.__codexhostDownloads;
      delete window.__codexhostDispatchSidebarBrowserEvent;
      delete window.__codexhostShell;
    };

    // Bridges restricted to the exact local home origin: they expose local
    // filesystem paths and local-launch semantics that a remote page must
    // never receive.
    const installLocalOnlyBridges = () => {
      if (localOnlyBridgesInstalled) return;
      localOnlyBridgesInstalled = true;

      window.__codexhostCodexDesktop = Object.freeze({
        isInstalled: async () => Boolean(await invoke("codex_desktop_installed")),
        open: async () => {
          await invoke("open_codex_desktop");
        },
      });

      setWindowsBridge(true);

      // The app root exists in static HTML even when the app modules never load,
      // so a Web UI subscription to onRoute is what confirms the document can
      // take routes. A queued route waits for that subscription; after a bounded
      // grace it is declined so the shell performs a full navigation fallback
      // instead of leaving the user on a page that cannot accept it. Five seconds
      // covers slow app startup and module loading without stranding a failed
      // document for long.
      const HOST_ROUTE_SUBSCRIBE_TIMEOUT_MS = 5000;
      const hostRouteListeners = new Set();
      let pendingHostRoute = null;
      let pendingHostRouteTimer = null;

      const clearPendingHostRouteTimer = () => {
        if (pendingHostRouteTimer === null) return;
        const canceller =
          typeof window.clearTimeout === "function"
            ? window.clearTimeout
            : typeof clearTimeout === "function"
              ? clearTimeout
              : null;
        if (canceller) canceller.call(window, pendingHostRouteTimer);
        pendingHostRouteTimer = null;
      };

      const resolveHostRouteDispatch = (revision, accepted) => {
        invoke("resolve_host_route_dispatch", { revision, accepted })?.catch(() => {});
      };

      const deliverHostRoute = (route) => {
        for (const listener of [...hostRouteListeners]) {
          try {
            listener(route);
          } catch {}
        }
      };

      const declinePendingHostRoute = () => {
        if (pendingHostRoute === null) return;
        const { revision } = pendingHostRoute;
        pendingHostRoute = null;
        clearPendingHostRouteTimer();
        resolveHostRouteDispatch(revision, false);
      };

      const armPendingHostRouteTimer = () => {
        if (pendingHostRoute === null || hostRouteListeners.size > 0) return;
        if (pendingHostRouteTimer !== null) return;
        const scheduler =
          typeof window.setTimeout === "function"
            ? window.setTimeout
            : typeof setTimeout === "function"
              ? setTimeout
              : null;
        if (!scheduler) return;
        const queuedRevision = pendingHostRoute.revision;
        pendingHostRouteTimer = scheduler.call(
          window,
          () => {
            pendingHostRouteTimer = null;
            if (pendingHostRoute !== null && pendingHostRoute.revision === queuedRevision) {
              declinePendingHostRoute();
            }
          },
          HOST_ROUTE_SUBSCRIBE_TIMEOUT_MS,
        );
      };

      const resolvePendingHostRoute = () => {
        if (pendingHostRoute === null) return;
        if (document.getElementById("root") === null) {
          // Wait for the parser to finish before classifying a document without
          // the app root as a standalone sign-in page. The subscription grace
          // starts as soon as the route is queued so deferred module loading
          // cannot push it past its deadline.
          if (document.readyState === "loading") {
            armPendingHostRouteTimer();
            return;
          }
          declinePendingHostRoute();
          return;
        }
        armPendingHostRouteTimer();
      };

      document.addEventListener("DOMContentLoaded", resolvePendingHostRoute, { once: true });
      window.__codexhostDispatchHostRoute = (route, revision) => {
        if (typeof route !== "string" || route.length === 0) return;
        if (hostRouteListeners.size > 0) {
          deliverHostRoute(route);
          resolveHostRouteDispatch(revision, true);
          return;
        }
        pendingHostRoute = { route, revision };
        clearPendingHostRouteTimer();
        resolvePendingHostRoute();
      };
      window.__codexhostHostNavigation = Object.freeze({
        onRoute: (listener) => {
          if (typeof listener !== "function") return () => {};
          hostRouteListeners.add(listener);
          if (pendingHostRoute !== null) {
            const { route, revision } = pendingHostRoute;
            pendingHostRoute = null;
            clearPendingHostRouteTimer();
            try {
              listener(route);
            } catch {}
            resolveHostRouteDispatch(revision, true);
          }
          return () => {
            hostRouteListeners.delete(listener);
          };
        },
      });

      // Absolute paths of folders dropped from the desktop, for the exact local
      // home origin only (never SSH loopback tunnels). The Host checks each path.
      const nfc = (value) => String(value).normalize("NFC");
      let folderPath;
      if (isWindows) {
        // WebView2 reports a dropped File's path through
        // postMessageWithAdditionalObjects; the shell answers by request id.
        const pendingPaths = new Map();
        let nextPathRequest = 0;
        const settlePath = (id, path) => {
          const settle = pendingPaths.get(id);
          if (settle === undefined) return;
          pendingPaths.delete(id);
          settle(typeof path === "string" ? path : "");
        };
        window.__codexhostSettleDroppedPath = settlePath;
        // The shell answers from the File alone; the Host checks the name and contents.
        folderPath = (file) =>
          new Promise((resolve) => {
            const webview = window.chrome?.webview;
            if (
              !(file instanceof File) ||
              typeof webview?.postMessageWithAdditionalObjects !== "function"
            ) {
              resolve("");
              return;
            }
            const id = ++nextPathRequest;
            pendingPaths.set(id, resolve);
            setTimeout(() => settlePath(id, ""), 5000);
            try {
              webview.postMessageWithAdditionalObjects(
                JSON.stringify({ codexhostDroppedPath: id }),
                [file],
              );
            } catch {
              settlePath(id, "");
            }
          });
      } else {
        // The macOS and Linux drop hooks report the dragged entries before
        // WebKit dispatches the page's drop event (the script and the drop
        // travel in order to the same web process); they answer only that
        // event. The Host checks that each path is the dropped folder.
        let reported = [];
        let dropping = false;
        window.__codexhostReportDroppedPaths = (entries) => {
          reported = Array.isArray(entries)
            ? entries
                .filter(
                  (entry) =>
                    typeof entry?.name === "string" &&
                    typeof entry?.path === "string" &&
                    entry.path.length > 0 &&
                    entry.path.length <= 4096 &&
                    !/[\u0000-\u001f\u007f]/u.test(entry.path),
                )
                .slice(0, 256)
                .map((entry) => ({ name: nfc(entry.name), path: entry.path }))
            : [];
        };
        localDropListener = () => {
          dropping = true;
          setTimeout(() => {
            dropping = false;
            reported = [];
          }, 0);
        };
        window.addEventListener("drop", localDropListener, true);
        folderPath = (file) => {
          if (!dropping || !(file instanceof File)) return Promise.resolve("");
          // A name two dropped entries share cannot say which one this File is.
          const named = reported.filter((entry) => entry.name === nfc(file.name));
          return Promise.resolve(named.length === 1 ? named[0].path : "");
        };
      }
      // Files keep uploading as before: only folders get a path.
      window.__DSH_HOST_PATHS__ = Object.freeze({ pathFor: () => "", folderPath });
      stopLocalStartupDiagnostics = installLocalStartupDiagnostics();
    };

    const uninstallLocalOnlyBridges = () => {
      if (!localOnlyBridgesInstalled) return;
      localOnlyBridgesInstalled = false;
      stopLocalStartupDiagnostics?.();
      stopLocalStartupDiagnostics = null;
      if (localDropListener) {
        window.removeEventListener("drop", localDropListener, true);
        localDropListener = null;
      }
      delete window.__codexhostCodexDesktop;
      setWindowsBridge(false);
      delete window.__codexhostDispatchHostRoute;
      delete window.__codexhostHostNavigation;
      delete window.__codexhostSettleDroppedPath;
      delete window.__codexhostReportDroppedPaths;
      delete window.__DSH_HOST_PATHS__;
    };

    const applyHomeOrigin = (expectedOrigin) => {
      if (matchesExactOrigin(expectedOrigin)) {
        documentIsHomeOrigin = true;
        installActiveWebBridges(true);
        installLocalOnlyBridges();
      } else {
        documentIsHomeOrigin = false;
        uninstallLocalOnlyBridges();
      }
    };

    const applyActiveOrigin = (expectedOrigin, allowStreamDownloads) => {
      if (documentIsHomeOrigin) return;
      if (matchesExactOrigin(expectedOrigin)) {
        installActiveWebBridges(Boolean(allowStreamDownloads));
      } else {
        uninstallActiveWebBridges();
      }
    };

    applyHomeOrigin(homeOrigin);
    window.__codexhostSyncHomeOrigin = (nonce, expectedOrigin) => {
      if (
        typeof homeOriginNonce !== "string" ||
        homeOriginNonce.length === 0 ||
        nonce !== homeOriginNonce
      ) {
        return;
      }
      applyHomeOrigin(expectedOrigin);
    };
    window.__codexhostSyncActiveOrigin = (nonce, expectedOrigin, allowStreamDownloads, sequence) => {
      if (
        typeof activeOriginNonce !== "string" ||
        activeOriginNonce.length === 0 ||
        nonce !== activeOriginNonce
      ) {
        return;
      }
      if (typeof sequence === "number" && Number.isFinite(sequence)) {
        if (sequence < activeOriginSequence) return;
        activeOriginSequence = sequence;
      }
      applyActiveOrigin(expectedOrigin, allowStreamDownloads);
    };
