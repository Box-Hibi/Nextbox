use super::*;
const INVITE: &str = "https://discord.gg/4eFGkYukW4";

const BLURPLE: Color32 = Color32::from_rgb(88, 101, 242);
const MUTED: Color32 = Color32::from_rgb(186, 196, 219);
const MINT: Color32 = Color32::from_rgb(91, 224, 176);
const LILAC: Color32 = Color32::from_rgb(184, 170, 255);

pub(super) fn mark(ui: &Ui, at: Pos2, size: f32, tint: Color32) {
    let id = egui::Id::new("discord-brand");
    let ctx = ui.ctx();
    let texture = ctx
        .data(|d| d.get_temp::<TextureHandle>(id))
        .unwrap_or_else(|| {
            let bytes = include_bytes!("../../assets/discord.png");
            let img = library::decode(bytes, 160).expect("Discord PNG");
            let tex = ctx.load_texture("discord-brand", img, TextureOptions::LINEAR);
            ctx.data_mut(|d| d.insert_temp(id, tex.clone()));
            tex
        });
    let bounds = Rect::from_center_size(at, Vec2::splat(size));
    Image::new(&texture).tint(tint).paint_at(ui, bounds);
}

fn card(ui: &Ui, r: Rect, profile: bool) {
    let id = egui::Id::new(("discord-card", profile));
    let ctx = ui.ctx();
    let texture = ctx
        .data(|d| d.get_temp::<TextureHandle>(id))
        .unwrap_or_else(|| {
            let left = if profile {
                [55, 61, 119]
            } else {
                [67, 48, 102]
            };
            let mut pixels = Vec::new();
            for x in 0..128 {
                let weight = (1.0 - x as f32 / 127.).powi(3);
                for (a, b) in left.into_iter().zip([29, 37, 56]) {
                    pixels.push((b as f32 + (a - b) as f32 * weight) as u8);
                }
                pixels.push(255);
            }
            let img = ColorImage::from_rgba_unmultiplied([128, 1], &pixels);
            let tex = ctx.load_texture("discord-card", img, TextureOptions::LINEAR);
            ctx.data_mut(|d| d.insert_temp(id, tex.clone()));
            tex
        });
    Image::new(&texture).corner_radius(16).paint_at(ui, r);
    prefs::rim(ui, r, 16, glass::white(24));
}

