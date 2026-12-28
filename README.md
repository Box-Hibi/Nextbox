# Nextbox para Windows

Versión 0.3.0 para Windows 10 y 11 de 64 bits. Reproductor escrito en Rust con egui y Rodio. El gato de Nextbox y sus tonos turquesa y azul noche identifican la interfaz.

## Probar la versión portable

En [Releases](https://github.com/Box-Hibi/Nextbox/releases) descarga **Nextbox-Windows-x64.zip** de la última prueba privada. Extrae el ZIP y abre **Nextbox.exe**. Esta compilación privada carece de firma digital.

## Personaliza la interfaz

Abre la paleta de **Descubre** o el botón de ajustes junto a **Juego**. Elige un tono de cristal (Menta, Azul, Cereza o Grafito) y ajusta la transparencia de los paneles. El efecto se aplica sobre los colores internos de la app. Si prefieres el diseño claro, activa **Reproductor en crema clásico**. La app conserva la elección al reiniciar.

En el inicio, las flechas de **Para ti** cambian la fila de recomendaciones. **Ver todo** abre la cuadrícula completa. Mientras no haya una pista local seleccionada, los botones de la barra inferior en Descubre permiten cambiar la selección y abrir una canción en YouTube Music. Con una pista local activa, la barra muestra sus controles y su posición.

## Escuchar en línea

Al abrir aparece **Descubre**, con recomendaciones públicas de YouTube Music para Ecuador. Escribe el nombre de una canción o artista y pulsa **Enter** o la lupa. En **Top Ecuador** puedes explorar las listas del país. Pulsa el icono de radio junto a una pista para ver recomendaciones similares. No necesitas importar archivos para usar estas funciones.

Al seleccionar una portada se pausa el audio local y se abre el sitio oficial en la misma ventana mediante Microsoft Edge WebView2. Puede hacer falta pulsar reproducir en el sitio. El botón **Nextbox** cierra la página y vuelve al catálogo. Usa **Abrir en navegador** si el sitio requiere iniciar sesión o restringe la reproducción. Sin WebView2 se intenta abrir el navegador directamente.

El catálogo se consulta sin cuenta. Las búsquedas y los identificadores de radio se envían a YouTube Music y las portadas se solicitan a sus servidores de imágenes. La consulta de metadatos depende de la interfaz web del servicio, que puede cambiar. Los anuncios, permisos de reproducción y disponibilidad dependen del proveedor. No se descarga música ni se sincroniza el historial de Android. Las recomendaciones no usan tu cuenta personal.

## Reproductor de archivos locales

Arrastra canciones o carpetas a la ventana o usa **Añadir música**. La biblioteca conserva las rutas de los originales. Si mueves una canción, vuelve a importarla desde la nueva ubicación. Se admiten MP3, FLAC, WAV, OGG Vorbis, MP4 y M4A compatibles, AAC y AIFF sin protección. Los códecs concretos dependen de Symphonia.

- Selecciona una pista para reproducir desde esa posición en la vista actual. **Mezclar** genera otro orden. **A continuación** muestra la cola completa.
- El corazón guarda favoritas. El icono de lista junto a cada pista permite crear playlists y añadir o quitar canciones.
- Usa **Espacio** para reproducir o pausar y **Ctrl + flecha izquierda o derecha** para cambiar de pista.
- **Modo juego** recuerda un volumen independiente que empieza en el 25 %. El control de volumen afecta solo a Nextbox.
- Pulsa la portada del minirreproductor o **F11**. **Normal** muestra la cola con portadas. **Video** usa un MP4 con H.264 del mismo nombre o uno que elijas con el icono de carpeta. Windows necesita Media Foundation. El sonido siempre lo dirige la canción. **Portada y letras** admite LRC con tiempos o TXT. Pulsa una línea sincronizada para ir a ella. **Esc** vuelve a la biblioteca.
- Para `Tema.mp3` puedes colocar `Tema.jpg`, `Tema.lrc` y `Tema.mp4` en la misma carpeta. También se leen carátulas integradas y `cover.jpg`. El reproductor limita las dimensiones de las imágenes.
- Estas vistas, la cola, el volumen y las playlists locales son independientes de los controles del sitio web.

Los datos se guardan localmente en `%LOCALAPPDATA%\Box-Hibi\Nextbox\data\library.json`. No se copian los audios. Quedan pendientes la radio Hibi, la sincronización y los enlaces entre Android y Windows.

## Consumo

La escena de cristal se guarda en memoria hasta que cambie la vista, el tamaño o el estilo. La biblioteca prepara miniaturas en segundo plano para las filas visibles. La ventana dibuja directamente en memoria con la CPU y responde a eventos. Funciona sin OpenGL. Windows puede usar la GPU para componer el escritorio. La frecuencia de dibujo se adapta a la vista. Solo se decodifica vídeo en la vista correspondiente y WebView2 se activa al abrir la página del proveedor. El motor cambia de pista en un hilo independiente. Se dibujan solo las filas visibles y la importación usa lotes limitados.

La meta es mantenerse por debajo de 300 MB de RAM, con 400 MB como límite deseado, y alrededor del 2–3 % de GPU o menos. Son objetivos que requieren medición en el equipo de uso.

Con una instancia abierta ejecuta `./medir.ps1 -Segundos 60` en PowerShell desde la carpeta extraída. Repite en reposo, con música y con la ventana minimizada. El script muestra media y máximo, y guarda un CSV temporal. RAM_MiB suma los conjuntos de trabajo de Nextbox y los subprocesos WebView2 detectados. Las páginas compartidas pueden contarse varias veces. 300 MB decimales equivalen a unos 286 MiB. GPU_porcentaje es el motor de GPU más ocupado entre esos procesos y queda vacío si Windows no ofrece contadores. El consumo depende del equipo, el controlador, la escala de pantalla y los archivos.

## Desarrollo

Con Rust estable MSVC y las herramientas de compilación C++ de Visual Studio instaladas, ejecuta `cargo test --locked` y `cargo build --release --locked`. El ejecutable se crea en `target/release/nextbox.exe`. Las pruebas usan archivos temporales y un MP4 sintético con un segundo de color y silencio. Para comprobar los metadatos en vivo ejecuta `cargo test live_metadata -- --ignored --nocapture`. No necesitan altavoces.

El repositorio de Android se mantiene por separado en [NyxBox](https://github.com/Box-Hibi/NyxBox). Iconos de interfaz de [Phosphor](https://phosphoricons.com/) mediante egui-phosphor.

La distribución incluye la licencia de DM Sans en `OFL.txt`.
