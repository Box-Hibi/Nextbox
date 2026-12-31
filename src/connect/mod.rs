//! Nextbox Connect v2 and legacy v1. The controller never owns the audio session.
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
mod commands;
mod discovery;
mod files;
mod pairing;
mod server;
#[cfg(test)]
mod tests;
mod v2;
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
    #[serde(default)]
    previous: Vec<(Ipv4Addr, Vec<u8>)>,
    key: Vec<u8>,
    peers: Vec<String>,
    #[serde(default)]
    names: HashMap<String, String>,
    #[serde(default)]
    routed: bool,
    #[serde(default)]
    adapter: String,
}
impl Config {
    // Android pins the DER certificate, including its IP SAN. Restore it verbatim
    // on return to a known interface. Keep a single key protected by the vault.
    fn select_ip(&mut self, ip: Ipv4Addr) -> Result<(), rcgen::Error> {
        if self.ip == Some(ip) && !self.cert.is_empty() && !self.key.is_empty() {
            return Ok(());
        }
        let key = if self.key.is_empty() {
            self.previous.clear();
            self.cert.clear();
            self.peers.clear();
            self.names.clear();
            rcgen::KeyPair::generate()?
        } else {
            rcgen::KeyPair::try_from(self.key.as_slice())?
        };
        let cert = if let Some(n) = self.previous.iter().position(|(a, _)| *a == ip) {
            self.previous.remove(n).1
        } else {
            rcgen::CertificateParams::new(vec![ip.to_string()])?
                .self_signed(&key)?
                .der()
                .to_vec()
        };
        if let Some(old) = self.ip.filter(|_| !self.cert.is_empty()) {
            self.previous
                .insert(0, (old, std::mem::take(&mut self.cert)));
            self.previous.truncate(8);
        }
        self.key = key.serialize_der();
        self.cert = cert;
        self.ip = Some(ip);
        Ok(())
    }
    fn save(&self, path: &std::path::Path) -> bool {
        vault::save(path, &serde_json::to_vec(self).unwrap()).is_ok()
    }
}
// Reuse the private key and IP certificates. Test phones require their own approval.
pub(crate) fn copy_identity(from: &std::path::Path, to: &std::path::Path) {
    if let Some(mut c) = vault::read(from)
        .ok()
        .and_then(|b| serde_json::from_slice::<Config>(&b).ok())
    {
        if pairing::identity(&c).is_none() {
            return;
        }
        c.names.clear();
        c.peers.clear();
        c.enabled = false;
        c.routed = false;
        c.save(to);
    }
}
struct Pending {
    name: String,
    serial: u64,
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
    event: String,
    window: Option<pairing::Window>,
    files: files::Control,
    diagnostic: String,
    offers: HashMap<u64, Value>,
}
impl Shared {
    fn revoke(&mut self, peer: &str) -> bool {
        let old = self.config.peers.clone();
        let names = self.config.names.clone();
        self.config.names.remove(peer);
        self.config.peers.retain(|x| x != peer);
        self.active.remove(peer);
        if !self.config.save(&self.path) {
            self.config.peers = old;
            self.config.names = names;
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
    advert: Option<discovery::Advert>,
    mask: Ipv4Addr,
}
impl Drop for Link {
    fn drop(&mut self) {
        self.stop.store(true, Relaxed);
        if let Ok(mut h) = self.hub.try_lock() {
            h.active.clear();
        }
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
    check: Option<Instant>,
    wall: Option<std::time::SystemTime>,
    retry: bool,
    legacy: bool,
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
    discovery::interfaces()
        .into_iter()
        .map(|(ip, m, _, _)| (ip, m))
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
        let Some(mut c) = self.config() else {
            self.fail = "No se pudo abrir el almacén de este usuario.".into();
            return;
        };
        let ips = discovery::interfaces();
        let pick = ips
            .iter()
            .find(|v| {
                Some(v.0) == self.address
                    && (c.ip != self.address || c.adapter.is_empty() || v.2 == c.adapter)
            })
            .or_else(|| {
                ips.iter()
                    .find(|v| !v.3 && !c.adapter.is_empty() && v.2 == c.adapter)
            });
        let Some((ip, mask, name, _)) = pick.cloned() else {
            self.fail = "La interfaz anterior no está disponible. Elige tu red local.".into();
            self.retry = c.enabled;
            return;
        };
        c.adapter = name;
        self.retry = true;
        self.address = Some(ip);
        match Link::start(ip, mask, c, self.path.clone().unwrap(), ctx.clone()) {
            Ok(link) => {
                self.link = Some(link);
                self.retry = false;
            }
            Err(_) => {
                self.fail =
                    "No se pudo activar. Revisa la red, el puerto 9473 y los permisos.".into()
            }
        }
    }
    fn network_tick(&mut self, ctx: &Context) {
        if cfg!(test) || (self.link.is_none() && !self.retry) {
            return;
        }
        let now = std::time::SystemTime::now();
        let resumed = self
            .wall
            .replace(now)
            .is_some_and(|t| now.duration_since(t).unwrap_or_default().as_secs() > 30);
        ctx.request_repaint_after(Duration::from_secs(8));
        if !resumed
            && self
                .check
                .is_some_and(|t| t.elapsed() < Duration::from_secs(7))
        {
            return;
        }
        self.check = Some(Instant::now());
        if let Some(l) = &mut self.link {
            if discovery::interfaces().iter().any(|v| {
                v.0 == l.address && v.1 == l.mask && v.2 == l.hub.lock().unwrap().config.adapter
            }) {
                if resumed || l.advert.is_none() {
                    l.advert = None;
                    l.advert = pairing::identity(&l.hub.lock().unwrap().config)
                        .and_then(|id| discovery::advertise(l.address, &id));
                }
                if resumed {
                    l.hub.lock().unwrap().active.clear();
                    self.hide_code();
                }
                return;
            }
            self.link = None;
            self.done = None;
            self.qr = None;
            self.online = false;
        }
        self.start(ctx);
    }
    pub fn settings(&mut self, ui: &mut Ui, lists: &[library::Playlist]) {
        let context = ui.ctx().clone();
        let ctx = &context;
        ui.horizontal(|ui| {
            ui.heading("Nextbox Connect");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.colored_label(
                    view::accent(),
                    if self.link.is_some() {
                        "Activado"
                    } else {
                        "Desactivado"
                    },
                );
            });
        });
        use egui_phosphor::regular as icons;
        use view::prefs::action;
        let c = view::accent();
        let r = ui
            .allocate_exact_size(vec2(ui.available_width(), 108.), Sense::hover())
            .0;
        let p = ui.painter();
        p.rect_filled(r, 18, Color32::from_rgb(36, 36, 47));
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
        p.circle_filled(mid, 19., Color32::from_rgb(52, 52, 67));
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
                self.address = discovery::interfaces().iter().find(|i| !i.3).map(|a| a.0)
            }
            ui.horizontal_wrapped(|ui| {
                for (ip, _, name, virt) in discovery::interfaces() {
                    if action(
                        ui,
                        icons::DESKTOP,
                        &format!(
                            "{ip} · {}{}",
                            name.chars().take(20).collect::<String>(),
                            if virt { " (virtual)" } else { "" }
                        ),
                        self.address == Some(ip),
                    ) {
                        self.address = Some(ip)
                    }
                }
            });
            ui.label("Cuando Windows lo solicite, permite solo redes privadas.");
            if action(ui, icons::WIFI_HIGH, "Activar en esta red", true) {
                self.start(ctx)
            }
        } else if let Some(l) = &self.link {
            let hub = l.hub.clone();
            let address = l.address;
            ui.collapsing("Diagnóstico de red",|ui|{
                let mut h=hub.lock().unwrap();
                ui.label(format!("{} · IP manual {address}:{PORT} · máscara {}",h.config.adapter,l.mask));
                ui.label(if l.advert.is_some(){"mDNS activo · _nextbox._tcp.local."}else{"mDNS no disponible · usa la IP manual"});
                if let Some(id)=pairing::identity(&h.config){ui.label(format!("Identidad · {}",&id[..16])).on_hover_text(id);}
                ui.label("Firewall de Windows: TCP 9473 y UDP 5353 solo en el perfil privado. Usa Connect-Diagnostico.ps1 para comprobar la red.");
                if !h.diagnostic.is_empty(){ui.weak(&h.diagnostic);}
                if ui.checkbox(&mut h.config.routed,"Permitir otras subredes privadas de mi LAN").changed() && !h.config.save(&h.path){h.config.routed=!h.config.routed;}
            });
            let mut disable = false;
            let mut h = hub.lock().unwrap();
            ui.horizontal_wrapped(|ui| {
                ui.label(format!("Red local · {address}"));
                let pin = hash(&h.config.cert);
                ui.strong(format!("Huella · {}", &pin[..12]))
                    .on_hover_text(pin);
                if action(ui, icons::POWER, "Desactivar", false) {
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
                self.retry = false;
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
                        "¿Vincular {} ({})? · {} s",
                        p.name,
                        p.from,
                        p.until.saturating_duration_since(Instant::now()).as_secs() + 1
                    ));
                    ui.horizontal(|ui| {
                        for (label, yes) in [("Permitir", true), ("Rechazar", false)] {
                            if action(ui, if yes { icons::CHECK } else { icons::X }, label, yes) {
                                let _ = p.accept.send(yes);
                            }
                        }
                    });
                });
                ctx.request_repaint_after(Duration::from_millis(300));
            } else {
                if ui
                    .checkbox(&mut self.legacy, "QR de compatibilidad · Android beta 35 y anteriores")
                    .changed()
                {
                    self.qr = None;
                    h.window = None;
                    h.qr = None;
                }
                if let Some(w) = h.window.as_ref().filter(|w| w.live()) {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(format!("Código de vinculación · {address}"));
                        ui.label(RichText::new(&w.code).size(32.).monospace().color(c));
                    });
                }
                let ttl = h.qr.as_ref().map_or(0, |v| {
                    v.1.saturating_duration_since(Instant::now())
                        .as_secs_f32()
                        .ceil() as u64
                });
                if ttl == 0 {
                    self.qr = None;
                    h.qr = None;
                    h.window = None;
                }
                let mut issue = false;
                if let Some(q) = &self.qr {
                    ui.vertical_centered(|ui| {
                        ui.horizontal(|ui| {
                            ui.add_space(4.);
                            ui.image(q);
                            ui.add_space(16.);
                            ui.vertical(|ui| {
                                ui.add_space(6.);
                                ui.heading("Vincular por QR");
                                ui.label(if self.legacy { "Escanea con la versión anterior de Nextbox." } else { "Escanea en Nextbox o escribe la IP y los seis dígitos en el móvil." });
                                ui.strong(format!("Huella · {}", &hash(&h.config.cert)[..12]));
                                ui.weak("Si no coincide, cancela y revisa la red.");
                                ui.colored_label(
                                    c,
                                    format!("Caduca en {:02}:{:02}", ttl / 60, ttl % 60),
                                );
                                ui.add_space(6.);
                                issue = action(ui, icons::ARROW_CLOCKWISE, "Renovar QR", true);
                                if action(ui, icons::X, "Anular código", false) {
                                    h.qr = None;
                                    h.window = None;
                                }
                            });
                        });
                    });
                    ctx.request_repaint_after(Duration::from_millis(500));
                } else if h.config.peers.len() < 12
                    && action(ui, icons::QR_CODE, "Vincular teléfono · QR o código", true)
                {
                    issue = true
                }
                if issue {
                    self.issue(ctx, &mut h);
                    ctx.request_repaint();
                }
            }
            if self.qr.is_none() {
                ui.weak("Conecta los dos equipos a la misma red y confirma la solicitud en la PC.");
            }
            ui.collapsing("¿Cambió la identidad de la PC?",|ui|{
                ui.label("Compara la huella de tu teléfono con la de esta pantalla. Si cambió y no reconoces la PC, cancela la vinculación.");
                if h.pending.is_none() && h.config.peers.len()<12 && action(ui,icons::QR_CODE,"Generar otro QR",true){self.issue(ctx,&mut h);ctx.request_repaint();}
            });
            ui.separator();
            files::settings(ui, &mut h, ctx);
            if !lists.is_empty() {
                let phones: Vec<_> = h
                    .active
                    .iter()
                    .filter_map(|(k, serial)| Some((*serial, h.config.names.get(k)?.clone())))
                    .collect();
                for (serial, name) in phones {
                    ui.collapsing(format!("Compartir playlist con {name}"),|ui|{
                        if h.offers.contains_key(&serial){ui.weak("Enviando invitación…");}
                        else{for (i,list) in lists.iter().enumerate().filter(|(_,l)|!l.ids.is_empty()){
                            if ui.button(format!("{}   ·   {} canciones",list.name,list.ids.len())).clicked(){
                                h.offers.insert(serial,json!({"version":2,"type":"event","event":"playlistOffered","payload":{"playlistId":i,"name":list.name,"count":list.ids.len()}}));
                                self.fail.clear();
                            }
                        }}
                    });
                }
            }
            ui.strong(format!(
                "Conectados · {}   /   Recordados · {}",
                h.active.len(),
                h.config.peers.len()
            ));
            if h.config.peers.is_empty() {
                ui.weak("Aún no hay teléfonos vinculados.");
            }
            ScrollArea::vertical().max_height(80.).show(ui, |ui| {
                for peer in h.config.peers.clone() {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(format!(
                            "{} · {}",
                            h.config
                                .names
                                .get(&peer)
                                .map(String::as_str)
                                .unwrap_or("Android v1"),
                            &peer[..6]
                        ));
                        if h.active.contains_key(&peer)
                            && action(ui, icons::POWER, "Desconectar", false)
                        {
                            h.active.remove(&peer);
                        }
                        if action(ui, icons::LINK_BREAK, "Desvincular", false) && !h.revoke(&peer) {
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
    fn issue(&mut self, ctx: &Context, h: &mut Shared) {
        self.qr = None;
        if !addresses().iter().any(|(ip, _)| Some(*ip) == h.config.ip) {
            h.qr = None;
            self.fail = "La dirección cambió. Desactiva Connect y elige la red actual.".into();
            return;
        }
        self.fail.clear();
        h.window = None;
        let data = if self.legacy {
            make_qr(h)
        } else {
            let window = pairing::Window::new();
            let text=json!({"format":"nextbox-connect-2","host":h.config.ip,"port":PORT,"deviceId":pairing::identity(&h.config),"code":window.code,"sha256":hash(&h.config.cert)}).to_string();
            h.qr = Some((String::new(), window.until));
            h.window = Some(window);
            text
        };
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
            self.qr = Some(ctx.load_texture("Vincular", image, TextureOptions::NEAREST));
        }
    }
    pub fn hide_code(&mut self) {
        self.qr = None;
        if let Some(l) = &self.link {
            let mut h = l.hub.lock().unwrap();
            h.qr = None;
            h.pending = None;
            h.window = None;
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

impl Connect {
    pub(crate) fn quick_controls(&mut self, ui: &mut Ui) {
        use egui_phosphor::regular as icons;
        use view::prefs::action;
        ui.heading("Nextbox Connect");
        ui.add_space(9.);
        ui.colored_label(
            view::accent(),
            if self.online {
                "Control remoto activo"
            } else if self.link.is_some() {
                "Esperando teléfono"
            } else {
                "Desactivado"
            },
        );
        ui.label(format!("{}  ·  Esta PC", machine()));
        ui.add_space(8.);
        if let Some(link) = &self.link {
            let hub = link.hub.clone();
            let mut h = hub.lock().unwrap();
            if let Some(p) = h.pending.as_ref().filter(|p| p.until > Instant::now()) {
                ui.label(format!("Solicitud de {} · {}", p.name, p.from));
                ui.horizontal(|ui| {
                    for (name, yes) in [("Permitir", true), ("Rechazar", false)] {
                        if action(ui, if yes { icons::CHECK } else { icons::X }, name, yes) {
                            let _ = p.accept.send(yes);
                        }
                    }
                });
            } else if let Some(q) = &self.qr {
                let ttl = h.qr.as_ref().map_or(0, |(_, until)| {
                    until.saturating_duration_since(Instant::now()).as_secs()
                });
                if ttl > 0 {
                    ui.vertical_centered(|ui| {
                        if let Some(w) = &h.window {
                            ui.heading(&w.code);
                            ui.label(format!("IP local · {}",link.address));
                        }
                        ui.image(q);
                        ui.weak(format!("Escanea desde Android · {ttl} s"));
                        ui.strong(format!("Huella · {}", &hash(&h.config.cert)[..12]));
                    });
                    ui.ctx().request_repaint_after(Duration::from_secs(1));
                } else {
                    self.qr = None;
                    h.qr = None;
                }
            } else if h.config.peers.len() < 12
                && action(ui, icons::QR_CODE, "Vincular teléfono", true)
            {
                self.issue(ui.ctx(), &mut h);
            }
            for peer in h.config.peers.clone() {
                ui.horizontal_wrapped(|ui| {
                    ui.label(format!(
                        "{} · {}",
                        h.config
                            .names
                            .get(&peer)
                            .map(String::as_str)
                            .unwrap_or("Android v1"),
                        &peer[..6]
                    ));
                    if h.active.contains_key(&peer) {
                        if action(ui, icons::POWER, "Desconectar", false) {
                            h.active.remove(&peer);
                        }
                    } else {
                        ui.weak("Sin conexión");
                    }
                });
            }
            if action(ui, icons::POWER, "Desactivar Connect", false) {
                h.config.enabled = false;
                if h.config.save(&h.path) {
                    drop(h);
                    self.retry = false;
                    self.done = None;
                    self.results.clear();
                    self.link = None;
                    self.qr = None;
                    self.online = false;
                } else {
                    h.config.enabled = true;
                    self.fail = "No se pudo guardar el cambio".into();
                }
            }
        } else {
            let ips = addresses();
            if !ips.iter().any(|a| Some(a.0) == self.address) {
                self.address = discovery::interfaces().iter().find(|i| !i.3).map(|a| a.0);
            }
            if ips.is_empty() {
                ui.weak("Conecta la PC a tu red local.");
            }
            for (ip, _) in ips {
                if action(
                    ui,
                    icons::DESKTOP,
                    &ip.to_string(),
                    self.address == Some(ip),
                ) {
                    self.address = Some(ip);
                }
            }
            if self.address.is_some() && action(ui, icons::WIFI_HIGH, "Activar en esta red", true) {
                self.start(ui.ctx());
            }
        }
        if !self.fail.is_empty() {
            ui.colored_label(Color32::LIGHT_RED, &self.fail);
        }
    }
}
