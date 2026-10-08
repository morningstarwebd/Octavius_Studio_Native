// Octavius Studio — CEF native browser host.
//
// See include/octavius_cef.h for the boundary contract.
//
// Threading model: CEF runs with `multi_threaded_message_loop = true`, so it
// owns its own browser UI thread while the host (Tauri) keeps its own main
// loop. Every call that touches a `CefBrowser` is marshalled onto CEF's UI
// thread with `PostToUiAndWait`; state reads (`session_info`, downloads) are
// mutex-protected and safe from any thread.
//
// This file owns:
//   - CEF initialisation with an Octavius-owned persistent Chromium profile,
//   - one Chrome-runtime browser embedded as a child of the Octavius window,
//   - a CDP bridge so the existing Rust perception/actuation layer is unchanged,
//   - download / permission / request handlers that surface Octavius policy.

#include "octavius_cef.h"

#include <windows.h>
#include <commctrl.h>
#pragma comment(lib, "comctl32.lib")

#include <chrono>
#include <condition_variable>
#include <cstdio>
#include <cstring>
#include <functional>
#include <map>
#include <set>
#include <utility>
#include <memory>
#include <mutex>
#include <string>
#include <thread>
#include <vector>
#include <atomic>
#include <cstdlib>

#include "include/cef_app.h"
#include "include/cef_browser.h"
#include "include/cef_client.h"
#include "include/cef_command_line.h"
#include "include/cef_devtools_message_observer.h"
#include "include/cef_display_handler.h"
#include "include/cef_download_handler.h"
#include "include/cef_keyboard_handler.h"
#include "include/cef_life_span_handler.h"
#include "include/cef_load_handler.h"
#include "include/cef_parser.h"
#include "include/cef_permission_handler.h"
#include "include/cef_request_handler.h"
#include "include/cef_task.h"
#include "include/cef_version.h"
#include "include/base/cef_bind.h"
#include "include/base/cef_callback.h"
#include "include/views/cef_box_layout.h"
#include "include/views/cef_browser_view.h"
#include "include/views/cef_browser_view_delegate.h"
#include "include/views/cef_button_delegate.h"
#include "include/views/cef_label_button.h"
#include "include/views/cef_panel.h"
#include "include/views/cef_textfield.h"
#include "include/views/cef_textfield_delegate.h"
#include "include/views/cef_window.h"
#include "include/views/cef_window_delegate.h"
#include "include/wrapper/cef_closure_task.h"
#include "include/wrapper/cef_helpers.h"

namespace {

const char* kDefaultUrl = "https://duckduckgo.com/";

// ---------------------------------------------------------------------------
// Diagnostics
// ---------------------------------------------------------------------------

void Trace(const char* stage) {
  HANDLE h = CreateFileA(
      "C:\\Users\\jishu\\AppData\\Local\\Temp\\opencode\\cef\\octavius_trace.txt",
      FILE_APPEND_DATA, FILE_SHARE_READ | FILE_SHARE_WRITE, nullptr,
      OPEN_ALWAYS, FILE_ATTRIBUTE_NORMAL, nullptr);
  if (h == INVALID_HANDLE_VALUE) return;
  DWORD written = 0;
  SetFilePointer(h, 0, nullptr, FILE_END);
  WriteFile(h, stage, (DWORD)strlen(stage), &written, nullptr);
  WriteFile(h, "\r\n", 2, &written, nullptr);
  CloseHandle(h);
}

int64_t NowMs() {
  return std::chrono::duration_cast<std::chrono::milliseconds>(
             std::chrono::steady_clock::now().time_since_epoch())
      .count();
}

// ---------------------------------------------------------------------------
// JSON helpers (camelCase keys, matching the Rust client).
// ---------------------------------------------------------------------------

std::string JsonEscape(const std::string& value) {
  std::string out;
  out.reserve(value.size() + 2);
  out.push_back('"');
  for (unsigned char c : value) {
    switch (c) {
      case '"': out += "\\\""; break;
      case '\\': out += "\\\\"; break;
      case '\n': out += "\\n"; break;
      case '\r': out += "\\r"; break;
      case '\t': out += "\\t"; break;
      default:
        if (c < 0x20) {
          char buf[8];
          snprintf(buf, sizeof(buf), "\\u%04x", c);
          out += buf;
        } else {
          out.push_back(static_cast<char>(c));
        }
    }
  }
  out.push_back('"');
  return out;
}

char* Dup(const std::string& value) {
  char* out = static_cast<char*>(malloc(value.size() + 1));
  if (!out) return nullptr;
  memcpy(out, value.data(), value.size());
  out[value.size()] = '\0';
  return out;
}

// ---------------------------------------------------------------------------
// Host state
// ---------------------------------------------------------------------------

struct Tab {
  std::string id;
  int browser_id = 0;
  std::string url;
  std::string title;
  bool loading = false;
  bool ready = false;
  uint64_t created_seq = 0;
};

struct HostState {
  std::recursive_mutex mutex;
  bool initialized = false;
  bool shutting_down = false;
  void* parent_window = nullptr;
  std::string profile_dir;
  uint64_t session_generation = 0;
  uint64_t view_seq = 0;
  uint64_t created_seq = 0;
  bool visible = false;
  bool ensure_called = false;
  CefRect bounds;
  std::string active_tab_id;
  std::vector<Tab> tabs;

  // Browser readiness: signalled by OnAfterCreated.
  std::mutex ready_mutex;
  std::condition_variable ready_cv;
  bool browser_ready = false;

  // CDP request bookkeeping.
  struct CdpWaiter {
    std::condition_variable cv;
    bool done = false;
    bool success = false;
    std::string result;
  };
  std::mutex cdp_mutex;
  int next_cdp_id = 1;
  // Keyed by (browser id, message id): CEF numbers messages per browser, so
  // two tabs can legitimately use the same message id at the same time.
  std::map<std::pair<int, int>, std::shared_ptr<CdpWaiter>> cdp_waiters;
  std::vector<std::string> event_queue;

  // Downloads ledger.
  struct Download {
    std::string id;
    std::string filename;
    std::string url;
    std::string path;
    std::string state;
    std::string tab_id;
    int64_t received = 0;
    int64_t total = 0;
  };
  std::mutex download_mutex;
  std::map<uint32_t, Download> downloads;
  uint32_t download_seq = 0;

  // Popup policy: "same_browser" (default), "allow_window", or "deny".
  std::mutex policy_mutex;
  std::string popup_policy = "same_browser";

  // Outstanding HTTP basic/digest auth challenges (count + last origin).
  std::mutex auth_mutex;
  int auth_pending = 0;
  std::string auth_last_origin;

  // Input attribution (Phase 7). Advance `human_seq` only on a deliberate
  // human action observed on the browser child, outside an agent window.
  std::atomic<uint64_t> human_seq{0};
  std::atomic<int64_t> agent_window_until_ms{0};
  std::atomic<int> agent_window_ms{750};

