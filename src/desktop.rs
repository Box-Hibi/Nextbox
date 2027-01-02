use crate::{icon, library, raster::Raster, App};
use egui::{Context, ViewportId};
use std::{
    num::NonZeroU32,
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};
use winit::{
    application::ApplicationHandler,
    dpi::LogicalSize,
    event::WindowEvent,
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    window::{Icon, Window, WindowId},
};

struct Restore {
    size: winit::dpi::PhysicalSize<u32>,
    position: Option<winit::dpi::PhysicalPosition<i32>>,
    maximized: bool,
    lyrics: bool,
}
struct Desktop {
    #[cfg(windows)]
    smtc: Option<crate::smtc::Session>,
    #[cfg(windows)]
    bar: Option<crate::taskbar::Bar>,
    restore: Option<Restore>,
    ctx: Context,
    app: App,
    window: Option<Arc<Window>>,
    input: Option<egui_winit::State>,
    surface: Option<softbuffer::Surface<Arc<Window>, Arc<Window>>>,
    raster: Raster,
    next: Option<Instant>,
    earliest: Instant,
    interactive_until: Instant,
}
pub fn run() -> Result<(), winit::error::EventLoopError> {
    let events = EventLoop::<()>::with_user_event().build()?;
    let wake = events.create_proxy();
    let main_thread = std::thread::current().id();
    let ctx = Context::default();
    // UI redraw deadlines are scheduled from FullOutput. Only worker threads need a wakeup.
    ctx.set_request_repaint_callback(move |_| {
        if std::thread::current().id() != main_thread {
            let _ = wake.send_event(());
        }
    });
    if !env!("CARGO_PKG_VERSION_PRE").is_empty() && !cfg!(test) {
        if let Some(path) = library::location() {
            if let Some(root) = path.parent().and_then(|d| d.parent()) {
                let original = root.join("library.json");
                if !path.exists() && original.is_file() {
                    if let Ok(db) = crate::Library::read(&original) {
                        let _ = db.write(&path);
                    }
                }
                let vault = path.with_file_name("connect.dat");
                if !vault.exists() {
                    crate::connect::copy_identity(&root.join("connect.dat"), &vault);
                }
            }
        }
    }
    let app = App::new(
        &ctx,
        library::location(),
        std::env::args_os().skip(1).map(PathBuf::from).collect(),
    );
    let mut shell = Desktop {
        #[cfg(windows)]
        smtc: None,
        #[cfg(windows)]
        bar: None,
        restore: None,
        ctx,
        app,
        window: None,
        input: None,
        surface: None,
        raster: Raster::default(),
        next: None,
        earliest: Instant::now(),
        interactive_until: Instant::now(),
    };
    events.run_app(&mut shell)
}
impl Desktop {
    fn redraw(&mut self) {
        let Some(window) = &self.window else { return };
        let size = window.inner_size();
        let (Some(w), Some(h)) = (NonZeroU32::new(size.width), NonZeroU32::new(size.height)) else {
            return;
        };
        if window.is_minimized() == Some(true) {
            return;
        }
        let state = self.input.as_mut().unwrap();
        let dpi=window.scale_factor() as f32;
        let fit=(w.get() as f32/850.).min(h.get() as f32/545.)/dpi;
        let target=(self.app.db.look.zoom as f32/100.).min(fit.max(0.7));
        if (self.ctx.zoom_factor()-target).abs()>0.001 {self.ctx.set_zoom_factor(target);}
        let raw = state.take_egui_input(window);
        let started = Instant::now();
        let mut out = self.ctx.run(raw, |ctx| self.app.draw(ctx));
        state.handle_platform_output(window, std::mem::take(&mut out.platform_output));
        let viewport = &out.viewport_output[&ViewportId::ROOT];
        let mut delay = viewport.repaint_delay;
        if viewport
            .commands
            .iter()
            .any(|v| matches!(v, egui::ViewportCommand::RequestPaste))
        {
            if let Some(text) = state.clipboard_text() {
                state
                    .egui_input_mut()
                    .events
                    .push(egui::Event::Paste(text.trim().to_string()));
                delay = Duration::ZERO;
            }
        }
        let surface = self.surface.as_mut().unwrap();
        surface
            .resize(w, h)
            .expect("No se pudo redimensionar la ventana");
        let mut buffer = surface.buffer_mut().expect("No se pudo pintar la ventana");
        self.raster
            .paint(&mut buffer, w.get() as usize, &self.ctx, out);
        window.pre_present_notify();
        let _ = buffer.present();
        let now = Instant::now();
        // Include the raster time in the frame budget instead of sleeping after painting.
        let budget = if self.app.db.reduce_motion {
            33
        } else if now < self.interactive_until {
            16
        } else if self.app.gallery.open && self.app.now.playing {
            32
        } else if !window.has_focus() {
            150
        } else {
            65
        };
        self.earliest = started + Duration::from_millis(budget);
        self.next = started.checked_add(delay).map(|t| t.max(now));
        if std::mem::take(&mut self.app.desk.drag_window) {
            let _ = window.drag_window();
        }
        let lyrics = self.app.desk.mini_lyrics;
        let small = LogicalSize::new(482., if lyrics { 218. } else { 84. });
        if self.app.desk.mini {
            if self.restore.is_none() {
                self.restore = Some(Restore {
                    size,
                    position: window.outer_position().ok(),
                    maximized: window.is_maximized(),
                    lyrics,
                });
                window.set_maximized(false);
                window.set_min_inner_size(None::<LogicalSize<f64>>);
                window.set_resizable(false);
                window.set_decorations(false);
                window.set_window_level(winit::window::WindowLevel::AlwaysOnTop);
                let _ = window.request_inner_size(small);
                if let Some(screen) = window.current_monitor() {
                    let scale = window.scale_factor();
                    let offset = screen.position();
                    let dim = screen.size();
                    window.set_outer_position(winit::dpi::PhysicalPosition::new(
                        offset.x + dim.width as i32 - (509. * scale) as i32,
                        offset.y + (42. * scale) as i32,
                    ));
                }
                window.request_redraw();
            } else if let Some(saved) = &mut self.restore {
                if saved.lyrics != lyrics {
                    saved.lyrics = lyrics;
                    let _ = window.request_inner_size(small);
                    window.request_redraw();
                }
            }
        } else if let Some(saved) = self.restore.take() {
            window.set_window_level(winit::window::WindowLevel::Normal);
            window.set_decorations(true);
            window.set_resizable(true);
            window.set_min_inner_size(Some(LogicalSize::new(850., 545.)));
            let _ = window.request_inner_size(saved.size);
            if let Some(p) = saved.position {
                window.set_outer_position(p);
            }
            window.set_maximized(saved.maximized);
            window.request_redraw();
        }
    }
}
impl ApplicationHandler<()> for Desktop {
    fn resumed(&mut self, events: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let img = icon();
        let attrs = Window::default_attributes()
            .with_title("Nextbox")
            .with_inner_size(LogicalSize::new(1240., 752.))
            .with_min_inner_size(LogicalSize::new(850., 545.))
            .with_window_icon(Icon::from_rgba(img.rgba, img.width, img.height).ok());
        let window = Arc::new(
            events
                .create_window(attrs)
                .expect("No se pudo crear Nextbox"),
        );
        let display = softbuffer::Context::new(window.clone()).expect("Pantalla no disponible");
        self.surface = Some(
            softbuffer::Surface::new(&display, window.clone()).expect("Ventana no disponible"),
        );
        self.input = Some(egui_winit::State::new(
            self.ctx.clone(),
            ViewportId::ROOT,
            window.as_ref(),
            Some(window.scale_factor() as f32),
            window.theme(),
            None,
        ));
        window.request_redraw();
        #[cfg(windows)]
        {
            self.bar = crate::taskbar::Bar::new(&window);
            self.smtc = crate::smtc::Session::new(&window, &self.ctx);
        }
        self.window = Some(window);
    }
    fn window_event(&mut self, events: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let Some(window) = &self.window else { return };
        let response = self.input.as_mut().unwrap().on_window_event(window, &event);
        match event {
            WindowEvent::CloseRequested => events.exit(),
            WindowEvent::RedrawRequested => self.redraw(),
            WindowEvent::Resized(_) => window.request_redraw(),
            _ if response.repaint => {
                let now = Instant::now();
                self.interactive_until = now + Duration::from_millis(400);
                self.earliest = self.earliest.min(now + Duration::from_millis(16));
                self.next = Some(now);
            }
            _ => (),
        }
    }
    fn user_event(&mut self, _: &ActiveEventLoop, _: ()) {
        if self
            .window
            .as_ref()
            .is_some_and(|w| w.is_minimized() == Some(true))
        {
            self.app.poll(&self.ctx);
        } else {
            self.next = Some(Instant::now());
        }
    }
    fn about_to_wait(&mut self, events: &ActiveEventLoop) {
        if self.app.updates.exit {
            events.exit();
            return;
        }
        #[cfg(windows)]
        if let Some(bar) = &mut self.bar {
            bar.update(&mut self.app);
        }
        #[cfg(windows)]
        if let Some(session) = &mut self.smtc {
            let _ = session.update(&mut self.app);
        }
        let mut control = ControlFlow::Wait;
        if self
            .window
            .as_ref()
            .is_some_and(|w| w.is_minimized() == Some(true))
        {
            self.app.poll(&self.ctx);
            events.set_control_flow(ControlFlow::WaitUntil(
                Instant::now()
                    + Duration::from_millis(if self.app.now.playing { 500 } else { 1500 }),
            ));
            return;
        }
        if let (Some(w), Some(deadline)) = (&self.window, self.next) {
            let due = deadline.max(self.earliest);
            if due <= Instant::now() {
                self.next = None;
                if w.is_minimized() != Some(true) {
                    w.request_redraw();
                }
            } else {
                control = ControlFlow::WaitUntil(due);
            }
        }
        events.set_control_flow(control);
    }
    fn exiting(&mut self, _: &ActiveEventLoop) {
        self.app.save_db();
    }
}
