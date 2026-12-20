import Cocoa
import WebKit

final class AppDelegate: NSObject, NSApplicationDelegate, NSWindowDelegate, WKNavigationDelegate, WKUIDelegate {
    private let defaultPort: Int = 19377
    private var activePort: Int = 19377
    private var serverProcess: Process?
    private var ownsServerProcess: Bool = false

    private var window: NSWindow!
    private var webView: WKWebView!
    private var statusItem: NSStatusItem!

    private var baseURL: URL {
        URL(string: "http://127.0.0.1:\(activePort)")!
    }

    private var logFileURL: URL {
        let logsDir = FileManager.default.homeDirectoryForCurrentUser
            .appendingPathComponent("Library/Logs/Pistachio", isDirectory: true)
        try? FileManager.default.createDirectory(at: logsDir, withIntermediateDirectories: true)
        return logsDir.appendingPathComponent("pistachio.log")
    }

    func applicationDidFinishLaunching(_ notification: Notification) {
        setupMainMenu()
        setupStatusBarItem()
        setupWindow()
        loadLoadingSplash()
        startOrAttachServer()
    }

    func applicationShouldHandleReopen(_ sender: NSApplication, hasVisibleWindows flag: Bool) -> Bool {
        if !flag {
            window.makeKeyAndOrderFront(nil)
        }
        NSApp.activate(ignoringOtherApps: true)
        return true
    }

    func applicationWillTerminate(_ notification: Notification) {
        if ownsServerProcess, let proc = serverProcess, proc.isRunning {
            proc.terminate()
            let deadline = Date().addingTimeInterval(3.0)
            while proc.isRunning && Date() < deadline {
                Thread.sleep(forTimeInterval: 0.05)
            }
            if proc.isRunning {
                kill(proc.processIdentifier, SIGKILL)
            }
        }
    }

    // MARK: - Window & WebView

    private func setupWindow() {
        let frame = NSRect(x: 0, y: 0, width: 1320, height: 860)
        window = NSWindow(
            contentRect: frame,
            styleMask: [.titled, .closable, .miniaturizable, .resizable, .fullSizeContentView],
            backing: .buffered,
            defer: false
        )
        window.title = "Pistachio"
        window.titlebarAppearsTransparent = true
        window.backgroundColor = NSColor(red: 0.035, green: 0.043, blue: 0.039, alpha: 1.0)
        window.appearance = NSAppearance(named: .darkAqua)
        window.minSize = NSSize(width: 960, height: 640)
        window.center()
        window.setFrameAutosaveName("PistachioMainWindow")
        window.isReleasedWhenClosed = false
        window.delegate = self

        let config = WKWebViewConfiguration()
        config.preferences.setValue(true, forKey: "developerExtrasEnabled")
        webView = WKWebView(frame: frame, configuration: config)
        webView.navigationDelegate = self
        webView.uiDelegate = self
        webView.setValue(false, forKey: "drawsBackground")
        webView.autoresizingMask = [.width, .height]

        window.contentView = webView
        window.makeKeyAndOrderFront(nil)
        NSApp.activate(ignoringOtherApps: true)
    }

