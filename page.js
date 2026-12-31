const $=s=>document.querySelector(s), all=s=>[...document.querySelectorAll(s)]
const menu=$('nav'), burger=$('.burger'), hero=$('.hero')
function toggleMenu(open){
  menu.classList.toggle('expanded',open)
  burger.setAttribute('aria-expanded',String(open))
  burger.setAttribute('aria-label',open?'Cerrar menú':'Abrir menú')
}
burger.onclick=()=>toggleMenu(!menu.classList.contains('expanded'))
document.addEventListener('click',e=>{if(!burger.contains(e.target))toggleMenu(false)})
document.addEventListener('keydown',e=>{if(e.key==='Escape')toggleMenu(false)})
function show(name){
  const old=$('dialog[open]')
  if(old)old.close()
  const dialog=document.getElementById(name)
  dialog.showModal()
  dialog.scrollTop=0
}
all('[data-open]').forEach(b=>b.onclick=()=>show(b.dataset.open))
all('dialog').forEach(d=>{
 d.querySelector('.close').onclick=()=>d.close()
 d.addEventListener('click',e=>{
   const r=d.getBoundingClientRect()
   if(e.target===d&&(e.clientX<r.left||e.clientX>r.right||e.clientY<r.top||e.clientY>r.bottom))d.close()
 })
})
all('[data-color]').forEach(b=>b.onclick=()=>{
 document.body.dataset.mode=b.dataset.color
 all('[data-color]').forEach(other=>other.setAttribute('aria-pressed',String(other===b)))
})
const info=[
 ['Portada','Abre el reproductor ampliado para ver la carátula y las próximas canciones. Puedes mover una canción al principio de la cola sin interrumpir la que suena.'],
 ['Letras','En Portada y letras, sigue el texto sincronizado cuando esté disponible. Pulsa un verso para saltar a esa parte de la canción o ajusta la sincronización desde el menú del reproductor.'],
 ['Videoclips','En la RC2, al entrar en Video se busca automáticamente el clip de la canción. Puedes limitar la resolución hasta 1080p o activar la letra desde el menú de tres puntos. La calidad y el video disponibles dependen del proveedor.']
]
const cards=all('.feature'), row=$('.cards'), mobile=matchMedia('(max-width:800px)')
let first=0
function draw(){
 cards.forEach((c,i)=>{
   const k=(i-first+3)%3
   c.style.order=k
   c.hidden=k>=(mobile.matches?1:2)
 })
 all('.ticks i').forEach((e,i)=>e.classList.toggle('current',i===first))
}
function step(n){first=(first+n+3)%3;draw()}
$('.prev').onclick=()=>step(-1)
$('.next').onclick=()=>step(1)
mobile.addEventListener('change',()=>{draw();toggleMenu(false)})
draw()
let touch
row.addEventListener('touchstart',e=>{touch=e.touches[0].clientX},{passive:true})
row.addEventListener('touchend',e=>{const dx=e.changedTouches[0].clientX-touch;if(Math.abs(dx)>55)step(dx<0?1:-1)},{passive:true})
cards.forEach((b,i)=>b.onclick=()=>{
 $('#featureTitle').textContent=info[i][0]
 $('#featureInfo p').textContent=info[i][1]
 show('featureInfo')
})
for(let i=0;i<22;i++){
 const line=document.createElement('i')
 line.style.setProperty('--h',(22+74*Math.abs(Math.sin(i*2.87)*Math.cos(i*2.3)))+'%')
 line.style.setProperty('--delay',(-i*.37)+'s')
 $('.wave').append(line)
}
if('IntersectionObserver' in window){
 document.body.classList.add('ready')
 const watcher=new IntersectionObserver(es=>es.forEach(e=>{
  if(e.isIntersecting){e.target.classList.add('seen');watcher.unobserve(e.target)}
 }),{threshold:.08})
 all('.reveal').forEach(e=>watcher.observe(e))
}
if(!matchMedia('(prefers-reduced-motion:reduce)').matches){
 let waiting=false
 addEventListener('scroll',()=>{
   if(!waiting)requestAnimationFrame(()=>{
    hero.style.setProperty('--progress',Math.min(1,scrollY/hero.offsetHeight))
    waiting=false
   })
   waiting=true
 },{passive:true})
}
