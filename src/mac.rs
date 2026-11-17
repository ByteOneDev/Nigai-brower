//! Intégration macOS : sous-classe de NSApplication exigée par Chromium, délégué,
//! menu principal, et retouches natives (coins arrondis des vues web).

use cef::application_mac::{CefAppProtocol, CrAppControlProtocol, CrAppProtocol};
use objc2::{
    ClassType, DefinedClass, MainThreadMarker, MainThreadOnly, define_class, extern_methods,
    msg_send,
    rc::Retained,
    runtime::{AnyClass, AnyObject, Bool, NSObject, NSObjectProtocol, ProtocolObject},
    sel,
};
use objc2_app_kit::{
    NSApp, NSApplication, NSApplicationDelegate, NSApplicationTerminateReply, NSEvent,
};
use objc2_foundation::{NSBundle, NSObjectNSThreadPerformAdditions, NSRect, ns_string};
use std::{cell::Cell, ffi::c_void, ptr};

define_class! {
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    pub struct AppDelegate;

    impl AppDelegate {
        #[unsafe(method(createApplication:))]
        unsafe fn create_application(&self, _object: Option<&AnyObject>) {
            let app = NSApp(MainThreadMarker::new().expect("thread principal"));
            let main_bundle = NSBundle::mainBundle();
            let _: Bool = msg_send![&main_bundle,
                loadNibNamed: ns_string!("MainMenu"),
                owner: &*app,
                topLevelObjects: ptr::null_mut::<*const AnyObject>()
            ];
        }
    }

    unsafe impl NSObjectProtocol for AppDelegate {}

    unsafe impl NSApplicationDelegate for AppDelegate {
        #[unsafe(method(applicationShouldTerminate:))]
        unsafe fn application_should_terminate(&self, _sender: &NSApplication) -> NSApplicationTerminateReply {
            NSApplicationTerminateReply::TerminateNow
        }

        #[unsafe(method(applicationShouldHandleReopen:hasVisibleWindows:))]
        unsafe fn application_should_handle_reopen(&self, _sender: &NSApplication, _visible: Bool) -> Bool {
            crate::ui::show_window();
            Bool::NO
        }

        #[unsafe(method(applicationSupportsSecureRestorableState:))]
        unsafe fn application_supports_secure_restorable_state(&self, _sender: &NSApplication) -> Bool {
            Bool::YES
        }
    }
}

impl AppDelegate {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = AppDelegate::alloc(mtm).set_ivars(());
        unsafe { msg_send![super(this), init] }
    }
}

#[derive(Default)]
pub struct AppIvars {
    handling_send_event: Cell<Bool>,
}

define_class!(
    /// NSApplication conforme aux protocoles de Chromium (gestion des événements).
    #[unsafe(super(NSApplication))]
    #[ivars = AppIvars]
    pub struct NimaigaiApplication;

    impl NimaigaiApplication {
        #[unsafe(method(sendEvent:))]
        unsafe fn send_event(&self, event: &NSEvent) {
            let was_sending = self.is_handling_send_event();
            if !was_sending {
                self.set_handling_send_event(true);
            }
            let _: () = msg_send![super(self), sendEvent: event];
            if !was_sending {
                self.set_handling_send_event(false);
            }
        }

        /// ⌘ Q et « Quitter » : on ferme proprement tous les navigateurs avant de sortir
        /// de la boucle (Chromium ne supporte pas exit() direct).
        #[unsafe(method(terminate:))]
        unsafe fn terminate(&self, _sender: Option<&AnyObject>) {
            crate::ui::request_quit();
        }
    }

    unsafe impl CrAppControlProtocol for NimaigaiApplication {
        #[unsafe(method(setHandlingSendEvent:))]
        unsafe fn _set_handling_send_event(&self, handling: Bool) {
            self.ivars().handling_send_event.set(handling);
        }
    }

    unsafe impl CrAppProtocol for NimaigaiApplication {
        #[unsafe(method(isHandlingSendEvent))]
        unsafe fn _is_handling_send_event(&self) -> Bool {
            self.ivars().handling_send_event.get()
        }
    }

    unsafe impl CefAppProtocol for NimaigaiApplication {}
);

impl NimaigaiApplication {
    extern_methods! {
        #[unsafe(method(sharedApplication))]
        fn shared_application() -> Retained<Self>;

        #[unsafe(method(setHandlingSendEvent:))]
        fn set_handling_send_event(&self, handling: bool);

        #[unsafe(method(isHandlingSendEvent))]
        fn is_handling_send_event(&self) -> bool;
    }
}

/// À appeler avant tout autre usage de NSApp.
pub fn setup_application() {
    let _ = NimaigaiApplication::shared_application();
    assert!(
        NSApp(MainThreadMarker::new().expect("thread principal"))
            .isKindOfClass(NimaigaiApplication::class())
    );
}

pub fn setup_app_delegate() -> Retained<AppDelegate> {
    let mtm = MainThreadMarker::new().expect("thread principal");
    let delegate = AppDelegate::new(mtm);
    let proto = ProtocolObject::<dyn NSApplicationDelegate>::from_retained(delegate.clone());
    NSApp(mtm).setDelegate(Some(&proto));
    unsafe {
        delegate.performSelectorOnMainThread_withObject_waitUntilDone(
            sel!(createApplication:),
            None,
            false,
        );
    }
    delegate
}

/// Arrondit les vues web de la fenêtre selon leur taille.
///
/// Chromium héberge chaque page dans une `WebContentsViewCocoa`. On parcourt la hiérarchie
/// de la fenêtre et on applique un rayon aux vues dont la taille correspond à une règle
/// `(largeur, hauteur, rayon)`. La vue de l'interface (taille de la fenêtre) n'est pas touchée.
pub fn round_web_views(window_handle: *mut c_void, rules: &[(i32, i32, f64)]) {
    if window_handle.is_null() {
        return;
    }
    let Some(class) = AnyClass::get(c"WebContentsViewCocoa") else {
        return;
    };
    unsafe {
        let root = window_handle.cast::<AnyObject>();
        // Le handle est une NSView ; on remonte à la contentView de sa fenêtre.
        let window: *mut AnyObject = msg_send![root, window];
        let start: *mut AnyObject = if window.is_null() {
            root
        } else {
            msg_send![window, contentView]
        };
        visit(start, class, rules, 0);
    }
}

unsafe fn visit(view: *mut AnyObject, class: &AnyClass, rules: &[(i32, i32, f64)], depth: u32) {
    if view.is_null() || depth > 40 {
        return;
    }
    unsafe {
        let is_web: bool = msg_send![view, isKindOfClass: class];
        if is_web {
            let frame: NSRect = msg_send![view, frame];
            let (w, h) = (
                frame.size.width.round() as i32,
                frame.size.height.round() as i32,
            );
            if let Some(&(_, _, radius)) = rules
                .iter()
                .find(|(rw, rh, _)| (rw - w).abs() <= 2 && (rh - h).abs() <= 2)
            {
                let _: () = msg_send![view, setWantsLayer: true];
                let layer: *mut AnyObject = msg_send![view, layer];
                if !layer.is_null() {
                    let _: () = msg_send![layer, setCornerRadius: radius];
                    let _: () = msg_send![layer, setMasksToBounds: true];
                }
            }
        }
        let subviews: *mut AnyObject = msg_send![view, subviews];
        if subviews.is_null() {
            return;
        }
        let count: usize = msg_send![subviews, count];
        for i in 0..count {
            let child: *mut AnyObject = msg_send![subviews, objectAtIndex: i];
            visit(child, class, rules, depth + 1);
        }
    }
}