  // Native input watchdog: a subclass + thread that promotes human input.
  std::atomic<bool> input_watch_running{false};
  HWND watched_child = nullptr;
};

HostState& State() {
  static HostState* state = new HostState();
  return *state;
}

// Live CEF browsers by CEF browser id. Each logical tab owns exactly one.
// Lock order: HostState::mutex before g_browser_mutex, never the reverse.
std::mutex g_browser_mutex;
std::condition_variable g_browser_cv;
std::map<int, CefRefPtr<CefBrowser>> g_browsers;
std::map<int, CefRefPtr<CefRegistration>> g_registrations;
std::set<int> g_closing;
std::mutex g_create_mutex;

CefRefPtr<CefBrowser> BrowserById(int browser_id) {
  std::lock_guard<std::mutex> lock(g_browser_mutex);
  auto it = g_browsers.find(browser_id);
  return it == g_browsers.end() ? nullptr : it->second;
}

// Any live browser not yet claimed by a tab record (the initial browser, or
// a replacement after every tab was closed).
CefRefPtr<CefBrowser> UnclaimedBrowser() {
  HostState& state = State();
  std::lock_guard<std::recursive_mutex> state_lock(state.mutex);
  std::lock_guard<std::mutex> lock(g_browser_mutex);
  for (const auto& entry : g_browsers) {
    if (g_closing.count(entry.first)) continue;
    bool claimed = false;
    for (const Tab& tab : state.tabs) {
      if (tab.browser_id == entry.first) claimed = true;
    }
    if (!claimed) return entry.second;
  }
  return nullptr;
}

// Resolve a tab id to its own browser. An empty/null id means the active tab.
CefRefPtr<CefBrowser> GetBrowserForTab(const char* tab_id) {
  HostState& state = State();
  int browser_id = 0;
  {
    std::lock_guard<std::recursive_mutex> lock(state.mutex);
    std::string wanted = (tab_id && *tab_id) ? tab_id : state.active_tab_id;
    for (const Tab& tab : state.tabs) {
      if (tab.id == wanted) browser_id = tab.browser_id;
    }
  }
  if (browser_id == 0) return nullptr;
  return BrowserById(browser_id);
}

CefRefPtr<CefBrowser> GetBrowser() { return GetBrowserForTab(nullptr); }

// Run `work` on CEF's browser UI thread and wait for it to finish.
void PostToUiAndWait(const std::function<void()>& work) {
  if (CefCurrentlyOn(TID_UI)) {
    work();
    return;
  }
  struct Once {
    std::mutex m;
    std::condition_variable cv;
    bool done = false;
  };
  auto once = std::make_shared<Once>();
  CefPostTask(TID_UI, CefCreateClosureTask(base::BindOnce(
                          [](std::function<void()> fn, std::shared_ptr<Once> s) {
                            fn();
                            std::lock_guard<std::mutex> lock(s->m);
                            s->done = true;
                            s->cv.notify_all();
                          },
                          std::function<void()>(work), once)));
  std::unique_lock<std::mutex> lock(once->m);
  once->cv.wait(lock, [&] { return once->done; });
}

// ---------------------------------------------------------------------------
// Views delegates
// ---------------------------------------------------------------------------

// Chrome-runtime window hosting the one browser view.
class OctaviusWindowDelegate : public CefWindowDelegate {
 public:
  explicit OctaviusWindowDelegate(CefRefPtr<CefBrowserView> browser_view)
      : browser_view_(browser_view) {}

  void OnWindowCreated(CefRefPtr<CefWindow> window) override {
    window->AddChildView(browser_view_);
    window->Show();
  }

  void OnWindowDestroyed(CefRefPtr<CefWindow> window) override {
    browser_view_ = nullptr;
  }

  bool CanClose(CefRefPtr<CefWindow> window) override {
    CefRefPtr<CefBrowser> browser = browser_view_->GetBrowser();
    if (browser) return browser->GetHost()->TryCloseBrowser();
    return true;
  }

  CefSize GetPreferredSize(CefRefPtr<CefView> view) override {
    return CefSize(1200, 800);
  }

  cef_runtime_style_t GetWindowRuntimeStyle() override {
    return CEF_RUNTIME_STYLE_CHROME;
  }

 private:
  CefRefPtr<CefBrowserView> browser_view_;
  IMPLEMENT_REFCOUNTING(OctaviusWindowDelegate);
};

class OctaviusBrowserViewDelegate : public CefBrowserViewDelegate {
 public:
  OctaviusBrowserViewDelegate() = default;

  bool OnPopupBrowserViewCreated(CefRefPtr<CefBrowserView> browser_view,
                                 CefRefPtr<CefBrowserView> popup_browser_view,
                                 bool is_devtools) override {
    CefWindow::CreateTopLevelWindow(
        new OctaviusWindowDelegate(popup_browser_view));
    return true;
  }

  cef_runtime_style_t GetBrowserRuntimeStyle() override {
    return CEF_RUNTIME_STYLE_CHROME;
  }

 private:
  IMPLEMENT_REFCOUNTING(OctaviusBrowserViewDelegate);
};

// ---------------------------------------------------------------------------
// CEF application object
// ---------------------------------------------------------------------------

class OctaviusApp : public CefApp, public CefBrowserProcessHandler {
 public:
  OctaviusApp() = default;

  CefRefPtr<CefBrowserProcessHandler> GetBrowserProcessHandler() override {
    return this;
  }

  void OnBeforeCommandLineProcessing(
      const CefString& process_type,
      CefRefPtr<CefCommandLine> command_line) override {
    // Chrome-runtime only routes HTTP auth challenges to
    // CefRequestHandler::GetAuthCredentials (our native dialog) with this
    // switch; otherwise Chrome's own prompt cancels the request.
    if (process_type.empty()) {
      command_line->AppendSwitch("disable-chrome-login-prompt");
    }
  }

  void OnBeforeChildProcessLaunch(
      CefRefPtr<CefCommandLine> command_line) override {
    // The auth challenge can be serviced from a service process; every child
    // must carry the same switch or Chrome keeps its own login prompt.
    command_line->AppendSwitch("disable-chrome-login-prompt");
  }

  void OnContextInitialized() override {
    // Multi-threaded loop: CEF's UI thread is live here, so the first browser
    // is created now. `octavius_cef_ensure`/`initialize` wait for the signal.
    // Use the CEF Views hierarchy the same way cefsimple proves Chrome
    // runtime: a CefWindow (host of Chrome UI) with a CefBrowserView.
    // We do NOT use SetAsChild on an external HWND: that path does not
    // compose with the Chrome-runtime Views window decorations.
    CefBrowserSettings browser_settings;
    CefRefPtr<CefClient> client = CreateHostClient();
    HostState& state = State();
    // Chrome runtime: every tab is a CefBrowserView inside a real CefWindow.
    // The native HWND is re-parented into Tauri in OnAfterCreated via
    // EmbedWindowIntoParent; we do not use SetAsChild here because the Chrome
    // Views decorations do not compose with it.
    (void)state.parent_window;
    CefRefPtr<CefBrowserView> browser_view = CefBrowserView::CreateBrowserView(
        client.get(), kDefaultUrl, browser_settings, nullptr, nullptr,
        new OctaviusBrowserViewDelegate());

    CefWindow::CreateTopLevelWindow(new OctaviusWindowDelegate(browser_view));
    Trace("OnContextInitialized: CreateTopLevelWindow issued");
  }

  static int RunSubProcess(CefMainArgs& args) {
    CefRefPtr<OctaviusApp> app(new OctaviusApp());
    return CefExecuteProcess(args, app.get(), nullptr);
  }

  static CefRefPtr<CefClient> CreateHostClient();

