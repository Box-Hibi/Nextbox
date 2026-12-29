//! Nextbox Connect v1. The controller never owns the audio session.
use super::*;
use base64::{engine::general_purpose::URL_SAFE_NO_PAD as B64, Engine as _};
use ring::{
    digest::{digest, SHA256},
    rand::{SecureRandom, SystemRandom},
};
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    net::{Ipv4Addr, TcpListener, TcpStream},
    sync::{
        atomic::{AtomicBool, Ordering::Relaxed},
        Arc, Mutex,
    },
};
pub(crate) mod actions;
mod server;
#[cfg(test)]
mod tests;
const PORT: u16 = 9473;
fn secret() -> String {
    let mut b = [0; 32];
    SystemRandom::new().fill(&mut b).expect("OS RNG");
    B64.encode(b)
}
fn hash(data: &[u8]) -> String {
    digest(&SHA256, data)
        .as_ref()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}
fn machine() -> String {
    std::env::var("COMPUTERNAME")
        .unwrap_or_else(|_| "Nextbox PC".into())
        .chars()
        .take(60)
        .collect()
}
#[derive(Default, serde::Serialize, serde::Deserialize)]
struct Config {
    enabled: bool,
    ip: Option<Ipv4Addr>,
    cert: Vec<u8>,
    key: Vec<u8>,
    peers: Vec<String>,
}
impl Config {
    fn save(&self, path: &std::path::Path) -> bool {
        vault::save(path, &serde_json::to_vec(self).unwrap()).is_ok()
    }
}
struct Pending {
    from: Ipv4Addr,
    until: Instant,
    accept: mpsc::Sender<bool>,
}
struct Shared {
    config: Config,
    path: PathBuf,
    active: HashMap<String, u64>,
    pending: Option<Pending>,
    qr: Option<(String, Instant)>,
    state: String,
}
impl Shared {
    fn revoke(&mut self, peer: &str) -> bool {
        let old = self.config.peers.clone();
        self.config.peers.retain(|x| x != peer);
        self.active.remove(peer);
        if !self.config.save(&self.path) {
            self.config.peers = old;
            return false;
        }
        true
    }
    fn claim(&mut self, key: &str) -> bool {
        if self
            .qr
            .as_ref()
            .is_some_and(|(h, t)| *t > Instant::now() && h == key)
        {
            self.qr = None;
            true
        } else {
            false
        }
    }
    fn valid(&self, session: u64) -> bool {
        self.active.values().any(|&s| s == session)
    }
}
type Hub = Arc<Mutex<Shared>>;
struct Link {
    hub: Hub,
    stop: Arc<AtomicBool>,
    rx: Receiver<Request>,
    address: Ipv4Addr,
}
impl Drop for Link {
    fn drop(&mut self) {
        self.stop.store(true, Relaxed);
        self.hub.lock().unwrap().active.clear();
    }
}
struct Request {
    catalog: Option<Vec<catalog::Song>>,
    session: u64,
    msg: Value,
    reply: mpsc::SyncSender<Value>,
    expires: Instant,
}
#[derive(Default)]
pub struct Connect {
    done: Option<(mpsc::SyncSender<Request>, Receiver<Request>)>,

