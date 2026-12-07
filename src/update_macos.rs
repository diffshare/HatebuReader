use crate::{BookmarkApp, secondary_button};
use gpui::{Context, Div, Global, Stateful, prelude::*};
use libloading::Library;
use objc2::{
    MainThreadMarker, msg_send,
    rc::{Allocated, Retained},
    runtime::{AnyClass, AnyObject, Bool},
};

struct Sparkle {
    controller: Retained<AnyObject>,
    _library: Library,
    _main_thread: MainThreadMarker,
}

impl Global for Sparkle {}

impl Sparkle {
    fn start(main_thread: MainThreadMarker) -> Option<Self> {
        let executable = std::env::current_exe().ok()?;
        let contents = executable.parent()?.parent()?;
        let framework = contents.join("Frameworks/Sparkle.framework/Sparkle");
        let library = unsafe { Library::new(framework) }.ok()?;
        let class = AnyClass::get(c"SPUStandardUpdaterController")?;
        // SPUUpdater を直接開始し、設定を読み込めない場合の起動時ダイアログを避ける。
        let controller: Option<Retained<AnyObject>> = unsafe {
            let allocated: Allocated<AnyObject> = msg_send![class, alloc];
            let no_delegate = None::<&AnyObject>;
            msg_send![allocated, initWithStartingUpdater: Bool::NO, updaterDelegate: no_delegate, userDriverDelegate: no_delegate]
        };
        let controller = controller?;
        let started: Bool = unsafe {
            let updater: Retained<AnyObject> = msg_send![&controller, updater];
            msg_send![&updater, startUpdater: std::ptr::null_mut::<*mut AnyObject>()]
        };
        if !started.as_bool() {
            return None;
        }
        Some(Self {
            controller,
            _library: library,
            _main_thread: main_thread,
        })
    }

    fn check(&self) {
        unsafe {
            let _: () = msg_send![&self.controller, checkForUpdates: None::<&AnyObject>];
        }
    }
}

impl BookmarkApp {
    pub(super) fn start_updater(&mut self, cx: &mut Context<Self>) {
        if let Some(sparkle) = MainThreadMarker::new().and_then(Sparkle::start) {
            cx.set_global(sparkle);
            cx.notify();
        }
    }

    pub(super) fn update_controls(&self, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        cx.try_global::<Sparkle>()?;
        Some(
            secondary_button("check-updates", "更新を確認").on_click(cx.listener(|_, _, _, cx| {
                if let Some(sparkle) = cx.try_global::<Sparkle>() {
                    sparkle.check();
                }
            })),
        )
    }
}