 private:
  IMPLEMENT_REFCOUNTING(OctaviusApp);
};

// ---------------------------------------------------------------------------
// Input attribution (Phase 7)
// ---------------------------------------------------------------------------

// Advance the human sequence when a deliberate action lands outside an agent
// window. Called from the keyboard handler and the native input watchdog.
void NoteHumanSignal() {
  HostState& state = State();
  int64_t now = NowMs();
  int64_t until = state.agent_window_until_ms.load(std::memory_order_relaxed);
  if (now < until) {
    Trace("human signal suppressed (agent window)");
    return;  // inside the agent's suppression window
  }
  uint64_t seq = state.human_seq.fetch_add(1, std::memory_order_relaxed) + 1;
  Trace(("human signal accepted seq=" + std::to_string(seq)).c_str());
}

// A click on the browser child is the other deliberate signal. The native
// watchdog subclass forwards WM_LBUTTONDOWN/WM_RBUTTONDOWN here.
LRESULT CALLBACK InputWatchProc(HWND hwnd, UINT msg, WPARAM wparam,
                                LPARAM lparam, UINT_PTR subclass_id,
                                DWORD_PTR ref_data) {
  if (msg == WM_LBUTTONDOWN || msg == WM_RBUTTONDOWN ||
      msg == WM_MBUTTONDOWN || msg == WM_XBUTTONDOWN) {
    NoteHumanSignal();
  }
  return DefSubclassProc(hwnd, msg, wparam, lparam);
}

// Attach the input watchdog to a browser child HWND, once.
void AttachInputWatch(HWND child) {
  if (!child) return;
  HostState& state = State();
  HWND previous = state.watched_child;
  if (previous == child) return;
  state.watched_child = child;
  SetWindowSubclass(child, InputWatchProc, 1, 0);
  Trace("input watch attached");
}

// Native hosting fix: the CEF Chrome-runtime window is created top-level
// (Chrome Views decorations do not compose with SetAsChild), then immediately
// re-parented into the Tauri main window so it appears inside the Octavius
// browser workspace without a second taskbar entry.
void EmbedWindowIntoParent(HWND hwnd) {
  HostState& state = State();
  HWND parent;
  {
    std::lock_guard<std::recursive_mutex> lock(state.mutex);
    parent = static_cast<HWND>(state.parent_window);
  }
  if (!hwnd || !parent) return;
  LONG_PTR style = GetWindowLongPtr(hwnd, GWL_STYLE);
  style &= ~(WS_POPUP | WS_CAPTION | WS_THICKFRAME | WS_MINIMIZEBOX |
             WS_MAXIMIZEBOX | WS_SYSMENU);
  style |= WS_CHILD | WS_VISIBLE;
  SetWindowLongPtr(hwnd, GWL_STYLE, style);
  LONG_PTR ex = GetWindowLongPtr(hwnd, GWL_EXSTYLE);
  ex &= ~(WS_EX_APPWINDOW | WS_EX_TOOLWINDOW);
  SetWindowLongPtr(hwnd, GWL_EXSTYLE, ex);
  SetParent(hwnd, parent);
  SetWindowPos(hwnd, HWND_TOP, 0, 0, 0, 0,
               SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED);
  Trace("CEF window reparented into Octavius");
}

// ---------------------------------------------------------------------------
// HTTP basic/digest auth prompt (Phase 7): a native CEF Views dialog
// ---------------------------------------------------------------------------

class AuthDialog : public CefWindowDelegate,
                   public CefTextfieldDelegate,
                   public CefButtonDelegate {
 public:
  AuthDialog(const std::string& origin, CefRefPtr<CefAuthCallback> callback)
      : origin_(origin), callback_(callback) {}

  void OnWindowCreated(CefRefPtr<CefWindow> window) override {
    window_ = window;
    window->SetTitle(CefString("Sign in - " + origin_));

    CefRefPtr<CefPanel> panel = CefPanel::CreatePanel(nullptr);
    panel->SetToBoxLayout(CefBoxLayoutSettings());

    CefRefPtr<CefLabelButton> origin_label =
        CefLabelButton::CreateLabelButton(nullptr, CefString(origin_));
    panel->AddChildView(origin_label);

    username_ = CefTextfield::CreateTextfield(this);
    username_->SetPlaceholderText(CefString("Username"));
    panel->AddChildView(username_);

    password_ = CefTextfield::CreateTextfield(this);
    password_->SetPasswordInput(true);
    password_->SetPlaceholderText(CefString("Password"));
    panel->AddChildView(password_);

    CefRefPtr<CefPanel> buttons = CefPanel::CreatePanel(nullptr);
    buttons->SetToBoxLayout(CefBoxLayoutSettings());
    CefBoxLayoutSettings horizontal;
    horizontal.horizontal = 1;
    buttons->SetToBoxLayout(horizontal);
    sign_in_ = CefLabelButton::CreateLabelButton(this, "Sign in");
    cancel_ = CefLabelButton::CreateLabelButton(this, "Cancel");
    buttons->AddChildView(sign_in_);
    buttons->AddChildView(cancel_);
    panel->AddChildView(buttons);

    window->AddChildView(panel);
    window->CenterWindow(CefSize(360, 220));
    window->Show();
    username_->RequestFocus();
  }

  void OnWindowDestroyed(CefRefPtr<CefWindow> window) override {
    // The window closed without a decision: cancel the challenge so the
    // request does not hang, and clear the pending count exactly once.
    CefRefPtr<CefAuthCallback> callback;
    {
      std::lock_guard<std::mutex> lock(mutex_);
      callback = callback_;
      callback_ = nullptr;
    }
    if (callback) {
      callback->Cancel();
      Trace("auth dialog closed without decision (cancelled)");
      HostState& state = State();
      std::lock_guard<std::mutex> lock(state.auth_mutex);
      if (state.auth_pending > 0) state.auth_pending--;
    }
    window_ = nullptr;
  }

  cef_runtime_style_t GetWindowRuntimeStyle() override {
    return CEF_RUNTIME_STYLE_CHROME;
  }

  // Grab the held callback and clear the pending count exactly once.
  CefRefPtr<CefAuthCallback> TakeCallback() {
    CefRefPtr<CefAuthCallback> callback;
    {
      std::lock_guard<std::mutex> lock(mutex_);
      callback = callback_;
      callback_ = nullptr;
    }
    if (callback) {
      HostState& state = State();
      std::lock_guard<std::mutex> lock(state.auth_mutex);
      if (state.auth_pending > 0) state.auth_pending--;
    }
    return callback;
  }

  void OnButtonPressed(CefRefPtr<CefButton> button) override {
    if (button.get() == sign_in_.get()) {
      CefRefPtr<CefAuthCallback> callback = TakeCallback();
      if (callback) {
        Trace(("auth Continue user=" + username_->GetText().ToString()).c_str());
        callback->Continue(username_->GetText(), password_->GetText());
      }
    } else {
      CefRefPtr<CefAuthCallback> callback = TakeCallback();
      if (callback) callback->Cancel();
    }
    if (window_) window_->Close();
  }

  void Cancel() {
    CefRefPtr<CefAuthCallback> callback = TakeCallback();
    if (callback) callback->Cancel();
    if (window_) window_->Close();
  }

 private:
  CefRefPtr<CefWindow> window_;
  CefRefPtr<CefTextfield> username_;
  CefRefPtr<CefTextfield> password_;
  CefRefPtr<CefLabelButton> sign_in_;
  CefRefPtr<CefLabelButton> cancel_;
  std::string origin_;
  std::mutex mutex_;
  CefRefPtr<CefAuthCallback> callback_;
  IMPLEMENT_REFCOUNTING(AuthDialog);
};

// ---------------------------------------------------------------------------
// DevTools bridge (CDP)
// ---------------------------------------------------------------------------

class DevToolsBridge : public CefDevToolsMessageObserver {
 public:
  DevToolsBridge() = default;

  void OnDevToolsMethodResult(CefRefPtr<CefBrowser> browser,
                              int message_id,
                              bool success,
                              const void* result,
                              size_t result_size) override {
    HostState& state = State();
    std::shared_ptr<HostState::CdpWaiter> waiter;
    {
      std::lock_guard<std::mutex> lock(state.cdp_mutex);
      auto it = state.cdp_waiters.find({browser->GetIdentifier(), message_id});
      if (it != state.cdp_waiters.end()) {
        waiter = it->second;
        state.cdp_waiters.erase(it);
      }
    }
    if (!waiter) return;
    {
      std::lock_guard<std::mutex> lock(state.cdp_mutex);
      waiter->success = success;
      waiter->result.assign(static_cast<const char*>(result), result_size);
      waiter->done = true;
    }
    waiter->cv.notify_all();
  }