    pub online: bool,
    link: Option<Link>,
    path: Option<PathBuf>,
    address: Option<Ipv4Addr>,
    fail: String,
    qr: Option<TextureHandle>,
    last: Option<Instant>,
    stamp: u64,
    results: HashMap<u64, Vec<(String, Id)>>,
    pub ordered: Option<Vec<Id>>,
}
fn addresses() -> Vec<(Ipv4Addr, Ipv4Addr)> {
    if_addrs::get_if_addrs()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|a| match a.addr {
            if_addrs::IfAddr::V4(i) if i.ip.is_private() && !i.netmask.is_unspecified() => {
                Some((i.ip, i.netmask))
            }
            _ => None,
        })
        .collect()
}
impl Connect {
    pub fn init(base: Option<&PathBuf>, ctx: &Context) -> Self {
        let mut x = Self {
            path: base.map(|p| p.with_file_name("connect.dat")),
            ..Default::default()
        };
        if let Some(c) = x.config() {
            x.address = c.ip;
            if c.enabled {
                x.start(ctx)
            }
        }
        x
    }
    fn config(&self) -> Option<Config> {
        let p = self.path.as_ref()?;
        if !p.exists() {
            return Some(Config::default());
        }
        serde_json::from_slice(&vault::read(p).ok()?).ok()
    }
    fn start(&mut self, ctx: &Context) {
        self.fail.clear();
        let Some(c) = self.config() else {
            self.fail = "No se pudo abrir el almacén de este usuario.".into();
            return;
        };
        let ips = addresses();
        let Some(&(ip, mask)) = ips
            .iter()
            .find(|v| Some(v.0) == self.address)
            .or_else(|| ips.first())
        else {
            self.fail = "Conecta la PC por Ethernet o Wi-Fi a una red privada.".into();
            return;
        };
        self.address = Some(ip);
        match Link::start(ip, mask, c, self.path.clone().unwrap(), ctx.clone()) {
            Ok(link) => self.link = Some(link),
            Err(_) => {
                self.fail =
                    "No se pudo activar. Revisa la red, el puerto 9473 y los permisos.".into()
            }
        }
    }
    pub fn settings(&mut self, ui: &mut Ui) {
        let context = ui.ctx().clone();
        let ctx = &context;
        ui.heading("Nextbox Connect");
        use egui_phosphor::regular as icons;
        let c = Color32::from_rgb(95, 226, 215);
        let r = ui
            .allocate_exact_size(vec2(ui.available_width(), 108.), Sense::hover())
            .0;
        let p = ui.painter();
        p.rect_filled(r, 18, Color32::from_rgb(23, 41, 51));
        let a = r.center_top() + vec2(-r.width() * 0.27, 38.);
        let b = r.center_top() + vec2(r.width() * 0.27, 38.);
        for (point, icon, label) in [
            (a, icons::DESKTOP, machine()),
            (b, icons::DEVICE_MOBILE, "Nextbox Android".into()),
        ] {
            p.text(
                point,
                Align2::CENTER_CENTER,
                icon,
                FontId::proportional(38.),
                c,
            );
            p.text(
                point + vec2(0., 36.),
                Align2::CENTER_CENTER,
                label.chars().take(21).collect::<String>(),
                FontId::proportional(15.),
                Color32::WHITE,
            );
        }
        let mid = a.lerp(b, 0.5);
        for i in 0..15 {
            p.circle_filled(
                (a + vec2(34., 0.)).lerp(b - vec2(34., 0.), i as f32 / 14.),
                2.,
                if self.online {
                    c
                } else {
                    Color32::from_gray(103)
                },
            );
        }
        p.circle_filled(mid, 19., Color32::from_rgb(31, 66, 72));
        p.text(
            mid,
            Align2::CENTER_CENTER,
            icons::WIFI_HIGH,
            FontId::proportional(21.),
            c,
        );
        ui.colored_label(
            c,
            if self.online {
                "Control remoto activo"
            } else if self.link.is_some() {
                "Esperando teléfono"
            } else {
                "Conexión desactivada"
            },
        );
        if self.link.is_none() {
            let ips = addresses();
            if !ips.iter().any(|a| Some(a.0) == self.address) {
                self.address = ips.first().map(|a| a.0)
            }
            ui.horizontal_wrapped(|ui| {
                for (ip, _) in ips {
                    ui.selectable_value(&mut self.address, Some(ip), ip.to_string());
                }
            });
            ui.label("Cuando Windows lo solicite, permite solo redes privadas.");
            if ui.button("Activar en esta red").clicked() {
                self.start(ctx)
            }
        } else if let Some(l) = &self.link {
            let hub = l.hub.clone();
            let address = l.address;
            let mut disable = false;
            let mut h = hub.lock().unwrap();
            ui.horizontal(|ui| {
                ui.label(format!("Red local · {} · TCP {PORT}", address));
                if ui.button("Desactivar").clicked() {
                    h.config.enabled = false;
                    if h.config.save(&h.path) {
                        disable = true;
                    } else {
                        self.fail = "No se guardó la preferencia".into();
                    }
                }
            });
            drop(h);
            if disable {
                self.done = None;
                self.results.clear();
                self.link = None;
                self.qr = None;
                self.online = false;
                return;
            }
            let mut h = hub.lock().unwrap();
            if h.pending
                .as_ref()
                .is_some_and(|p| p.until <= Instant::now())
            {
                h.pending = None;
            }
            if let Some(p) = &h.pending {
                self.qr = None;
                ui.group(|ui| {
                    ui.strong(format!(
                        "¿Vincular el teléfono de {}? · {} s",
                        p.from,
                        p.until.saturating_duration_since(Instant::now()).as_secs() + 1
                    ));
                    ui.horizontal(|ui| {
                        for (label, yes) in [("Permitir", true), ("Rechazar", false)] {
                            if ui.button(label).clicked() {
                                let _ = p.accept.send(yes);
                            }
                        }
                    });
                });
                ctx.request_repaint_after(Duration::from_millis(300));
            } else {
                let ttl = h.qr.as_ref().map_or(0, |v| {
                    v.1.saturating_duration_since(Instant::now())
                        .as_secs_f32()
                        .ceil() as u64
                });
                if ttl == 0 {
                    self.qr = None;
                    h.qr = None;
                }
                if let Some(q) = &self.qr {
                    ui.vertical_centered(|ui| {
                        ui.image(q);
                        ui.label(format!("Escanea desde Nextbox en Android · {ttl} s"));
                        if ui.button("Ocultar y anular QR").clicked() {
                            h.qr = None
                        }
                    });
                    ctx.request_repaint_after(Duration::from_millis(500));
                } else if h.config.peers.len() < 12
                    && ui.button("Vincular teléfono · Mostrar QR").clicked()
                {
                    let data = make_qr(&mut h);
                    if let Ok(code) = qrcode::QrCode::new(data.as_bytes()) {
                        let w = code.width();
                        let scale = (255 / (w + 8)).max(1);
                        let d = (w + 8) * scale;
                        let mut image = ColorImage::new([d, d], Color32::WHITE);
                        for y in 0..w * scale {
                            for x in 0..w * scale {
                                if code[(x / scale, y / scale)] == qrcode::Color::Dark {
                                    image[(x + 4 * scale, y + 4 * scale)] = Color32::BLACK;
                                }
                            }
                        }
                        self.qr =
                            Some(ctx.load_texture("Vincular", image, TextureOptions::NEAREST));
                    }
                }
            }
            if self.qr.is_none() {
                ui.weak("Conecta los dos equipos a la misma red y confirma la solicitud en la PC.");
            }
            ui.separator();
            ui.strong("Dispositivos vinculados");
            if h.config.peers.is_empty() {
                ui.weak("Aún no hay teléfonos vinculados.");
            }
            ScrollArea::vertical().max_height(80.).show(ui, |ui| {
                for peer in h.config.peers.clone() {
                    ui.horizontal(|ui| {
                        ui.label(format!("Android · {}", &peer[..6]));
                        if h.active.contains_key(&peer) && ui.button("Desconectar").clicked() {
                            h.active.remove(&peer);
                        }
                        if ui.button("Desvincular").clicked() && !h.revoke(&peer) {
                            self.fail = "No se pudo guardar la desvinculación".into();
                        }
                    });
                }
            });
        }
        if !self.fail.is_empty() {
            ui.colored_label(Color32::LIGHT_RED, &self.fail);
        }
    }
    pub fn hide_code(&mut self) {
        self.qr = None;
        if let Some(l) = &self.link {
            let mut h = l.hub.lock().unwrap();
            h.qr = None;
            h.pending = None;
        }
    }
}
fn make_qr(h: &mut Shared) -> String {
    let token = secret();
    h.qr = Some((
        hash(token.as_bytes()),
        Instant::now() + Duration::from_secs(90),
    ));
    json!({"format":"nextbox-connect-1","host":h.config.ip,"port":PORT,"sha256":hash(&h.config.cert),"token":token}).to_string()
}
fn error(id: u64) -> Value {
    json!({"type":"error","id":id})
}