fn report(ui: &mut Ui) -> bool {
    let r = band(ui, 48.);
    let response = hit(ui, r, Sense::click()).on_hover_text(INVITE);
    block(
        ui,
        r,
        14,
        if response.hovered() {
            Color32::from_rgb(79, 89, 207)
        } else {
            Color32::from_rgb(52, 59, 135)
        },
    );
    mark(ui, r.left_center() + vec2(26., 0.), 25., WHITE);
    title(
        ui,
        r.left() + 51.,
        r.center().y,
        "Reportar un error en Discord",
        15.,
        WHITE,
        r.width() - 94.,
    );
    center(
        ui,
        r.right_center() - vec2(22., 0.),
        ic::ARROW_UP_RIGHT,
        18.,
        WHITE,
    );
    response.widget_info(|| {
        WidgetInfo::labeled(WidgetType::Button, true, "Reportar un error en Discord")
    });
    response.clicked()
}
impl App {
    fn open_invite(&mut self, ctx: &Context) {
        // Open only the built-in support link. Notices cannot supply links or commands.
        #[cfg(windows)]
        {
            use windows_sys::Win32::UI::Shell::ShellExecuteW;
            let url: Vec<u16> = INVITE.encode_utf16().chain([0]).collect();
            let ptr = std::ptr::null();
            let result =
                unsafe { ShellExecuteW(std::ptr::null_mut(), ptr, url.as_ptr(), ptr, ptr, 1) };
            if result as isize > 32 {
                return;
            }
        }
        ctx.copy_text(INVITE.into());
        self.note("Enlace de Discord copiado.");
    }
    pub(crate) fn beta_notice(&mut self, ctx: &Context) {
        if self.db.beta_read {
            return;
        }
        let mut done = false;
        let modal=Modal::new("first-beta".into()).frame(prefs::surface(ctx)).show(ctx,|ui|{
            ui.set_width(414.);
            ui.spacing_mut().item_spacing.y=14.;
            let header=band(ui,58.);
            Image::new(&self.logo).paint_at(ui,Rect::from_center_size(header.left_center()+vec2(23.,0.),Vec2::splat(46.)));
            title(ui,header.left()+60.,header.center().y-12.,"NEXTBOX PARA WINDOWS",12.,accent(),320.);
            if env!("CARGO_PKG_VERSION_PRE").starts_with("studio") {
                title(ui,header.left()+60.,header.center().y+12.,"Nextbox Studio",24.,WHITE,320.);
                ui.label(RichText::new("Prueba tu mix diario o busca una canción con Ctrl + K. Pulsa F11 mientras escuchas para ampliar la portada y seguir la letra.").size(16.));
                ui.weak("Esta versión usa la biblioteca de pruebas de Motor 2. La versión estable conserva su propia biblioteca.");
            } else if env!("CARGO_PKG_VERSION_PRE").starts_with("orbita") {
                title(ui,header.left()+60.,header.center().y+12.,"Prueba de Órbita",24.,WHITE,320.);
                ui.label(RichText::new("Reproduce una canción y pulsa F11 para elegir Portada, Vinilo o Cine. En Ajustes → Apariencia puedes volver a Nextbox.").size(16.));
                ui.weak("Esta prueba guarda su propia biblioteca y no se actualiza automáticamente.");
            } else {
                title(ui,header.left()+60.,header.center().y+12.,"Te damos la bienvenida",24.,WHITE,320.);
                ui.label(RichText::new("Para recibir nuevas versiones, abre Ajustes → Actualizaciones. Puedes consultar las novedades en la campana.").size(16.));
            }
            ui.label(RichText::new("Si encuentras un error, cuéntanos qué pasó en nuestro servidor de Discord. También puedes abrirlo desde Ajustes.").color(DIM).size(15.));
            if report(ui){ self.open_invite(ctx); }
            let r=band(ui,42.);
            done=prefs::key(ui,r,ic::CHECK,"Entendido",true);
        });
        if done || modal.should_close() {
            self.db.beta_read = true;
            self.changed();
            self.save_db();
        }
    }
    pub(super) fn discord_panel(&mut self, ui: &mut Ui, ctx: &Context) {
        use discord::State;
        let head = band(ui, 42.);
        mark(ui, head.left_center() + vec2(21., 0.), 42., BLURPLE);
        title(
            ui,
            head.left() + 56.,
            head.center().y,
            "Discord",
            28.,
            WHITE,
            255.,
        );

        let linked = self.db.discord;
        let online = self.presence.online();
        let account = self.presence.profile.as_ref();
        let r = band(ui, 94.);
        card(ui, r, true);
        let photo = rect(r.left() + 16., r.top() + 16., 62., 62.);
        if let Some(avatar) = &self.presence.avatar {
            Image::new(avatar).corner_radius(31).paint_at(ui, photo);
        } else {
            ui.painter().circle_filled(photo.center(), 31., BLURPLE);
            if let Some(user) = account {
                let first = user.name.chars().next().unwrap_or('?').to_string();
                center(ui, photo.center(), &first, 26., WHITE);
            } else {
                mark(ui, photo.center(), 34., WHITE);
            }
        }
        let button_width = if linked { 119. } else { 168. };
        let button = rect(
            r.right() - button_width - 15.,
            r.center().y - 19.,
            button_width,
            38.,
        );
        let x = photo.right() + 15.;
        let y = r.center().y;
        if let Some(user) = account {
            let dot = button.left() - 105.;
            let w = dot - x - 12.;
            title(ui, x, y - 12., &user.name, 20., WHITE, w);
            title(
                ui,
                x,
                y + 14.,
                &format!("@{}", user.username),
                13.5,
                MUTED,
                w,
            );
            let (status, tint) = if online { ("Conectado", MINT) } else { ("Sin conexión", MUTED) };
            ui.painter().circle_filled(pos2(dot, y), 4.5, tint);
            text(ui, dot + 11., y, status, 13., WHITE);
        } else {
            let (main, sub) = if !linked {
                ("Sin vincular", "Usa Discord de escritorio")
            } else if self.presence.state == State::Offline {
                ("Sin vincular", "Reconexión automática")
            } else {
                ("Conectando…", "Esperando la cuenta de Discord")
            };
            let w = button.left() - x - 8.;
            title(ui, x, y - 12., main, 17., WHITE, w);
            title(ui, x, y + 13., sub, 13., MUTED, w);
        }
        let label = if account.is_some() {
            "Desvincular"
        } else if linked {
            "Cancelar"
        } else {
            "Vincular con Discord"
        };
        if prefs::key(ui, button, "", label, !linked) {
            self.db.discord = !linked;
            if linked { self.presence.unlink(); }
            self.presence.sync(&self.db, &self.now, ctx);
            self.changed();
            self.save_db();
            ctx.request_repaint();
        }

        if self.db.discord && !online {
            if self.presence.profile.is_some() {
                ui.weak("Último perfil confirmado. La actividad está desconectada.");
            }
            if let Some(reason) = self.presence.reason {
                ui.label(reason);
                ui.horizontal(|ui| {
                    if ui.button("Abrir Discord").clicked() {
                        #[cfg(windows)]
                        {
                            use windows_sys::Win32::UI::Shell::ShellExecuteW;
                            let url: Vec<u16> = "discord://-/channels/@me".encode_utf16().chain([0]).collect();
                            let ptr = std::ptr::null();
                            if (unsafe { ShellExecuteW(std::ptr::null_mut(), ptr, url.as_ptr(), ptr, ptr, 1) } as isize) <= 32 {
                                self.note("No se pudo abrir Discord de escritorio.");
                            }
                        }
                        self.presence.retry();
                        ctx.request_repaint();
                    }
                    if ui.button("Reintentar").clicked() {
                        self.presence.retry();
                        ctx.request_repaint();
                    }
                });
            }
        }
        if self.db.discord && self.presence.profile.is_some() {
            let row = band(ui, 56.);
            let response = hit(ui, row, Sense::click());
            if response.clicked() {
                self.db.discord_muted = !self.db.discord_muted;
                self.presence.sync(&self.db, &self.now, ctx);
                self.changed();
                self.save_db();
            }
            let on = !self.db.discord_muted;
            response.widget_info(|| {
                WidgetInfo::selected(
                    WidgetType::Checkbox,
                    true,
                    on,
                    "Compartir actividad de escucha",
                )
            });
            title(
                ui,
                row.left(),
                row.top() + 14.,
                "Compartir actividad de escucha",
                18.,
                WHITE,
                row.width() - 70.,
            );
            let message = if on {
                "Al pausar, se oculta la canción."
            } else {
                "La cuenta sigue vinculada sin compartir música."
            };
            text(ui, row.left(), row.bottom() - 14., message, 14., MUTED);
            prefs::switch(
                ui,
                row.right_center() - vec2(29., 0.),
                if on { 1. } else { 0. },
                on,
            );
            if online {
                self.discord_preview(ui);
                ui.weak("Quién puede ver tu actividad depende de tu privacidad en Discord.");
            }
        } else if !self.db.discord {
            ui.label("Vincula la cuenta abierta en Discord de escritorio para mostrar tu perfil y compartir la música que escuchas.");
            ui.weak("Puedes dejar de compartir sin desvincular la cuenta.");
        }
        ui.separator();
        if report(ui) {
            self.open_invite(ctx);
        }
    }

