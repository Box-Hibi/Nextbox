use super::*;
const INVITE: &str = "https://discord.gg/4eFGkYukW4";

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
    center(
        ui,
        r.left_center() + vec2(26., 0.),
        ic::DISCORD_LOGO,
        26.,
        WHITE,
    );
    title(
        ui,
        r.left() + 51.,
        r.center().y,
        "Reportar errores en Discord",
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
        WidgetInfo::labeled(WidgetType::Button, true, "Reportar errores en Discord")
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
            title(ui,header.left()+60.,header.center().y+12.,"Esta es una beta",24.,WHITE,320.);
            ui.label(RichText::new("Algunas integraciones todavía no funcionan o están incompletas. Las iremos activando en próximas actualizaciones.").size(16.));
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
        ui.heading("Discord");
        Frame::new().fill(Color32::from_rgb(35,36,54)).corner_radius(18).inner_margin(18).show(ui,|ui|{
            ui.set_width(ui.available_width());
            ui.horizontal(|ui|{
                ui.label(RichText::new(ic::DISCORD_LOGO).size(36.).color(Color32::from_rgb(153,163,255)));
                ui.vertical(|ui|{
                    ui.strong("Actividad de escucha");
                    ui.weak(if self.db.discord{self.presence.status.as_str()}else{"Sin vincular"});
                });
            });
            ui.label("Usa la cuenta abierta en Discord de escritorio. Mientras escuchas, comparte título, artista, portada y progreso. Al pausar se oculta la actividad.");
            let on=self.db.discord;
            if prefs::action(ui,ic::DISCORD_LOGO,if on{"Desvincular"}else{"Vincular con Discord"},!on){
                self.db.discord=!on;
                self.presence.sync(&self.db,&self.now,ctx);
                self.changed();
                ctx.request_repaint();
            }
            if on{ui.weak("Para que otros vean tu actividad, permite compartirla en los ajustes de privacidad de Discord.");}
        });
        ui.add_space(4.);
        ui.strong("Ayuda y comentarios");
        if report(ui) {
            self.open_invite(ctx);
        }
        ui.weak("Puedes reportar un problema sin vincular tu cuenta.");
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
