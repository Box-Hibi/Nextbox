use super::*;

#[derive(Clone, Copy, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Appearance {
    pub theme: u8,
    pub zoom: u8,
    pub density: u8,
    pub quality: u8,
    pub bar: u8,
    pub offset: i8,
    pub height: i8,
    pub art: u8,
    pub pane: u8,
}
impl Default for Appearance {
    fn default()->Self{
        Self { theme:0, zoom:100, density:1, quality:1, bar:100, offset:0, height:0, art:100, pane:100 }
    }
}
impl Appearance {
    pub fn sanitize(&mut self){
        self.zoom=((self.zoom.clamp(70,130)+5)/10)*10;
        self.theme=self.theme.min(2);
        self.density=self.density.min(2);
        self.quality=self.quality.min(2);
        self.bar=self.bar.clamp(55,100);
        self.offset=self.offset.clamp(-100,100);
        self.height=self.height.clamp(-6,9);
        self.art=self.art.clamp(60,110);
        self.pane=self.pane.clamp(85,125);
    }
    pub fn gap(self)->f32{[5.,9.,14.][self.density.min(2) as usize]}
    pub fn rail(self,r:Rect)->Rect{
        let free=r.width()*(1.-self.bar as f32/100.);
        rect(r.left()+free*(0.5+self.offset as f32/200.),r.top()+self.height as f32,r.width()-free,r.height())
    }
}
thread_local! {static THEME:std::cell::Cell<u8>=const{std::cell::Cell::new(0)};}
pub fn oled()->bool{THEME.get()==2}
pub fn liquid()->bool{THEME.get()==1}
pub fn surface(base:Color32)->Color32{
    match THEME.get(){
        1=>Color32::from_rgba_unmultiplied(11,21,36,241),
        2=>Color32::BLACK,
        _=>base
    }
}
pub fn apply(ctx:&Context,p:Appearance){
    THEME.set(p.theme);
    let prev=ctx.data_mut(|d|{
        let last=d.get_temp_mut_or_default::<Option<(u8,u8)>>("finish-state".into());
        last.replace((p.theme,p.density))
    });
    if prev!=Some((p.theme,p.density)){
        ctx.style_mut(|s|{
            let v=&mut s.visuals;
            v.window_fill=surface(SIDE);
            v.panel_fill=surface(PANEL);
            v.window_stroke=Stroke::new(1_f32,glass::white(if liquid(){68}else{34}));
            v.extreme_bg_color=if oled(){Color32::BLACK}else{Color32::from_black_alpha(56)};
            let tile=if oled(){Color32::from_gray(18)}else if liquid(){glass::white(24)}else{TILE};
            v.widgets.inactive.bg_fill=tile;
            v.widgets.inactive.weak_bg_fill=tile;
            s.spacing.item_spacing.y=p.gap();
        });
    }
}
pub fn coat(p:&Painter,r:Rect,radius:u8,base:Color32){
    let large=r.width()>54. && r.height()>23.;
    let neutral=base.r().max(base.g()).max(base.b())<=54 && base.a()>180;
    let mist=base.a()>=9 && base.a()<=27 && base.r()==base.a() && base.g()==base.a() && base.b()==base.a();
    if large && (neutral||mist) && (liquid()||oled()) {
        let c=if oled(){Color32::BLACK}else if neutral || r.height()>100.{
            Color32::from_rgba_unmultiplied(10,22,44,128)
        }else{Color32::from_rgba_unmultiplied(84,138,196,base.a()+16)};
        p.rect_filled(r,radius,c);
        if radius>0 {
            p.rect_stroke(r,radius,Stroke::new(1_f32,glass::white(if oled(){33}else{54})),StrokeKind::Inside);
            if liquid() && r.width()>radius as f32*2.+10. {
                let rad=(radius as f32).min(r.height()/2.);
                let mut light=Mesh::default();
                // A curved highlight clipped to the glass rim, including rounded ends.
                for j in 0..=8 {
                    let t=j as f32/8.;
                    let dy=t*(r.height()*0.42).min(58.);
                    let d=(rad-dy).max(0.);
                    let inset=rad-(rad*rad-d*d).max(0.).sqrt()+1.;
                    for (x,a) in [(r.left()+inset,27.),(r.center().x,10.),(r.right()-inset,19.)]{
                        light.colored_vertex(pos2(x,r.top()+1.+dy),glass::white((a*(1.-t).powi(2)) as u8));
                    }
                    if j>0{
                        for k in [j*3,j*3+1]{
                            light.add_triangle(k-3,k-2,k);
                            light.add_triangle(k-2,k+1,k);
                        }
                    }
                }
                p.add(light);
                p.hline(r.x_range().shrink(radius as f32),r.top()+1.,Stroke::new(1_f32,glass::white(78)));
                p.hline(r.x_range().shrink(radius as f32),r.bottom()-1.,Stroke::new(1_f32,Color32::from_black_alpha(44)));
            }
        }
    }else{p.rect_filled(r,radius,base);}
}