    private func loadLoadingSplash() {
        let html = """
        <!doctype html>
        <html>
        <head>
          <meta charset="utf-8" />
          <style>
            html, body {
              margin: 0; padding: 0; width: 100%; height: 100%;
              background: #090b0a; color: #f4f4f5;
              font-family: -apple-system, BlinkMacSystemFont, "SF Pro Text", sans-serif;
              display: flex; align-items: center; justify-content: center;
            }
            .wrap { text-align: center; }
            .logo {
              width: 64px; height: 64px; margin: 0 auto 18px;
              filter: drop-shadow(0 0 22px rgba(52, 211, 153, 0.35));
              animation: pulse 1.8s ease-in-out infinite;
            }
            h1 { font-size: 18px; font-weight: 600; letter-spacing: 0.1em; margin: 0 0 8px; }
            p { font-size: 13px; color: #a1a1aa; margin: 0; }
            @keyframes pulse { 0%, 100% { opacity: 0.8; transform: scale(0.97); } 50% { opacity: 1; transform: scale(1.03); } }
          </style>
        </head>
        <body>
          <div class="wrap">
            <svg class="logo" viewBox="0 0 64 64" fill="none" xmlns="http://www.w3.org/2000/svg">
              <defs>
                <linearGradient id="bg" x1="8" y1="6" x2="56" y2="58" gradientUnits="userSpaceOnUse"><stop offset="0%" stop-color="#1E2528"/><stop offset="100%" stop-color="#0B1012"/></linearGradient>
                <linearGradient id="shellL" x1="16" y1="12" x2="32" y2="52" gradientUnits="userSpaceOnUse"><stop offset="0%" stop-color="#86EFAC"/><stop offset="50%" stop-color="#34D399"/><stop offset="100%" stop-color="#10B981"/></linearGradient>
                <linearGradient id="shellR" x1="32" y1="12" x2="48" y2="52" gradientUnits="userSpaceOnUse"><stop offset="0%" stop-color="#6EE7B7"/><stop offset="55%" stop-color="#22C55E"/><stop offset="100%" stop-color="#059669"/></linearGradient>
                <radialGradient id="core" cx="46%" cy="44%" r="55%"><stop offset="0%" stop-color="#ECFDF5"/><stop offset="52%" stop-color="#6EE7B7"/><stop offset="100%" stop-color="#10B981"/></radialGradient>
              </defs>
              <rect width="64" height="64" rx="14.5" fill="url(#bg)"/>
              <rect x="0.75" y="0.75" width="62.5" height="62.5" rx="13.75" stroke="#34D399" stroke-opacity="0.22" stroke-width="1.5"/>
              <path d="M29.4 13.5C29.4 12.6 28.5 12 27.6 12.3C19.6 15.1 14 22.8 14 32C14 41.2 19.6 48.9 27.6 51.7C28.5 52 29.4 51.4 29.4 50.5V41.9C29.4 40.3 28.6 38.8 27.3 37.9C25.2 36.5 23.8 34.4 23.8 32C23.8 29.6 25.2 27.5 27.3 26.1C28.6 25.2 29.4 23.7 29.4 22.1V13.5Z" fill="url(#shellL)"/>
              <path d="M34.6 13.5C34.6 12.6 35.5 12 36.4 12.3C44.4 15.1 50 22.8 50 32C50 41.2 44.4 48.9 36.4 51.7C35.5 52 34.6 51.4 34.6 50.5V41.9C34.6 40.3 35.4 38.8 36.7 37.9C38.8 36.5 40.2 34.4 40.2 32C40.2 29.6 38.8 27.5 36.7 26.1C35.4 25.2 34.6 23.7 34.6 22.1V13.5Z" fill="url(#shellR)"/>
              <circle cx="32" cy="32" r="5.2" fill="url(#core)"/>
            </svg>
            <h1>PISTACHIO</h1>
            <p>Starting local Morpheus P2P gateway on 127.0.0.1:\(defaultPort)...</p>
          </div>
        </body>
        </html>
        """
        webView.loadHTMLString(html, baseURL: nil)
    }

    private func showErrorPage(_ message: String) {
        let escaped = message
            .replacingOccurrences(of: "&", with: "&amp;")
            .replacingOccurrences(of: "<", with: "&lt;")
            .replacingOccurrences(of: ">", with: "&gt;")
        let html = """
        <!doctype html>
        <html>
        <head>
          <meta charset="utf-8" />
          <style>
            html, body {
              margin: 0; padding: 32px; background: #090b0a; color: #f4f4f5;
              font-family: -apple-system, BlinkMacSystemFont, "SF Pro Text", sans-serif;
            }
            .card {
              max-width: 640px; margin: 64px auto; padding: 24px;
              background: #111513; border: 1px solid #232b26; border-radius: 6px;
            }
            h1 { font-size: 18px; margin: 0 0 10px; color: #f87171; }
            pre {
              background: #090b0a; border: 1px solid #232b26; padding: 12px;
              border-radius: 4px; overflow-x: auto; font-size: 12px; color: #d4d4d8;
            }
          </style>
        </head>
        <body>
          <div class="card">
            <h1>Failed to start Pistachio gateway</h1>
            <pre>\(escaped)</pre>
            <p style="font-size:12px;color:#a1a1aa;">Log file: \(logFileURL.path)</p>
          </div>
        </body>
        </html>
        """
        DispatchQueue.main.async {
            self.webView.loadHTMLString(html, baseURL: nil)
        }
    }

