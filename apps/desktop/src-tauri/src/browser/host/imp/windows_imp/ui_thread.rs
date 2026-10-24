use super::tab::*;
use super::shared_core::*;
use super::win32::*;
use super::lifecycle::*;
use super::placement_cdp::*;
use super::events_sync::*;
use super::*;

pub(crate) struct HandlerPool {

    pub(crate) next_id: u64,
    pub(crate) entries: Vec<(u64, Box<dyn std::any::Any>, bool)>,
}

thread_local! {
    pub static HANDLERS: std::cell::RefCell<HandlerPool> =
        const { std::cell::RefCell::new(HandlerPool { next_id: 0, entries: Vec::new() }) };
}

/// Park a handler and return the id its completion must mark done.
pub(crate) fn retain_handler(handler: Box<dyn std::any::Any>) -> u64 {
    HANDLERS.with(|pool| {
        let mut pool = pool.borrow_mut();
        pool.entries.retain(|(_, _, done)| !*done);
        pool.next_id += 1;
        let id = pool.next_id;
        pool.entries.push((id, handler, false));
        while pool.entries.len() > HANDLER_POOL_CAP {
            pool.entries.remove(0);
        }
        id
    })
}

/// Mark a handler finished. The object itself is released later, by the next
/// `retain_handler` call, never from inside its own `Invoke`.
pub(crate) fn complete_handler(id: u64) {
    HANDLERS.with(|pool| {
        for (entry, _, done) in pool.borrow_mut().entries.iter_mut() {
            if *entry == id {
                *done = true;
            }
        }
    });
}

/// Every WebView2 COM object in the process. UI-thread-local, never
/// `Send`, never in `Shared`, never resolved on another thread: this is
/// the structure the `0x80040155` production trace forced. The environment
/// and every controller are created on the UI thread, used on the UI
/// thread, and released on the UI thread. Keyed by tab id; the child
/// `HWND` for the same tab lives in [`Tab`], which is plain data the
/// cursor path can read without a dispatch.
pub(crate) struct UiState {

    /// The thread that owns this state, claimed by the first
    /// `on_ui_thread` dispatch. Any later access from another thread is a
    /// bug, and it fails loudly rather than reading an empty stranger's
    /// state (a `thread_local` on the wrong thread is silently empty).
    pub(crate) owner: Option<std::thread::ThreadId>,
    pub(crate) env: Option<ICoreWebView2Environment>,
    /// Live controllers by tab id. The id is minted on the command thread
    /// before dispatch, so the UI thread never invents identity.
    pub(crate) controllers: HashMap<String, ICoreWebView2Controller>,
}

impl UiState {
    pub(crate) fn new() -> Self {
        Self {
            owner: None,
            env: None,
            controllers: HashMap::new(),
        }
    }

    /// Claim UI-thread ownership, or verify it. Called at the top of every
    /// `on_ui_thread` closure, so any future operation is covered without
    /// having to remember.
    pub(crate) fn claim(&mut self, what: &str) -> Result<(), String> {
        let current = std::thread::current().id();
        match self.owner {
            None => {
                self.owner = Some(current);
                Ok(())
            }
            Some(owner) if owner == current => Ok(()),
            Some(_) => Err(format!(
                "{HOST_ENV_FAILED}: {what} ran on a foreign thread, not the WebView2 UI thread"
            )),
        }
    }
}

thread_local! {
    pub static UI_STATE: RefCell<UiState> = RefCell::new(UiState::new());
}

/// Run `work` against the UI-thread state, refusing loudly off-thread.
pub(crate) fn with_ui<T>(what: &str, work: impl FnOnce(&mut UiState) -> Result<T, String>) -> Result<T, String> {
    UI_STATE.with(|state| {
        let mut state = state.borrow_mut();
        state.claim(what)?;
        work(&mut state)
    })
}

/// Fetch a live controller by tab id. `None` when absent — and `None`
/// when called off the UI thread, where the thread-local is a stranger's
/// empty state rather than ours. Every caller already fails closed on
/// absence, so a missing controller reads as "no browser", never as a
/// use-after-free.
pub(crate) fn ui_controller(id: &str) -> Option<ICoreWebView2Controller> {
    UI_STATE.with(|state| {
        let mut state = state.borrow_mut();
        if state.claim("controller lookup").is_err() {
            return None;
        }
        state.controllers.get(id).cloned()
    })
}

/// Store a newborn controller, or close it when storage is refused.
///
/// Affinity is verified BEFORE the interface moves anywhere: if a
/// completion ever ran on a foreign thread, the insert closure would drop
/// the controller there — releasing an STA object on the wrong apartment.
/// A controller that is stored nowhere is closed and its window destroyed
/// right here, so no path can orphan one.
pub(crate) fn ui_store_or_close(
    tab_id: &str,
    child: isize,
    controller: ICoreWebView2Controller,
    what: &str,
) -> Result<(), String> {
    if let Err(error) = with_ui(what, |_| Ok(())) {
        unsafe {
            let _ = controller.Close();
            if child != 0 {
                let _ = DestroyWindow(HWND(child as *mut std::ffi::c_void));
            }
        }
        return Err(error);
    }
    with_ui(what, |ui| {
        ui.controllers.insert(tab_id.to_string(), controller);
        Ok(())
    })
}