  void OnDevToolsEvent(CefRefPtr<CefBrowser> browser,
                       const CefString& method,
                       const void* params,
                       size_t params_size) override {
    HostState& state = State();
    std::string json = "{\"browserId\":" + std::to_string(browser->GetIdentifier()) +
                       ",\"method\":" + JsonEscape(method.ToString()) +
                       ",\"params\":" +
                       std::string(static_cast<const char*>(params), params_size) +
                       "}";
    std::lock_guard<std::mutex> lock(state.cdp_mutex);
    if (state.event_queue.size() >= 2048) {
      state.event_queue.erase(state.event_queue.begin());
    }
    state.event_queue.push_back(std::move(json));
  }

 private:
  IMPLEMENT_REFCOUNTING(DevToolsBridge);
};

CefRefPtr<DevToolsBridge> g_devtools;

// ---------------------------------------------------------------------------
// Handlers
// ---------------------------------------------------------------------------

class HostClient : public CefClient,
                   public CefLifeSpanHandler,
                   public CefLoadHandler,
                   public CefDisplayHandler,
                   public CefKeyboardHandler,
                   public CefRequestHandler,
                   public CefDownloadHandler,
                   public CefPermissionHandler {
 public:
  HostClient() = default;

  CefRefPtr<CefLifeSpanHandler> GetLifeSpanHandler() override { return this; }
  CefRefPtr<CefLoadHandler> GetLoadHandler() override { return this; }
  CefRefPtr<CefDisplayHandler> GetDisplayHandler() override { return this; }
  CefRefPtr<CefKeyboardHandler> GetKeyboardHandler() override { return this; }
  CefRefPtr<CefRequestHandler> GetRequestHandler() override { return this; }
  CefRefPtr<CefDownloadHandler> GetDownloadHandler() override { return this; }
  CefRefPtr<CefPermissionHandler> GetPermissionHandler() override { return this; }

  // --- lifespan ---------------------------------------------------------
  void OnAfterCreated(CefRefPtr<CefBrowser> browser) override {
    HostState& state = State();
    // The CDP bridge: without a registered observer ExecuteDevToolsMethod
    // results never come back. The registration must be kept alive per
    // browser; dropping it unregisters the observer.
    if (!g_devtools) {
      g_devtools = new DevToolsBridge();
    }
    CefRefPtr<CefRegistration> registration =
        browser->GetHost()->AddDevToolsMessageObserver(g_devtools);
    {
      std::lock_guard<std::mutex> lock(g_browser_mutex);
      g_browsers[browser->GetIdentifier()] = browser;
      g_registrations[browser->GetIdentifier()] = registration;
    }
    g_browser_cv.notify_all();
    {
      std::lock_guard<std::mutex> lock(state.ready_mutex);
      state.browser_ready = true;
    }
    state.ready_cv.notify_all();
    Trace("OnAfterCreated: browser registered with devtools observer");
    // Watch each browser child for genuine human input (Phase 7).
    AttachInputWatch(browser->GetHost()->GetWindowHandle());
    EmbedWindowIntoParent(browser->GetHost()->GetWindowHandle());
  }

  bool DoClose(CefRefPtr<CefBrowser> browser) override { return false; }

  void OnBeforeClose(CefRefPtr<CefBrowser> browser) override {
    std::lock_guard<std::mutex> lock(g_browser_mutex);
    g_browsers.erase(browser->GetIdentifier());
    g_registrations.erase(browser->GetIdentifier());
    g_closing.erase(browser->GetIdentifier());
  }

  void OnAddressChange(CefRefPtr<CefBrowser> browser,
                       CefRefPtr<CefFrame> frame,
                       const CefString& url) override {
    if (!frame || !frame->IsMain()) return;
    std::lock_guard<std::recursive_mutex> lock(State().mutex);
    for (auto& tab : State().tabs) {
      if (tab.browser_id == browser->GetIdentifier()) {
        tab.url = url.ToString();
      }
    }
    State().view_seq++;
  }

  // --- load / display ---------------------------------------------------
  void OnTitleChange(CefRefPtr<CefBrowser> browser,
                     const CefString& title) override {
    std::string value = title.ToString();
    Trace(value.empty() ? "OnTitleChange: (empty)" : ("OnTitleChange: " + value).c_str());
    std::lock_guard<std::recursive_mutex> lock(State().mutex);
    for (auto& tab : State().tabs) {
      if (tab.browser_id == browser->GetIdentifier()) {
        tab.title = value;
      }
    }
    State().view_seq++;
  }

  bool OnPreKeyEvent(CefRefPtr<CefBrowser> browser,
                     const CefKeyEvent& event,
                     CefEventHandle os_event,
                     bool* is_keyboard_shortcut) override {
    // A real key press is deliberate human input. Synthetic (agent) keys are
    // suppressed by the agent window opened via octavius_cef_note_agent_action.
    NoteHumanSignal();
    return false;
  }

  bool OnKeyEvent(CefRefPtr<CefBrowser> browser,
                  const CefKeyEvent& event,
                  CefEventHandle os_event) override {
    return false;
  }

  void OnLoadingStateChange(CefRefPtr<CefBrowser> browser,
                            bool isLoading,
                            bool canGoBack,
                            bool canGoForward) override {
    Trace(isLoading ? "OnLoadingStateChange: loading" : "OnLoadingStateChange: loaded");
    std::lock_guard<std::recursive_mutex> lock(State().mutex);
    for (auto& tab : State().tabs) {
      if (tab.browser_id == browser->GetIdentifier()) {
        tab.loading = isLoading;
        if (!isLoading) tab.ready = true;
      }
    }
    State().view_seq++;
  }

  void OnLoadError(CefRefPtr<CefBrowser> browser,
                   CefRefPtr<CefFrame> frame,
                   ErrorCode errorCode,
                   const CefString& errorText,
                   const CefString& failedUrl) override {
    Trace(("OnLoadError " + std::to_string(static_cast<int>(errorCode)) + " " +
           errorText.ToString() + " " + failedUrl.ToString())
              .c_str());
  }

  void OnLoadEnd(CefRefPtr<CefBrowser> browser,
                 CefRefPtr<CefFrame> frame,
                 int httpStatusCode) override {
    if (frame->IsMain()) {
      std::string url = frame->GetURL();
      if (url.find("basic-auth") != std::string::npos ||
          url.find("127.0.0.1:8765") != std::string::npos) {
        Trace(("AUTH_NAVIGATION_COMPLETED status=" +
               std::to_string(httpStatusCode) + " url=" + url)
                  .c_str());
      }
    }
  }

  // --- request ----------------------------------------------------------
  bool GetAuthCredentials(CefRefPtr<CefBrowser> browser,
                          const CefString& origin_url,
                          bool isProxy,
                          const CefString& host,
                          int port,
                          const CefString& realm,
                          const CefString& scheme,
                          CefRefPtr<CefAuthCallback> callback) override {
    // The human authenticates inside the real browser session; the host never
    // invents credentials. A native CEF Views dialog collects them, so the
    // human types into a browser-owned prompt, not into Octavius UI.
    std::string origin = origin_url.ToString();
    if (origin.empty()) origin = host.ToString();
    HostState& state = State();
    {
      std::lock_guard<std::mutex> lock(state.auth_mutex);
      state.auth_pending++;
      state.auth_last_origin = origin;
    }
    // E2E escape hatch: OCTAVIUS_CEF_E2E_AUTH_AUTO=user:pass verifies the
    // full 401 -> callback -> Continue -> 200 chain deterministically,
    // without driving a native dialog. Production never sets this.
    Trace(("AUTH_CALLBACK_ENTERED host=" + host.ToString() + " origin=" + origin).c_str());
    if (const char* auto_creds = std::getenv("OCTAVIUS_CEF_E2E_AUTH_AUTO")) {
      std::string spec = auto_creds;
      size_t colon = spec.find(':');
      std::string user = colon == std::string::npos ? spec : spec.substr(0, colon);
      std::string pass = colon == std::string::npos ? std::string() : spec.substr(colon + 1);
      Trace(("GetAuthCredentials auto-answer as " + user).c_str());
      Trace("AUTH_CREDENTIALS_SUPPLIED");
      callback->Continue(CefString(user), CefString(pass));
      {
        std::lock_guard<std::mutex> lock(state.auth_mutex);
        if (state.auth_pending > 0) state.auth_pending--;
      }
      return true;
    }
    // GetAuthCredentials arrives on the IO thread; CEF Views may only be
    // created on the UI thread. Hold the callback and post the dialog.
    CefRefPtr<CefAuthCallback> held = callback;
    CefPostTask(TID_UI, CefCreateClosureTask(base::BindOnce(
                            [](CefRefPtr<CefAuthCallback> cb,
                               std::string prompt_origin) {
                              CefRefPtr<AuthDialog> dialog =
                                  new AuthDialog(prompt_origin, cb);
                              CefWindow::CreateTopLevelWindow(dialog);
                            },
                            held, origin)));
    Trace(("GetAuthCredentials prompt: " + origin).c_str());
    return true;
  }

  bool OnBeforePopup(CefRefPtr<CefBrowser> browser,
                     CefRefPtr<CefFrame> frame,
                     int popup_id,
                     const CefString& target_url,
                     const CefString& target_frame_name,
                     CefLifeSpanHandler::WindowOpenDisposition target_disposition,
                     bool user_gesture,
                     const CefPopupFeatures& popup_features,
                     CefWindowInfo& window_info,
                     CefRefPtr<CefClient>& client,
                     CefBrowserSettings& settings,
                     CefRefPtr<CefDictionaryValue>& extra_info,
                     bool* no_javascript_access) override {
    // The Octavius popup policy. Default is browser-like: a popup becomes a
    // tab in the ONE browser, never a second browser instance.
    (void)window_info;
    (void)client;
    (void)settings;
    (void)extra_info;
    (void)no_javascript_access;
    (void)popup_features;
    (void)frame;
    (void)popup_id;
    (void)target_frame_name;
    (void)target_disposition;
    (void)user_gesture;
    std::string policy;
    {
      std::lock_guard<std::mutex> lock(State().policy_mutex);
      policy = State().popup_policy;
    }
    if (policy == "deny") {
      Trace("OnBeforePopup: denied by policy");
      return true;
    }
    if (policy == "allow_window") {
      Trace("OnBeforePopup: allowed as window");
      return false;
    }
    // same_browser (default): cancel the popup and load it in the active tab.
    if (!target_url.empty()) {
      CefRefPtr<CefBrowser> target = browser;
      CefString url = target_url;
      CefPostTask(TID_UI, CefCreateClosureTask(base::BindOnce(
                              [](CefRefPtr<CefBrowser> b, CefString u) {
                                if (b) b->GetMainFrame()->LoadURL(u);
                              },
                              target, url)));
    }
    Trace("OnBeforePopup: routed to same browser");
    return true;
  }

  // --- downloads --------------------------------------------------------
  bool OnBeforeDownload(CefRefPtr<CefBrowser> browser,
                        CefRefPtr<CefDownloadItem> item,
                        const CefString& suggested_name,
                        CefRefPtr<CefBeforeDownloadCallback> callback) override {
    HostState& state = State();
    std::string filename = suggested_name.ToString();
    std::string path;
    char appdata[MAX_PATH];
    if (GetEnvironmentVariableA("APPDATA", appdata, MAX_PATH) > 0) {
      // Parity with the Rust media pipeline's controlled download root
      // (%APPDATA%\Octavius\browser-downloads), so a completed CEF
      // download is immediately visible to the asset ledger.
      std::string base = std::string(appdata) + "\\Octavius";
      std::string root = base + "\\browser-downloads";
      CreateDirectoryA(base.c_str(), nullptr);
      CreateDirectoryA(root.c_str(), nullptr);
      path = root + "\\" + filename;
    } else {
      path = state.profile_dir + "\\downloads\\" + filename;
    }
    std::string origin_tab;
    {
      std::lock_guard<std::recursive_mutex> tab_lock(state.mutex);
      for (const Tab& tab : state.tabs) {
        if (tab.browser_id == browser->GetIdentifier()) origin_tab = tab.id;
      }
    }
    {
      std::lock_guard<std::mutex> lock(state.download_mutex);
      HostState::Download record;
      record.tab_id = origin_tab;
      record.id = "dl-" + std::to_string(++state.download_seq);
      record.filename = filename;
      record.url = item->GetURL().ToString();
      record.path = path;
      record.state = "pending";
      record.total = item->GetTotalBytes();
      state.downloads[item->GetId()] = record;
    }
    // show_dialog=false: Octavius owns the destination so the media pipeline
    // can validate the completed file.
    callback->Continue(path, false);
    return true;
  }

  void OnDownloadUpdated(CefRefPtr<CefBrowser> browser,
                         CefRefPtr<CefDownloadItem> item,
                         CefRefPtr<CefDownloadItemCallback> callback) override {
    HostState& state = State();
    std::lock_guard<std::mutex> lock(state.download_mutex);
    auto it = state.downloads.find(item->GetId());
    if (it == state.downloads.end()) return;
    auto& record = it->second;
    record.received = item->GetReceivedBytes();
    record.total = item->GetTotalBytes();
    if (item->IsComplete()) {
      record.state = "complete";
    } else if (item->IsCanceled() || item->IsInterrupted()) {
      record.state = "failed";
    } else if (item->IsInProgress()) {
      record.state = "pending";
    }
  }

  // --- permissions ------------------------------------------------------
  bool OnRequestMediaAccessPermission(
      CefRefPtr<CefBrowser> browser,
      CefRefPtr<CefFrame> frame,
      const CefString& requesting_origin,
      uint32_t requested_permissions,
      CefRefPtr<CefMediaAccessCallback> callback) override {
    // Sensitive media access is denied at the host boundary until the
    // Octavius permission policy (Phase 4) promotes it to an AskUser flow.
    callback->Cancel();
    return true;
  }

  bool OnShowPermissionPrompt(
      CefRefPtr<CefBrowser> browser,
      uint64_t prompt_id,
      const CefString& requesting_origin,
      uint32_t requested_permissions,
      CefRefPtr<CefPermissionPromptCallback> callback) override {
    // Chromium presents its own prompt; the human answers inside the real
    // browser session.
    return false;
  }

 private:
  IMPLEMENT_REFCOUNTING(HostClient);
};

CefRefPtr<CefClient> OctaviusApp::CreateHostClient() {
  return new HostClient();
}

// ---------------------------------------------------------------------------
// Tab/browser manager: every logical tab owns one CefBrowser child window in
// the same parent. Only the active tab's child is shown.
// ---------------------------------------------------------------------------

// Create a new browser for a tab and wait until CEF has registered it.
// Returns the CEF browser id, or 0 on failure. Must not be called while
// holding HostState::mutex (the UI thread takes it in its handlers).
int CreateTabBrowser(const std::string& url) {
  std::lock_guard<std::mutex> create_lock(g_create_mutex);
  HostState& state = State();
  void* parent = nullptr;
  CefRect rect;
  {
    std::lock_guard<std::recursive_mutex> lock(state.mutex);
    parent = state.parent_window;
    rect = state.bounds;
  }
  if (!parent) return 0;
  if (rect.width <= 0 || rect.height <= 0) rect = CefRect(50, 50, 800, 600);

  std::set<int> before;
  {
    std::lock_guard<std::mutex> lock(g_browser_mutex);
    for (const auto& entry : g_browsers) before.insert(entry.first);
  }
  PostToUiAndWait([&] {
    CefRefPtr<CefClient> client = OctaviusApp::CreateHostClient();
    CefBrowserSettings browser_settings;
    CefRefPtr<CefBrowserView> browser_view =
        CefBrowserView::CreateBrowserView(
            client.get(), url, browser_settings, nullptr, nullptr,
            new OctaviusBrowserViewDelegate());
    CefWindow::CreateTopLevelWindow(new OctaviusWindowDelegate(browser_view));
  });

  std::unique_lock<std::mutex> lock(g_browser_mutex);
  int created = 0;
  g_browser_cv.wait_for(lock, std::chrono::seconds(20), [&] {
    for (const auto& entry : g_browsers) {
      if (!before.count(entry.first)) {
        created = entry.first;
        return true;
      }
    }
    return false;
  });
  return created;
}

// Show exactly the active tab's browser (at the host bounds) and hide every
// other tab's browser. Takes a snapshot under the lock and applies it on the
// UI thread without holding any host lock.
void ApplyTabLayout() {
  HostState& state = State();
  int active_browser = 0;
  bool visible = false;
  CefRect bounds;
  std::vector<int> browser_ids;
  {
    std::lock_guard<std::recursive_mutex> lock(state.mutex);
    visible = state.visible;
    bounds = state.bounds;
    for (const Tab& tab : state.tabs) {
      browser_ids.push_back(tab.browser_id);
      if (tab.id == state.active_tab_id) active_browser = tab.browser_id;
    }
  }
  PostToUiAndWait([=] {
    for (int id : browser_ids) {
      CefRefPtr<CefBrowser> browser = BrowserById(id);
      if (!browser || !browser->GetHost()) continue;
      HWND child = browser->GetHost()->GetWindowHandle();
      if (!child) continue;
      if (bounds.width > 0 && bounds.height > 0) {
        SetWindowPos(child, id == active_browser ? HWND_TOP : HWND_BOTTOM,
                     bounds.x, bounds.y, bounds.width, bounds.height,
                     SWP_NOACTIVATE);
        browser->GetHost()->NotifyMoveOrResizeStarted();
      }
      ShowWindow(child, (id == active_browser && visible) ? SW_SHOW : SW_HIDE);
    }
  });
}

// ---------------------------------------------------------------------------
// Session info
// ---------------------------------------------------------------------------

std::string BuildSessionInfo() {
  HostState& state = State();
  std::lock_guard<std::recursive_mutex> lock(state.mutex);
  std::string tabs = "[";
  for (size_t i = 0; i < state.tabs.size(); i++) {
    const Tab& tab = state.tabs[i];
    if (i) tabs += ",";
    tabs += "{\"id\":" + JsonEscape(tab.id) +
            ",\"createdSeq\":" + std::to_string(tab.created_seq) +
            ",\"title\":" + JsonEscape(tab.title) +
            ",\"url\":" + JsonEscape(tab.url) +
            ",\"displayTitle\":" +
            JsonEscape(tab.title.empty() ? "New Tab" : tab.title) +
            ",\"state\":" + JsonEscape(tab.loading ? "loading" : "ready") + "}";
  }
  tabs += "]";
  std::string active_url, active_title;
  for (const Tab& tab : state.tabs) {
    if (tab.id == state.active_tab_id) {
      active_url = tab.url;
      active_title = tab.title;
    }
  }
  bool live = GetBrowser() != nullptr;
  intptr_t child = 0;
  if (live) {
    CefRefPtr<CefBrowser> browser = GetBrowser();
    if (browser && browser->GetHost()) {
      child = reinterpret_cast<intptr_t>(browser->GetHost()->GetWindowHandle());
    }
  }
  bool waiting_for_user = false;
  {
    std::lock_guard<std::mutex> auth_lock(state.auth_mutex);
    waiting_for_user = state.auth_pending > 0;
  }
  return std::string("{") + "\"live\":" + (live ? "true" : "false") +
         ",\"childHandle\":" + std::to_string(child) +
         ",\"profileDir\":" + JsonEscape(state.profile_dir) +
         ",\"bounds\":{\"x\":" + std::to_string(state.bounds.x) +
         ",\"y\":" + std::to_string(state.bounds.y) +
         ",\"width\":" + std::to_string(state.bounds.width) +
         ",\"height\":" + std::to_string(state.bounds.height) + "}" +
         ",\"visible\":" + (state.visible ? "true" : "false") +
         ",\"waitingForUser\":" + (waiting_for_user ? "true" : "false") +
         ",\"url\":" + JsonEscape(active_url) +
         ",\"title\":" +
         JsonEscape(active_title) +
         ",\"readiness\":" + JsonEscape(live ? "visible" : "closed") +
         ",\"sessionGeneration\":" + std::to_string(state.session_generation) +
         ",\"viewSeq\":" + std::to_string(state.view_seq) + ",\"tabs\":" + tabs +
         ",\"activeTabId\":" + JsonEscape(state.active_tab_id) + "}";
}

}  // namespace