    // MARK: - Embedded Server Lifecycle

    private func startOrAttachServer() {
        DispatchQueue.global(qos: .userInitiated).async {
            if self.isGatewayHealthy(port: self.defaultPort) {
                self.activePort = self.defaultPort
                self.ownsServerProcess = false
                self.loadDashboard()
                return
            }

            guard let binaryURL = Bundle.main.url(forResource: "pistachio", withExtension: nil) else {
                self.showErrorPage("Bundled pistachio binary missing from Pistachio.app/Contents/Resources/pistachio.")
                return
            }

            let proc = Process()
            proc.executableURL = binaryURL
            proc.arguments = ["serve", "--port", "\(self.defaultPort)"]

            var env = ProcessInfo.processInfo.environment
            if env["RUST_LOG"] == nil {
                env["RUST_LOG"] = "info"
            }
            proc.environment = env

            FileManager.default.createFile(atPath: self.logFileURL.path, contents: nil)
            if let logHandle = try? FileHandle(forWritingTo: self.logFileURL) {
                logHandle.seekToEndOfFile()
                proc.standardOutput = logHandle
                proc.standardError = logHandle
            }

            do {
                try proc.run()
                self.serverProcess = proc
                self.ownsServerProcess = true
                self.activePort = self.defaultPort
            } catch {
                self.showErrorPage("Could not launch pistachio serve: \(error.localizedDescription)")
                return
            }

            let deadline = Date().addingTimeInterval(45.0)
            while Date() < deadline {
                if !proc.isRunning {
                    let tail = (try? String(contentsOf: self.logFileURL, encoding: .utf8))?.suffix(1500) ?? ""
                    self.showErrorPage("pistachio serve exited early (code \(proc.terminationStatus)).\n\n\(tail)")
                    return
                }
                if self.isGatewayHealthy(port: self.activePort) {
                    self.loadDashboard()
                    return
                }
                Thread.sleep(forTimeInterval: 0.2)
            }

            self.showErrorPage("Timed out waiting for http://127.0.0.1:\(self.activePort)/ to become ready.")
        }
    }

    private func isGatewayHealthy(port: Int) -> Bool {
        // Polling "/" returns 503 during the initial bootstrap phase and 200 OK
        // as soon as normal mode, first-run wallet setup mode, or error mode
        // is ready to render the embedded dashboard.
        guard let url = URL(string: "http://127.0.0.1:\(port)/") else { return false }
        let sem = DispatchSemaphore(value: 0)
        var ok = false
        var req = URLRequest(url: url)
        req.timeoutInterval = 1.0
        let task = URLSession.shared.dataTask(with: req) { _, response, _ in
            if let http = response as? HTTPURLResponse, (200...299).contains(http.statusCode) {
                ok = true
            }
            sem.signal()
        }
        task.resume()
        _ = sem.wait(timeout: .now() + 1.2)
        return ok
    }

    private func loadDashboard() {
        DispatchQueue.main.async {
            self.webView.load(URLRequest(url: self.baseURL))
        }
    }

    // MARK: - External Links

    func webView(
        _ webView: WKWebView,
        decidePolicyFor navigationAction: WKNavigationAction,
        decisionHandler: @escaping (WKNavigationActionPolicy) -> Void
    ) {
        guard let url = navigationAction.request.url else {
            decisionHandler(.allow)
            return
        }
        let host = url.host ?? ""
        let isLocal = host == "127.0.0.1" || host == "localhost" || url.scheme == "about" || url.scheme == "data"
        if !isLocal && (url.scheme == "http" || url.scheme == "https") {
            NSWorkspace.shared.open(url)
            decisionHandler(.cancel)
            return
        }
        decisionHandler(.allow)
    }

    func webView(
        _ webView: WKWebView,
        createWebViewWith configuration: WKWebViewConfiguration,
        for navigationAction: WKNavigationAction,
        windowFeatures: WKWindowFeatures
    ) -> WKWebView? {
        if let url = navigationAction.request.url {
            NSWorkspace.shared.open(url)
        }
        return nil
    }

    // MARK: - Menus & Status Bar