pub fn settings(ui:&mut Ui,p:&mut Appearance,changed:&mut bool){
    let old=*p;
    for (name,index,options) in [
        ("Tema",&mut p.theme,["Original","Liquid Glass","Negro OLED"]),
        ("Densidad",&mut p.density,["Compactado","Predeterminado","Espaciado"])
    ]{
        ui.horizontal_wrapped(|ui|{
            ui.add_sized([98.,36.],Label::new(RichText::new(name).strong()));
            for (k,label) in options.into_iter().enumerate(){
                ui.selectable_value(index,k as u8,label);
            }
        });
    }
    ui.horizontal(|ui|{
        ui.strong(format!("Nivel de zoom   {} %",p.zoom));
        if ui.small_button("Restablecer").clicked(){p.zoom=100;}
    });
    let row=band(ui,45.).shrink2(vec2(21.,0.));
    let rail=row.with_max_y(row.top()+20.);
    if let Some(t)=slider(ui,rail,(p.zoom as f32-70.)/60.){
        p.zoom=70+(t.clamp(0.,1.)*6.).round() as u8*10;
    }
    for i in 0..7 {
        let z=70+i*10;
        let x=rail.left()+rail.width()*i as f32/6.;
        let c=if p.zoom==z {accent()}else{DIM};
        ui.painter().circle_filled(pos2(x,rail.center().y),2.5,c);
        let label=Rect::from_center_size(pos2(x,row.top()+32.),vec2(42.,22.));
        center(ui,label.center(),&format!("{z}%"),12.,c);
        if hit(ui,label,Sense::click()).clicked(){p.zoom=z;}
    }
    if ui.ctx().zoom_factor()+0.01<p.zoom as f32/100.{
        ui.weak("Amplía la ventana para aplicar todo el zoom.");
    }
    ui.collapsing(format!("{}  Editar reproductor y panel lateral",ic::PENCIL_SIMPLE),|ui|{
        ui.label("Barra de progreso · todos los estilos");
        ui.add(Slider::new(&mut p.bar,55..=100).text("Ancho de la barra").suffix("%"));
        ui.add(Slider::new(&mut p.offset,-100..=100).text("Izquierda / derecha"));
        ui.add(Slider::new(&mut p.height,-6..=9).text("Arriba / abajo"));
        ui.add(Slider::new(&mut p.art,60..=110).text("Portada inferior").suffix("%"));
        ui.add(Slider::new(&mut p.pane,85..=125).text("Panel derecho").suffix("%"));
        if ui.button("Restablecer reproductor").clicked(){
            *p=Appearance{theme:p.theme,zoom:p.zoom,density:p.density,quality:p.quality,..Default::default()};
        }
    });
    if old!=*p{*changed=true;ui.ctx().request_repaint();}
}

#[test]
fn legacy_and_extremes(){
    let db:Library=serde_json::from_str("{}").unwrap();
    assert_eq!(db.look,Appearance::default());
    let mut a=Appearance{zoom:255,theme:255,density:255,bar:0,offset:127,..Default::default()};
    a.sanitize();
    assert_eq!((a.zoom,a.density,a.theme),(130,2,2));
    let r=rect(10.,10.,310.,22.);
    assert!(a.rail(r).right()<=r.right()+0.01);
    assert_eq!(serde_json::from_str::<Appearance>(&serde_json::to_string(&a).unwrap()).unwrap(),a);
}