// ---------------------------------------------------------------------------
// Public C ABI
// ---------------------------------------------------------------------------

extern "C" {

int OCTAVIUS_CEF_CALL octavius_cef_execute_process(void) {
  CefMainArgs args(GetModuleHandle(nullptr));
  return OctaviusApp::RunSubProcess(args);
}

int OCTAVIUS_CEF_CALL octavius_cef_initialize(void* parent_window,
                                              const char* profile_dir,
                                              const char* subprocess_path) {
  HostState& state = State();
  std::lock_guard<std::recursive_mutex> lock(state.mutex);
  if (state.initialized) return 1;

  state.parent_window = parent_window;
  state.profile_dir = profile_dir ? profile_dir : "";
  state.browser_ready = false;

  CefMainArgs args(GetModuleHandle(nullptr));
  CefSettings settings;
  // The host runs as an ordinary executable with the Chromium sandbox off
  // until the packaging phase wires sandboxed CEF's bootstrap-DLL pattern in.
  // This does not weaken web security (TLS/origin isolation stay); only the
  // OS-level renderer sandbox is deferred.
  settings.no_sandbox = true;
  // CEF's standard single-threaded message loop, driven from the caller
  // thread via CefRunMessageLoop() — the same model cefsimple renders with.
    settings.multi_threaded_message_loop = true;
    settings.log_severity = LOGSEVERITY_WARNING;
  CefString(&settings.root_cache_path) = state.profile_dir;
  CefString(&settings.cache_path) = state.profile_dir + "\\cache";
  CefString(&settings.log_file) = state.profile_dir + "\\cef.log";
  if (subprocess_path && *subprocess_path) {
    CefString(&settings.browser_subprocess_path) = subprocess_path;
  }

  Trace("initialize: before CefInitialize");
  CefRefPtr<OctaviusApp> app(new OctaviusApp());
  if (!CefInitialize(args, settings, app.get(), nullptr)) {
    Trace("initialize: CefInitialize returned false");
    return 0;
  }
  Trace("initialize: CefInitialize ok");
  state.initialized = true;
  return 1;
}

int OCTAVIUS_CEF_CALL octavius_cef_do_message_loop_work(void) { return 0; }

int OCTAVIUS_CEF_CALL octavius_cef_do_message_loop_work_needed(void) {
  return 0;
}

void OCTAVIUS_CEF_CALL octavius_cef_shutdown(void) {
  HostState& state = State();
  {
    std::lock_guard<std::recursive_mutex> lock(state.mutex);
    if (!state.initialized || state.shutting_down) return;
    state.shutting_down = true;
  }
  PostToUiAndWait([] {
    std::vector<CefRefPtr<CefBrowser>> open;
    {
      std::lock_guard<std::mutex> lock(g_browser_mutex);
      for (const auto& entry : g_browsers) open.push_back(entry.second);
      g_registrations.clear();
    }
    for (auto& browser : open) browser->GetHost()->CloseBrowser(true);
  });
  CefShutdown();
  {
    std::lock_guard<std::recursive_mutex> lock(state.mutex);
    state.initialized = false;
    state.shutting_down = false;
    state.ensure_called = false;
    state.tabs.clear();
    state.active_tab_id.clear();
  }
}

// ---------------------------------------------------------------------------
// Session / tabs
// ---------------------------------------------------------------------------

char* OCTAVIUS_CEF_CALL octavius_cef_ensure(void) {
  HostState& state = State();
  if (!state.initialized) {
    return Dup("{\"error\":\"OCTAVIUS_CEF_NOT_INITIALIZED\"}");
  }

  // The browser is created in OnContextInitialized on CEF's UI thread; wait
  // for OnAfterCreated to confirm it exists.
  {
    std::unique_lock<std::mutex> lock(state.ready_mutex);
    state.ready_cv.wait_for(lock, std::chrono::seconds(30),
                            [&] { return state.browser_ready; });
  }
  bool need_replacement = false;
  {
    std::lock_guard<std::recursive_mutex> lock(state.mutex);
    need_replacement = state.ensure_called && state.tabs.empty();
  }
  if (need_replacement) {
    // Every tab was closed earlier: ensure brings the workspace back with a
    // fresh first tab backed by its own browser.
    int bid = CreateTabBrowser(kDefaultUrl);
    if (!bid) return Dup("{\"error\":\"OCTAVIUS_CEF_NOT_LIVE\"}");
    {
      std::lock_guard<std::recursive_mutex> lock(state.mutex);
      Tab tab;
      tab.id = "tab-" + std::to_string(++state.created_seq);
      tab.browser_id = bid;
      tab.url = kDefaultUrl;
      tab.created_seq = state.created_seq;
      state.active_tab_id = tab.id;
      state.tabs.push_back(tab);
      state.session_generation++;
      state.view_seq++;
    }
    ApplyTabLayout();
    return Dup(BuildSessionInfo());
  }

  CefRefPtr<CefBrowser> first = UnclaimedBrowser();
  {
    std::lock_guard<std::recursive_mutex> lock(state.mutex);
    if (!state.ensure_called) {
      if (!first) return Dup("{\"error\":\"OCTAVIUS_CEF_NOT_LIVE\"}");
      state.ensure_called = true;
      state.session_generation++;
      state.visible = true;
      Tab tab;
      tab.id = "tab-" + std::to_string(++state.created_seq);
      tab.browser_id = first->GetIdentifier();
      tab.url = kDefaultUrl;
      tab.created_seq = state.created_seq;
      state.active_tab_id = tab.id;
      state.tabs.clear();
      state.tabs.push_back(tab);
      state.view_seq++;
    }
  }
  return Dup(BuildSessionInfo());
}

char* OCTAVIUS_CEF_CALL octavius_cef_create_tab(const char* url) {
  HostState& state = State();
  {
    std::lock_guard<std::recursive_mutex> lock(state.mutex);
    if (!state.initialized || !state.ensure_called) {
      return Dup("{\"error\":\"OCTAVIUS_CEF_NOT_LIVE\"}");
    }
  }
  std::string target = (url && *url) ? url : kDefaultUrl;
  int browser_id = CreateTabBrowser(target);
  if (!browser_id) return Dup("{\"error\":\"OCTAVIUS_CEF_TAB_CREATE_FAILED\"}");
  {
    std::lock_guard<std::recursive_mutex> lock(state.mutex);
    Tab tab;
    tab.id = "tab-" + std::to_string(++state.created_seq);
    tab.browser_id = browser_id;
    tab.url = target;
    tab.created_seq = state.created_seq;
    state.active_tab_id = tab.id;
    state.tabs.push_back(tab);
    state.view_seq++;
  }
  ApplyTabLayout();
  return Dup(BuildSessionInfo());
}

char* OCTAVIUS_CEF_CALL octavius_cef_switch_tab(const char* tab_id) {
  HostState& state = State();
  {
    std::lock_guard<std::recursive_mutex> lock(state.mutex);
    bool found = false;
    for (const Tab& tab : state.tabs) {
      if (tab.id == (tab_id ? tab_id : "")) found = true;
    }
    if (!found) return Dup("{\"error\":\"BROWSER_HOST_TAB_NOT_FOUND\"}");
    state.active_tab_id = tab_id;
    state.view_seq++;
  }
  ApplyTabLayout();
  return Dup(BuildSessionInfo());
}

char* OCTAVIUS_CEF_CALL octavius_cef_close_tab(const char* tab_id) {
  HostState& state = State();
  int closing_browser = 0;
  {
    std::lock_guard<std::recursive_mutex> lock(state.mutex);
    std::string wanted = tab_id ? tab_id : "";
    for (size_t i = 0; i < state.tabs.size(); i++) {
      if (state.tabs[i].id != wanted) continue;
      closing_browser = state.tabs[i].browser_id;
      state.tabs.erase(state.tabs.begin() + i);
      if (state.active_tab_id == wanted) {
        // Fall back to the neighbour that sat before it, else the first.
        size_t next = i > 0 ? i - 1 : 0;
        state.active_tab_id =
            state.tabs.empty() ? "" : state.tabs[next].id;
      }
      state.view_seq++;
      break;
    }
  }
  if (!closing_browser) return Dup("{\"error\":\"BROWSER_HOST_TAB_NOT_FOUND\"}");
  {
    std::lock_guard<std::mutex> lock(g_browser_mutex);
    g_closing.insert(closing_browser);
  }
  PostToUiAndWait([closing_browser] {
    CefRefPtr<CefBrowser> browser = BrowserById(closing_browser);
    if (browser) browser->GetHost()->CloseBrowser(true);
  });
  ApplyTabLayout();
  return Dup(BuildSessionInfo());
}

char* OCTAVIUS_CEF_CALL octavius_cef_list_tabs(void) {
  return Dup(BuildSessionInfo());
}

char* OCTAVIUS_CEF_CALL octavius_cef_set_region(int x, int y, int width,
                                                int height, double scale) {
  HostState& state = State();
  {
    std::lock_guard<std::recursive_mutex> lock(state.mutex);
    state.bounds = CefRect(x, y, width, height);
    state.view_seq++;
  }
  ApplyTabLayout();
  (void)scale;
  return Dup(BuildSessionInfo());
}

char* OCTAVIUS_CEF_CALL octavius_cef_set_visible(int visible) {
  HostState& state = State();
  {
    std::lock_guard<std::recursive_mutex> lock(state.mutex);
    state.visible = visible != 0;
    state.view_seq++;
  }
  ApplyTabLayout();
  return Dup(BuildSessionInfo());
}

char* OCTAVIUS_CEF_CALL octavius_cef_focus() {
  PostToUiAndWait([] {
    CefRefPtr<CefBrowser> browser = GetBrowser();
    if (browser && browser->GetHost()) {
      HWND child = browser->GetHost()->GetWindowHandle();
      if (child) {
        SetForegroundWindow(child);
      }
      browser->GetHost()->SetFocus(true);
    }
  });
  return Dup("{\"focused\":true}");
}

char* OCTAVIUS_CEF_CALL octavius_cef_navigate(const char* tab_id,
                                              const char* url) {
  if (!url) return Dup("{\"error\":\"OCTAVIUS_CEF_NOT_LIVE\"}");
  CefRefPtr<CefBrowser> target = GetBrowserForTab(tab_id);
  if (!target) return Dup("{\"error\":\"BROWSER_HOST_TAB_NOT_FOUND\"}");
  PostToUiAndWait([target, url] { target->GetMainFrame()->LoadURL(url); });
  HostState& state = State();
  std::lock_guard<std::recursive_mutex> lock(state.mutex);
  for (Tab& tab : state.tabs) {
    if (tab.browser_id == target->GetIdentifier()) tab.url = url;
  }
  state.view_seq++;
  return Dup(BuildSessionInfo());
}

char* OCTAVIUS_CEF_CALL octavius_cef_session_info(void) {
  return Dup(BuildSessionInfo());
}

char* OCTAVIUS_CEF_CALL octavius_cef_child_handle(void) {
  CefRefPtr<CefBrowser> browser = GetBrowser();
  if (!browser || !browser->GetHost()) return Dup("");
  intptr_t child =
      reinterpret_cast<intptr_t>(browser->GetHost()->GetWindowHandle());
  return Dup(std::to_string(child));
}

// ---------------------------------------------------------------------------
// Input attribution (Phase 7)
// ---------------------------------------------------------------------------

void OCTAVIUS_CEF_CALL octavius_cef_configure_input(int agent_window_ms) {
  if (agent_window_ms > 0) {
    State().agent_window_ms.store(agent_window_ms, std::memory_order_relaxed);
  }
}

void OCTAVIUS_CEF_CALL octavius_cef_note_agent_action(void) {
  HostState& state = State();
  int64_t until = NowMs() + state.agent_window_ms.load(std::memory_order_relaxed);
  // Never shorten an existing window.
  int64_t current = state.agent_window_until_ms.load(std::memory_order_relaxed);
  if (until > current) {
    state.agent_window_until_ms.store(until, std::memory_order_relaxed);
  }
}

uint64_t OCTAVIUS_CEF_CALL octavius_cef_human_seq(void) {
  return State().human_seq.load(std::memory_order_relaxed);
}

// ---------------------------------------------------------------------------
// Authentication prompts (Phase 7)
// ---------------------------------------------------------------------------

char* OCTAVIUS_CEF_CALL octavius_cef_auth_prompts(void) {
  HostState& state = State();
  std::lock_guard<std::mutex> lock(state.auth_mutex);
  std::string out = "{\"pending\":" + std::to_string(state.auth_pending) +
                    ",\"origin\":" + JsonEscape(state.auth_last_origin) + "}";
  return Dup(out);
}

// ---------------------------------------------------------------------------
// Popup policy (Phase 4/29)
// ---------------------------------------------------------------------------

char* OCTAVIUS_CEF_CALL octavius_cef_set_popup_policy(const char* policy) {
  std::string value = (policy && *policy) ? policy : "same_browser";
  if (value != "same_browser" && value != "allow_window" && value != "deny") {
    return Dup("{\"error\":\"OCTAVIUS_CEF_BAD_POLICY\"}");
  }
  State().policy_mutex.lock();
  State().popup_policy = value;
  State().policy_mutex.unlock();
  return Dup("{\"popupPolicy\":" + JsonEscape(value) + "}");
}

// ---------------------------------------------------------------------------
// CDP
// ---------------------------------------------------------------------------

char* OCTAVIUS_CEF_CALL octavius_cef_cdp(const char* tab_id, const char* method,
                                         const char* params_json,
                                         int timeout_ms) {
  CefRefPtr<CefBrowser> target = GetBrowserForTab(tab_id);
  if (!target || !method) return nullptr;

  CefRefPtr<CefDictionaryValue> params;
  if (params_json && *params_json) {
    CefRefPtr<CefValue> parsed = CefParseJSON(params_json, JSON_PARSER_RFC);
    if (parsed && parsed->GetType() == VTYPE_DICTIONARY) {
      params = parsed->GetDictionary();
    }
  }
  if (!params) params = CefDictionaryValue::Create();

  HostState& state = State();
  int message_id = 0;
  std::shared_ptr<HostState::CdpWaiter> waiter =
      std::make_shared<HostState::CdpWaiter>();

  std::string method_str = method;
  // CEF requires ids to increase in submission order, which concurrent callers
  // cannot guarantee, so the id is auto-assigned on the UI thread and the
  // waiter is registered in the same UI task. Results arrive in a later UI
  // task, so they can never overtake this registration.
  const int browser_id = target->GetIdentifier();
  PostToUiAndWait([&] {
    message_id = target->GetHost()->ExecuteDevToolsMethod(
        0, CefString(method_str), params);
    if (message_id != 0) {
      std::lock_guard<std::mutex> lock(state.cdp_mutex);
      state.cdp_waiters[{browser_id, message_id}] = waiter;
    }
  });
  if (message_id == 0) {
    return nullptr;
  }

  std::unique_lock<std::mutex> lock(state.cdp_mutex);
  bool ok = waiter->cv.wait_for(
      lock, std::chrono::milliseconds(timeout_ms > 0 ? timeout_ms : 30000),
      [&] { return waiter->done; });
  if (!ok) {
    state.cdp_waiters.erase({browser_id, message_id});
    return nullptr;
  }
  if (!waiter->success) return nullptr;
  return Dup(waiter->result);
}

char* OCTAVIUS_CEF_CALL octavius_cef_enable_domains(const char* tab_id) {
  CefRefPtr<CefBrowser> target = GetBrowserForTab(tab_id);
  if (!target) return Dup("{\"error\":\"OCTAVIUS_CEF_NOT_LIVE\"}");
  PostToUiAndWait([&] {
    CefRefPtr<CefBrowser> browser = target;
    if (!browser) return;
    const char* domains[] = {"Page.enable", "Runtime.enable", "Network.enable",
                             "DOM.enable"};
    for (const char* domain : domains) {
      CefRefPtr<CefDictionaryValue> empty = CefDictionaryValue::Create();
      browser->GetHost()->ExecuteDevToolsMethod(0, CefString(domain), empty);
    }
  });
  return Dup("{\"enabled\":true}");
}

char* OCTAVIUS_CEF_CALL octavius_cef_take_events(void) {
  HostState& state = State();
  std::lock_guard<std::mutex> lock(state.cdp_mutex);
  std::string out = "[";
  for (size_t i = 0; i < state.event_queue.size(); i++) {
    if (i) out += ",";
    out += state.event_queue[i];
  }
  out += "]";
  state.event_queue.clear();
  return Dup(out);
}

// ---------------------------------------------------------------------------
// Downloads
// ---------------------------------------------------------------------------

char* OCTAVIUS_CEF_CALL octavius_cef_downloads_snapshot(void) {
  HostState& state = State();
  std::lock_guard<std::mutex> lock(state.download_mutex);
  std::string out = "[";
  bool first = true;
  for (const auto& entry : state.downloads) {
    const auto& d = entry.second;
    if (!first) out += ",";
    first = false;
    out += "{\"id\":" + JsonEscape(d.id) +
           ",\"tabId\":" + JsonEscape(d.tab_id) +
           ",\"filename\":" + JsonEscape(d.filename) +
           ",\"url\":" + JsonEscape(d.url) +
           ",\"path\":" + JsonEscape(d.path) +
           ",\"state\":" + JsonEscape(d.state) +
           ",\"bytesReceived\":" + std::to_string(d.received) +
           ",\"totalBytes\":" + std::to_string(d.total) + "}";
  }
  out += "]";
  return Dup(out);
}

// ---------------------------------------------------------------------------
// Utility
// ---------------------------------------------------------------------------

char* OCTAVIUS_CEF_CALL octavius_cef_runtime_version(void) {
  return Dup(std::string("cef ") + CEF_VERSION);
}

void OCTAVIUS_CEF_CALL octavius_cef_string_free(char* value) { free(value); }

// Single-threaded loop pumped by the embedder (POC: called from wWinMain).
// Blocks until the browser is closed.
OCTAVIUS_CEF_EXPORT void OCTAVIUS_CEF_CALL octavius_cef_run_message_loop() {
  CefRunMessageLoop();
}

}  // extern "C"
