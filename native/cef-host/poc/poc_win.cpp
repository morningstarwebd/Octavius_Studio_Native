// Octavius Studio — Phase 1/2 CEF host entry point and standalone POC.
//
// This is both:
//   * the executable CEF spawns for its renderer/GPU subprocesses, and
//   * the standalone proof that the Chrome-runtime browser embeds as a child
//     window with the CEF multi-threaded message loop (the mechanism Tauri
//     will use).
//
// Build with native/cef-host/CMakeLists.txt, then run:
//   octavius-cef-host.exe --profile <dir>

#include "octavius_cef.h"

#include <windows.h>

#include <string>

namespace {

LRESULT CALLBACK WndProc(HWND hwnd, UINT msg, WPARAM wparam, LPARAM lparam) {
  switch (msg) {
    case WM_SIZE: {
      RECT client{};
      GetClientRect(hwnd, &client);
      octavius_cef_set_region(0, 0, client.right - client.left,
                              client.bottom - client.top, 1.0);
      return 0;
    }
    case WM_CLOSE:
      octavius_cef_shutdown();
      DestroyWindow(hwnd);
      return 0;
    case WM_DESTROY:
      PostQuitMessage(0);
      return 0;
  }
  return DefWindowProcW(hwnd, msg, wparam, lparam);
}

std::string ExePath() {
  char path[MAX_PATH];
  GetModuleFileNameA(nullptr, path, MAX_PATH);
  return std::string(path);
}

std::string ExecutableDir() {
  std::string full = ExePath();
  size_t slash = full.find_last_of("\\/");
  return slash == std::string::npos ? full : full.substr(0, slash);
}

std::string ArgValue(const char* flag, const std::string& fallback) {
  std::string cmd = GetCommandLineA();
  std::string needle = std::string(flag) + "=";
  size_t pos = cmd.find(needle);
  if (pos == std::string::npos) return fallback;
  size_t start = pos + needle.size();
  if (start < cmd.size() && cmd[start] == '"') {
    start++;
    size_t end = cmd.find('"', start);
    return cmd.substr(start, end == std::string::npos ? end : end - start);
  }
  size_t end = cmd.find_first_of(" ", start);
  return cmd.substr(start, end == std::string::npos ? end : end - start);
}

}  // namespace

int APIENTRY wWinMain(HINSTANCE instance, HINSTANCE, LPWSTR, int) {
  // CEF child processes must be dispatched before anything else. A negative
  // result means this is the main browser process and startup continues.
  int subprocess_code = octavius_cef_execute_process();
  if (subprocess_code >= 0) {
    return subprocess_code;
  }

  WNDCLASSEXW wc{};
  wc.cbSize = sizeof(wc);
  wc.lpfnWndProc = WndProc;
  wc.hInstance = instance;
  wc.hCursor = LoadCursor(nullptr, IDC_ARROW);
  wc.hbrBackground = reinterpret_cast<HBRUSH>(COLOR_WINDOW + 1);
  wc.lpszClassName = L"OctaviusCefHostWindow";
  RegisterClassExW(&wc);

  HWND hwnd = CreateWindowExW(
      0, wc.lpszClassName, L"Octavius CEF Host (POC)", WS_OVERLAPPEDWINDOW,
      CW_USEDEFAULT, CW_USEDEFAULT, 1200, 800, nullptr, nullptr, instance,
      nullptr);
  if (!hwnd) return 1;

  ShowWindow(hwnd, SW_SHOW);
  UpdateWindow(hwnd);

  std::string profile = ArgValue("--profile", ExecutableDir() + "\\profile");

  if (!octavius_cef_initialize(hwnd, profile.c_str(), ExePath().c_str())) {
    MessageBoxW(hwnd, L"CefInitialize failed", L"Octavius CEF", MB_ICONERROR);
    return 1;
  }

  // `ensure` would block on browser_ready, which is only emitted once the
  // single-threaded pump ticks — so the pump must run before ensure. For the
  // render proof we let OnContextInitialized's browser render, then pump.
  octavius_cef_run_message_loop();
  return 0;
}