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

struct Desktop {
    #[cfg(windows)]
    web: Option<wry::WebView>,
    ctx: Context,
    app: App,
    window: Option<Arc<Window>>,
    input: Option<egui_winit::State>,
    surface: Option<softbuffer::Surface<Arc<Window>, Arc<Window>>>,
    raster: Raster,
    next: Option<Instant>,
    earliest: Instant,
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
    let app = App::new(
        &ctx,
        library::location(),
        std::env::args_os().skip(1).map(PathBuf::from).collect(),
    );
    let mut shell = Desktop {
        #[cfg(windows)]
        web: None,
        ctx,
        app,
        window: None,
        input: None,
        surface: None,
        raster: Raster::default(),
        next: None,
        earliest: Instant::now(),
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
        let raw = state.take_egui_input(window);
        let mut out = self.ctx.run(raw, |ctx| self.app.draw(ctx));
        #[cfg(windows)]
        if let Some(url) = &self.app.online.web {
            use wry::{
                dpi::{PhysicalPosition, PhysicalSize},
                Rect,
            };
            let top = (60. * out.pixels_per_point).round() as u32;
            let bounds = Rect {
                position: PhysicalPosition::new(0, top as i32).into(),
                size: PhysicalSize::new(size.width, size.height.saturating_sub(top).max(1)).into(),
            };
            if let Some(web) = &self.web {
                let _ = web.set_bounds(bounds);
            } else {
                match wry::WebViewBuilder::new()
                    .with_bounds(bounds)
                    .with_incognito(true)
                    .with_navigation_handler(|s| allowed(&s))
                    .with_new_window_req_handler(|_, _| wry::NewWindowResponse::Deny)
                    .with_url(url)
                    .build_as_child(window.as_ref())
                {
                    Ok(web) => {
                        self.web = Some(web);
                        window.request_redraw();
                    }
                    Err(_) => {
                        external(url);
                        self.app.online.web = None;
                        self.app.note("Se abrió YouTube Music en el navegador.");
                        window.request_redraw();
                    }
                }
            }
        } else if self.web.take().is_some() {
            window.request_redraw();
        }
        state.handle_platform_output(window, std::mem::take(&mut out.platform_output));
        let delay = out.viewport_output[&ViewportId::ROOT].repaint_delay;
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
        self.earliest = now + Duration::from_millis(if self.app.gallery.open { 7 } else { 22 });
        self.next = now.checked_add(delay);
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
            .with_inner_size(LogicalSize::new(1130., 730.))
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
        self.window = Some(window);
    }
    fn window_event(&mut self, events: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let Some(window) = &self.window else { return };
        let response = self.input.as_mut().unwrap().on_window_event(window, &event);
        match event {
            WindowEvent::CloseRequested => events.exit(),
            WindowEvent::RedrawRequested => self.redraw(),
            WindowEvent::Resized(_) => window.request_redraw(),
            _ if response.repaint => self.next = Some(Instant::now()),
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
        let mut control = ControlFlow::Wait;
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
        #[cfg(windows)]
        self.web.take();
        self.app.save_db();
    }
}

#[cfg(windows)]
fn allowed(s: &str) -> bool {
    url::Url::parse(s).is_ok_and(|u| {
        u.scheme() == "https"
            && matches!(
                u.host_str(),
                Some(
                    "music.youtube.com"
                        | "www.youtube.com"
                        | "consent.youtube.com"
                        | "consent.google.com"
                )
            )
    })
}
#[cfg(windows)]
pub fn external(s: &str) {
    if allowed(s) {
        let _ = std::process::Command::new("explorer.exe").arg(s).spawn();
    }
}