    private func setupMainMenu() {
        let mainMenu = NSMenu()

        let appMenuItem = NSMenuItem()
        mainMenu.addItem(appMenuItem)
        let appMenu = NSMenu()
        appMenu.addItem(withTitle: "About Pistachio", action: #selector(NSApplication.orderFrontStandardAboutPanel(_:)), keyEquivalent: "")
        appMenu.addItem(.separator())
        appMenu.addItem(withTitle: "Hide Pistachio", action: #selector(NSApplication.hide(_:)), keyEquivalent: "h")
        appMenu.addItem(.separator())
        appMenu.addItem(withTitle: "Quit Pistachio", action: #selector(NSApplication.terminate(_:)), keyEquivalent: "q")
        appMenuItem.submenu = appMenu

        let editMenuItem = NSMenuItem()
        mainMenu.addItem(editMenuItem)
        let editMenu = NSMenu(title: "Edit")
        editMenu.addItem(withTitle: "Undo", action: Selector(("undo:")), keyEquivalent: "z")
        editMenu.addItem(withTitle: "Redo", action: Selector(("redo:")), keyEquivalent: "Z")
        editMenu.addItem(.separator())
        editMenu.addItem(withTitle: "Cut", action: #selector(NSText.cut(_:)), keyEquivalent: "x")
        editMenu.addItem(withTitle: "Copy", action: #selector(NSText.copy(_:)), keyEquivalent: "c")
        editMenu.addItem(withTitle: "Paste", action: #selector(NSText.paste(_:)), keyEquivalent: "v")
        editMenu.addItem(withTitle: "Select All", action: #selector(NSText.selectAll(_:)), keyEquivalent: "a")
        editMenuItem.submenu = editMenu

        let viewMenuItem = NSMenuItem()
        mainMenu.addItem(viewMenuItem)
        let viewMenu = NSMenu(title: "View")
        viewMenu.addItem(withTitle: "Reload", action: #selector(reloadDashboard), keyEquivalent: "r")
        viewMenu.addItem(withTitle: "Open in Browser", action: #selector(openInBrowser), keyEquivalent: "o")
        viewMenuItem.submenu = viewMenu

        NSApp.mainMenu = mainMenu
    }

    private func setupStatusBarItem() {
        statusItem = NSStatusBar.system.statusItem(withLength: NSStatusItem.variableLength)
        statusItem.button?.title = "Pistachio"
        if let symbol = NSImage(systemSymbolName: "network", accessibilityDescription: "Pistachio") {
            symbol.isTemplate = true
            statusItem.button?.image = symbol
            statusItem.button?.title = ""
        }

        let menu = NSMenu()
        menu.addItem(withTitle: "Open Pistachio", action: #selector(showWindow), keyEquivalent: "")
        menu.addItem(withTitle: "Open in Browser", action: #selector(openInBrowser), keyEquivalent: "")
        menu.addItem(.separator())
        menu.addItem(withTitle: "Copy OpenAI Base URL", action: #selector(copyOpenAIURL), keyEquivalent: "")
        menu.addItem(withTitle: "Copy Anthropic Base URL", action: #selector(copyAnthropicURL), keyEquivalent: "")
        menu.addItem(withTitle: "Open Gateway Logs", action: #selector(openLogs), keyEquivalent: "")
        menu.addItem(.separator())
        menu.addItem(withTitle: "Quit Pistachio", action: #selector(NSApplication.terminate(_:)), keyEquivalent: "q")
        statusItem.menu = menu
    }

    @objc private func showWindow() {
        window.makeKeyAndOrderFront(nil)
        NSApp.activate(ignoringOtherApps: true)
    }

    @objc private func reloadDashboard() {
        webView.reload()
    }

    @objc private func openInBrowser() {
        NSWorkspace.shared.open(baseURL)
    }

    @objc private func copyOpenAIURL() {
        NSPasteboard.general.clearContents()
        NSPasteboard.general.setString("\(baseURL.absoluteString)/inference/v1", forType: .string)
    }

    @objc private func copyAnthropicURL() {
        NSPasteboard.general.clearContents()
        NSPasteboard.general.setString("\(baseURL.absoluteString)/inference", forType: .string)
    }

    @objc private func openLogs() {
        NSWorkspace.shared.open(logFileURL)
    }
}

let app = NSApplication.shared
let delegate = AppDelegate()
app.setActivationPolicy(.regular)
app.delegate = delegate
app.run()