    fn discord_preview(&self, ui: &mut Ui) {
        use discord::State;
        let playing = self.now.playing && !self.now.loading && self.now.error.is_none();
        let sharing = !self.db.discord_muted && playing;
        let state = self.presence.state;
        let (status, color) = match state {
            State::Rejected => ("Discord rechazó la solicitud", Color32::LIGHT_RED),
            State::Offline => ("Sin conexión", MUTED),
            State::Connecting => ("Esperando a Discord", MUTED),
            State::Sending => ("Esperando confirmación", MUTED),
            State::Accepted if sharing => ("Discord aceptó la actividad", MINT),
            _ => ("Actividad oculta", MUTED),
        };
        let r = band(ui, 166.);
        card(ui, r, false);
        let left = r.left() + 18.;
        let right = r.right() - 18.;
        let y = r.top() + 25.;
        center(ui, pos2(left + 10., y), ic::MUSIC_NOTES, 20., LILAC);
        let caption = if sharing {
            "Escuchando Nextbox"
        } else {
            "Actividad de escucha"
        };
        title(ui, left + 29., y, caption, 16., WHITE, r.width() - 266.);
        let label = ui.painter().text(
            pos2(right, y),
            Align2::RIGHT_CENTER,
            status,
            FontId::proportional(13.),
            color,
        );
        if color == MINT {
            center(
                ui,
                label.left_center() - vec2(13., 0.),
                ic::CHECK_CIRCLE,
                17.,
                color,
            );
        }
        let art = rect(left, r.top() + 51., 96., 96.);
        let live = self.now.live.as_deref();
        let id = self.now.id.filter(|_| live.is_none());
        let track = id.and_then(|i| self.db.tracks.get(i));
        if let Some(img) = id.and_then(|i| self.texture(i)) {
            Image::new(img).corner_radius(12).paint_at(ui, art);
        } else {
            block(ui, art, 12, glass::white(12));
            Image::new(&self.logo).paint_at(ui, art.shrink(18.));
        }
        let (name, artist) = if let Some(radio) = live {
            (radio, "Radio en directo")
        } else if let Some(t) = track {
            (t.title.as_str(), t.artist.as_str())
        } else {
            (
                "Sin reproducción",
                "Elige una canción para ver la actividad.",
            )
        };
        let x = art.right() + 17.;
        let w = right - x;
        title(ui, x, art.top() + 12., name, 20., WHITE, w);
        title(ui, x, art.top() + 38., artist, 13.5, MUTED, w);
        let total = self.now.duration;
        if live.is_none() && track.is_some() && total.is_finite() && total > 0. {
            let pos = self.now.pos.max(0.).min(total);
            let bar = rect(x, art.top() + 63., w, 5.);
            block(ui, bar, 3, glass::white(46));
            if pos > 0. {
                block(ui, rect(x, bar.top(), w * pos / total, 5.), 3, LILAC);
            }
            text(ui, x, art.bottom() - 9., &clock(pos as u64), 13., MUTED);
            ui.painter().text(
                pos2(right, art.bottom() - 9.),
                Align2::RIGHT_CENTER,
                clock(total as u64),
                FontId::proportional(13.),
                MUTED,
            );
        }
    }
}
#[test]
fn beta_notice_persists() {
    let mut db = Library::default();
    assert!(!db.beta_read && !db.discord);
    db.beta_read = true;
    let saved: Library = serde_json::from_slice(&serde_json::to_vec(&db).unwrap()).unwrap();
    assert!(saved.beta_read && !saved.discord);
}

