use super::*;

// Register compiled layouts here. Only the selected layout paints a frame.
// Keep playback, history and navigation owned by the same App.
struct Layout {
    key: &'static str,
    name: &'static str,
    page: fn(&mut App,&mut Ui,Rect),
    rail: fn(&mut App,&mut Ui,Rect),
    controls: fn(&mut App,&mut Ui,f32,f32),
}
const INSTALLED:&[Layout]=&[Layout{
    key:"nextbox",name:"Nextbox",page:classic,rail:App::sidebar,controls:App::transport,
},Layout{
    key:"orbita",name:"Órbita",page:orbita::page,rail:App::sidebar,controls:App::transport,
},Layout{
    key:"studio",name:"Studio",page:classic,rail:App::sidebar,controls:App::transport,
}];
pub(super) fn classic(app:&mut App,ui:&mut Ui,r:Rect){
    match app.page{
        Page::Artists=>app.artists(ui,r),
        Page::Online=>app.discover(ui,r),
        _=>app.collection(ui,r),
    }
}
fn active(key:&str)->&'static Layout{
    INSTALLED.iter().find(|l|l.key==key).unwrap_or(&INSTALLED[0])
}
pub(super) fn page(app:&mut App,ui:&mut Ui,r:Rect){(active(&app.db.interface).page)(app,ui,r)}
pub(super) fn rail(app:&mut App,ui:&mut Ui,r:Rect){(active(&app.db.interface).rail)(app,ui,r)}
pub(super) fn controls(app:&mut App,ui:&mut Ui,w:f32,y:f32){(active(&app.db.interface).controls)(app,ui,w,y)}
pub(super) fn picker(ui:&mut Ui,db:&mut Library,changed:&mut bool){
    ui.horizontal_wrapped(|ui|{
        ui.strong("Interfaz general");
        for item in INSTALLED {
            if ui.selectable_label(active(&db.interface).key==item.key,item.name).clicked() && db.interface!=item.key{
                db.interface=item.key.into();
                if item.key=="studio" {db.orbit_stage=0;}
                *changed=true;
            }
        }
    });
    if db.interface=="orbita" || db.interface=="studio" {
        ui.horizontal_wrapped(|ui| {
            ui.strong("Vista al ampliar");
            for (i,label) in ["Portada y letra","Vinilo","Cine","Estilos clásicos"].iter().enumerate(){
                if ui.selectable_label(db.orbit_stage==i as u8,*label).clicked(){
                    db.orbit_stage=i as u8;
                    db.mode=gallery::Mode::Normal;
                    *changed=true;
                }
            }
        });
    }
}
pub(super) fn store(ui:&mut Ui){
    let header=ui.allocate_exact_size(vec2(ui.available_width(),146.),Sense::hover()).0;
    block(ui,header,20,accent().gamma_multiply(0.16));
    let icon=header.left_center()+vec2(53.,0.);
    center(ui,icon,ic::STOREFRONT,46.,accent());
    title(ui,header.left()+100.,header.center().y-19.,"Nextbox Store",28.,WHITE,header.width()-114.);
    title(ui,header.left()+100.,header.center().y+18.,"BETA   /   PRÓXIMAMENTE",13.,accent(),header.width()-114.);
    ui.label("La tienda de interfaces se habilitará en futuras actualizaciones.");
    ui.strong("Instaladas");
    for item in INSTALLED {ui.label(item.name);}
    ui.weak("En Apariencia puedes elegir el estilo de tu reproductor.");
}
#[test]
fn missing_layout_falls_back_to_nextbox(){assert_eq!(active("onda").key,"nextbox");}
