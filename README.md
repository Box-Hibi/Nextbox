<div align="center">
  <img src="assets/nextbox.png" width="76" height="76" alt="Logo de Nextbox">
  <h1>Nextbox para Windows</h1>
  <p>Tu música, tus playlists y tus videoclips en un reproductor de escritorio escrito en Rust.</p>
  <p><strong><a href="https://box-hibi.github.io/Nextbox/">Visitar la página oficial</a> · <a href="https://github.com/Box-Hibi/Nextbox/releases/latest/download/Nextbox-Setup.exe">Descargar para Windows</a> · <a href="https://github.com/Box-Hibi/Nextbox/releases/latest/download/Nextbox-Portable.exe">Versión portable</a></strong></p>
  <p>Windows 10 y 11 · x64 · <a href="https://github.com/Box-Hibi/Nextbox/releases/tag/windows-0.21.3">Versión oficial 0.21.3</a> · <a href="https://discord.gg/4eFGkYukW4">Comunidad en Discord</a></p>
</div>

[![Inicio de Nextbox con recomendaciones, controles y cola lateral](docs/imagenes/inicio.webp)](https://box-hibi.github.io/Nextbox/)

## Novedades de la 0.21.3

- En **Video → ••• Videos** elige otra versión o repite la búsqueda automática. Se mantiene el audio. La disponibilidad depende del proveedor y algunas versiones pueden tener una introducción diferente.
- Usa **Descargas → Seleccionar** para borrar copias locales sin quitar canciones de tus playlists. En **Ajustes → Almacenamiento** revisa el espacio por categoría.
- La barra lateral incluye Historial e Importar música. La campana muestra avisos resumidos que puedes desplegar.
- **Nextbox Store** está en preparación. La única interfaz general instalada es Nextbox.

## Empieza a escuchar

| Si quieres… | Elige esta opción |
| --- | --- |
| Instalar Nextbox en tu PC | Abre [Nextbox-Setup.exe](https://github.com/Box-Hibi/Nextbox/releases/latest/download/Nextbox-Setup.exe) y sigue el asistente. |
| Abrir la aplicación sin instalar | Ejecuta [Nextbox-Portable.exe](https://github.com/Box-Hibi/Nextbox/releases/latest/download/Nextbox-Portable.exe). El motor se prepara durante el primer inicio. |
| Actualizar desde la 0.20.0 hasta la 0.21.2 | Abre **Ajustes → Actualizaciones → Buscar actualizaciones** y pulsa **Instalar** en la campana. |
| Pasar de Nextbox Prueba a la edición normal | Cierra la prueba y abre el instalador oficial. Ambas ediciones guardan la biblioteca por separado. |

El instalador y el portable comparten la biblioteca de la edición normal. El archivo ZIP de la publicación sirve al actualizador. Los manifiestos de actualización se firman con Ed25519. Los ejecutables de esta versión carecen de certificado Authenticode de Windows.

## Un reproductor para cada momento

- **Inicio y búsqueda.** Encuentra canciones, artistas y álbumes, explora las recomendaciones o añade tus archivos locales a la biblioteca.
- **Reproductor ampliado.** Pulsa **F11** y elige entre Carrusel, Hikiwi, Escritorio y Cristal. Alterna entre la portada, las letras sincronizadas y el video.
- **Cola y playlists.** Arrastra las canciones para cambiar el orden, elige qué sonará después y personaliza las portadas de tus listas.
- **Sonido.** Ajusta el ecualizador de nueve bandas, programa una pausa o activa la precarga opcional en **Ajustes → Sonido**.
- **Radio.** Explora emisoras en el globo interactivo y busca estaciones por nombre o país.
- **Nextbox Connect.** Controla la reproducción de la PC desde un Android compatible en la misma red. Consulta la [guía de vinculación](NEXTBOX_CONNECT_V2.md).
- **Discord.** Vincula tu perfil y decide si quieres compartir tu actividad de escucha.

![Cola de reproducción de Nextbox sobre el reproductor Cristal](docs/imagenes/cola.webp)

## Videoclips en la versión 0.21.3

En el reproductor ampliado, pulsa **Video**. Nextbox busca el clip asociado en YouTube Music y compara el artista y el título con resultados de YouTube. Reconoce variantes con artistas invitados y nombres de álbumes. Si el MP4 falla al abrirse, puede volver a intentarlo hasta 480p.

Si no aparece el video, abre **••• Videos** para ver las coincidencias y elegir otra o repetir la búsqueda. También puedes arrastrar un MP4 H.264 propio sobre el reproductor. La disponibilidad depende del proveedor y de los componentes multimedia de Windows.

## Atajos

| Teclas | Acción |
| --- | --- |
| **Ctrl + K** o **/** | Buscar música |
| **Espacio** | Reproducir o pausar |
| **Ctrl + ←** y **Ctrl + →** | Ir a la pista anterior o siguiente |
| **F11** | Abrir o cerrar el reproductor ampliado |
| **Ctrl + Mayús + M** | Activar el minirreproductor flotante |
| **Esc** | Volver a la vista anterior |

## Ayuda y privacidad

La biblioteca se guarda en la PC. El catálogo en línea envía búsquedas e identificadores al proveedor. Usa material propio o con autorización para las descargas. La [guía completa](docs/GUIA.md) explica la caché, los controles, las opciones de reproducción y la compilación para Windows.

Para reportar un problema, indica la versión, qué hiciste y qué mensaje apareció en [Discord](https://discord.gg/4eFGkYukW4) o en [Issues](https://github.com/Box-Hibi/Nextbox/issues). Evita publicar códigos de vinculación y datos privados.

## Créditos y licencia

**Nextbox para Windows · Proyecto original de [Box-Hibi](https://github.com/Box-Hibi).** El reproductor integra trabajo de HikibiBox, Rust, egui, Rodio y Symphonia. El motor emplea NewPipeExtractor y yt-dlp. La interfaz usa DM Sans y Phosphor Icons. La radio utiliza Radio Browser, Natural Earth y NASA GIBS.

El programa se distribuye bajo **[GNU GPLv3](LICENSE)**. Conserva los créditos y distingue las versiones modificadas de la publicación oficial. Consulta las [condiciones de atribución y uso del nombre](NOTICE.md), los [avisos de terceros](bridge/NOTICE.txt) y el [código de la versión 0.21.3](https://github.com/Box-Hibi/Nextbox/tree/windows-0.21.3).