#[test]
fn discord_panel_fits_and_uses_bundled_mark() {
    let ctx = Context::default();
    let mut app = App::new(&ctx, None, vec![]);
    app.db.discord = true;
    app.presence.profile = discord::account(&serde_json::json!({
        "id": "123", "username": "usuario_de_prueba", "global_name": "Nombre largo ".repeat(8)
    }));
    app.presence.state = discord::State::Accepted;
    app.db.tracks.push(Track {
        path: "music.wav".into(),
        title: "Una canción de prueba ".repeat(6),
        artist: "Artista".into(),
        album: String::new(),
        seconds: 232,
    });
    app.now.id = Some(0);
    app.now.duration = 232.;
    app.now.pos = 92.;
    app.now.playing = true;
    for w in [472., 740., 980.] {
        let input = RawInput {
            screen_rect: Some(rect(0., 0., w + 40., 720.)),
            ..Default::default()
        };
        let output = ctx.run(input, |ctx| {
            CentralPanel::default().show(ctx, |ui| {
                // CentralPanel fills the window. Measure the actual settings column.
                let bounds = rect(12., 12., w, 680.);
                let mut body = panel(ui, bounds);
                body.spacing_mut().item_spacing.y = 14.;
                prefs::style(&mut body);
                app.discord_panel(&mut body, ctx);
                let used = body.min_rect();
                assert!(used.width() <= w + 1., "{used:?} in {bounds:?}");
                assert!(used.height() <= bounds.height());
            });
        });
        assert!(!output.shapes.is_empty());
    }
}
