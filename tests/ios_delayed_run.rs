//! On iOS, an event loop created before UIKit launches must survive the launch and then run from
//! a timer, as an application that shows its own screens first does.
//!
//! It needs UIKit, so build it for a simulator, put the binary in an app bundle and launch that.
//! It prints `delayed run: ok` and exits with 0. Elsewhere it does nothing.

fn main() {
    #[cfg(target_os = "ios")]
    ios::main();
}

#[cfg(target_os = "ios")]
mod ios {
    use std::cell::Cell;
    use std::ffi::{c_char, c_int};
    use std::ptr::NonNull;
    use std::time::{Duration, Instant};

    use block2::RcBlock;
    use objc2_foundation::NSTimer;
    use objc2_ui_kit::UIApplicationMain;
    use winit::application::ApplicationHandler;
    use winit::event::{StartCause, WindowEvent};
    use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
    use winit::window::WindowId;

    /// Counts the launch events the application receives.
    #[derive(Default)]
    struct Launches {
        started: u32,
        resumed: u32,
    }

    impl ApplicationHandler for Launches {
        fn new_events(&mut self, event_loop: &ActiveEventLoop, cause: StartCause) {
            match cause {
                StartCause::Init => {
                    self.started += 1;
                    // Long enough for a duplicate to arrive.
                    event_loop.set_control_flow(ControlFlow::wait_duration(Duration::from_secs(1)));
                },
                StartCause::ResumeTimeReached { .. } => {
                    assert_eq!((self.started, self.resumed), (1, 1), "(started, resumed)");
                    println!("delayed run: ok");
                    std::process::exit(0);
                },
                _ => {},
            }
        }

        fn resumed(&mut self, _: &ActiveEventLoop) {
            assert_eq!(self.started, 1, "resumed before the event loop started");
            self.resumed += 1;
        }

        fn window_event(&mut self, _: &ActiveEventLoop, _: WindowId, _: WindowEvent) {}
    }

    pub(super) fn main() {
        let created = Instant::now();
        let event_loop = Cell::new(Some(EventLoop::new().unwrap()));
        let run = RcBlock::new(move |_: NonNull<NSTimer>| {
            println!("running {:?} after creation", created.elapsed());
            if let Some(event_loop) = event_loop.take() {
                event_loop.run_app(&mut Launches::default()).unwrap();
            }
        });

        extern "C" {
            // These functions are in crt_externs.h.
            fn _NSGetArgc() -> *mut c_int;
            fn _NSGetArgv() -> *mut *mut *mut c_char;
        }

        // SAFETY: the timer fires on the main run loop, where the block was created, and the
        // arguments are the process's own.
        unsafe {
            let _timer = NSTimer::scheduledTimerWithTimeInterval_repeats_block(2.0, false, &run);
            UIApplicationMain(
                *_NSGetArgc(),
                NonNull::new(*_NSGetArgv()).unwrap(),
                None,
                None,
            );
        }
    }
}
