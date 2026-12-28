# Nextbox para Windows

Versión 0.5.0 para Windows 10 y 11 de 64 bits. Reproductor escrito en Rust con egui y Rodio. La interfaz reúne la biblioteca, el catálogo y la cola en una ventana nativa.

## Probar la versión portable

En [Releases](https://github.com/Box-Hibi/Nextbox/releases) descarga **Nextbox-Windows-x64.zip** de la última prueba privada. Extrae el ZIP completo y abre **Nextbox.exe**. Mantén la carpeta **motor** junto al ejecutable. Incluye el entorno que necesita el adaptador y funciona sin instalar Java por separado. Esta compilación privada carece de firma digital.

## Navegación y ajustes

La casa abre Inicio. Usa las flechas para volver y avanzar. **Ctrl + K** enfoca el buscador. Pulsa el icono de libros para contraer la biblioteca. **Playlists** filtra las listas y **Archivos** abre la música del equipo. La lupa de la columna izquierda busca playlists. **Recientes** alterna entre las últimas listas creadas y el orden alfabético.

En ventanas de al menos 1080 puntos, el panel derecho muestra sugerencias o la canción actual y las siguientes. Usa el botón circular de reproducción junto al micrófono para recuperarlo si lo cierras. En cualquier tamaño, el botón de cola de la barra inferior muestra la lista completa.

En el engranaje elige el tono y la transparencia del cristal. Puedes usar una barra negra, reducir el movimiento, contraer la biblioteca o activar el reproductor ampliado en crema. Estas preferencias se guardan en el equipo. El temporizador de pausa de 15, 30, 45 o 60 minutos solo se aplica a la sesión en curso y sigue activo al minimizar la ventana.

## Escuchar en línea

Al abrir aparece **Inicio**, con recomendaciones públicas de YouTube Music para Ecuador. Escribe el nombre de una canción o artista y pulsa **Enter** o la lupa. En **Top Ecuador** puedes explorar las listas del país. Haz clic derecho sobre una canción en línea y elige **Ir a la radio de la canción** para ver recomendaciones similares. No necesitas importar archivos para usar estas funciones.

Al pulsar una portada se prepara la cola en segundo plano y puedes seguir navegando. La versión de escritorio adapta la selección de audio de Catalog.java de NyxBox con NewPipeExtractor v0.27.1. El adaptador se ejecuta solo al solicitar una pista en línea. Rust y Rodio reciben audio M4A/AAC progresivo en bloques y gestionan la reproducción. Si el proveedor rechaza la solicitud o no ofrece un formato compatible, Nextbox muestra el error dentro de la aplicación. Pulsa reproducir para reintentar o pasa a otra canción.

Usa contenido al que tengas acceso autorizado. El catálogo se consulta sin cuenta. Las búsquedas y los identificadores se envían al proveedor. Las carátulas provienen de sus servidores de imágenes. El programa no inserta publicidad ni abre páginas externas. La disponibilidad depende del proveedor. No guarda los enlaces temporales ni copias del audio en disco. Las fichas de las canciones en cola se guardan localmente para poder usarlas en favoritas, historial y playlists. La biblioteca de Android todavía no se sincroniza.

## Reproductor y archivos locales

Arrastra canciones o carpetas a la ventana o usa el icono de carpeta de la barra superior o el de archivo en **Archivos locales**. La biblioteca conserva las rutas de los originales. Si mueves una canción, vuelve a importarla desde la nueva ubicación. Se admiten MP3, FLAC, WAV, OGG Vorbis, MP4 y M4A compatibles, AAC y AIFF sin protección. Los códecs concretos dependen de Symphonia.

- Selecciona una pista para reproducir desde esa posición en la vista actual. El botón aleatorio de una lista la reproduce mezclada. El botón de mezcla inferior cambia solo las canciones siguientes si hay una pista activa.
- El signo + dentro de un círculo guarda la canción en **Tus me gusta**. El icono de lista junto a cada pista permite crear playlists y añadir o quitar canciones.
- El clic derecho en una canción permite guardarla o moverla al principio o al final de las siguientes. Si no hay una pista activa, comienza una cola nueva. En la vista de cola también puedes quitar canciones pendientes.
- Usa **Espacio** para reproducir o pausar y **Ctrl + flecha izquierda o derecha** para cambiar de pista. **Ctrl + M** silencia el audio. **Ctrl + arriba o abajo** cambia el volumen en pasos del 5 %.
- **Modo juego** recuerda un volumen independiente que empieza en el 25 %. El control de volumen afecta solo a Nextbox.
- Pulsa la portada del minirreproductor o **F11**. **Normal** muestra la cola con portadas. **Video** usa un MP4 con H.264 del mismo nombre o uno que elijas con el icono de carpeta. Windows necesita Media Foundation. El sonido siempre lo dirige la canción. **Portada y letras** admite LRC con tiempos o TXT. Pulsa una línea sincronizada para ir a ella. **Esc** vuelve a la biblioteca.
- Para `Tema.mp3` puedes colocar `Tema.jpg`, `Tema.lrc` y `Tema.mp4` en la misma carpeta. También se leen carátulas integradas y `cover.jpg`. El reproductor limita las dimensiones de las imágenes.
- Las canciones en línea también usan los controles, la cola y las playlists de Nextbox. Para las letras y los videoclips de estas canciones, elige tus propios archivos con el botón de carpeta.

Los datos se guardan localmente en `%LOCALAPPDATA%\Box-Hibi\Nextbox\data\library.json`. No se copian los audios. Quedan pendientes la radio Hibi, la sincronización y los enlaces entre Android y Windows.

## Consumo

La escena de cristal se guarda en memoria hasta que cambie la vista, el tamaño o el estilo. La biblioteca prepara miniaturas en segundo plano para las filas visibles. La ventana dibuja directamente en memoria con la CPU y responde a eventos. Funciona sin OpenGL. Windows puede usar la GPU para componer el escritorio. La frecuencia de dibujo se adapta a la vista. Solo se decodifica vídeo en la vista correspondiente y los cálculos del cristal se reutilizan al dibujar el progreso. El motor cambia de pista en un hilo independiente. Se dibujan solo las filas visibles y la importación usa lotes limitados.

La meta es mantenerse por debajo de 300 MB de RAM, con 400 MB como límite deseado, y alrededor del 2–3 % de GPU o menos. Son objetivos que requieren medición en el equipo de uso.

Con una instancia abierta ejecuta `./medir.ps1 -Segundos 60` en PowerShell desde la carpeta extraída. Repite en reposo, con música y con la ventana minimizada. El script muestra media y máximo, y guarda un CSV temporal. RAM_MiB suma los conjuntos de trabajo de Nextbox y los subprocesos Java detectados. Las páginas compartidas pueden contarse varias veces. 300 MB decimales equivalen a unos 286 MiB. GPU_porcentaje es el motor de GPU más ocupado entre esos procesos y queda vacío si Windows no ofrece contadores. El consumo depende del equipo, el controlador, la escala de pantalla y los archivos.

## Desarrollo

Con Rust estable MSVC y las herramientas de compilación C++ de Visual Studio instaladas, ejecuta `cargo test --locked` y `cargo build --release --locked`. El ejecutable se crea en `target/release/nextbox.exe`. Con Temurin JDK 21 x64 en JAVA_HOME y PowerShell 7, ejecuta `./scripts/motor.ps1 -Destination target/release/motor` para empaquetar el adaptador. Las dependencias se comprueban con SHA-256 y el paso de verificación de arranque no accede a música remota. Las pruebas usan archivos temporales y un MP4 sintético con un segundo de color y silencio. Para comprobar los metadatos en vivo ejecuta `cargo test live_metadata -- --ignored --nocapture`. No necesitan altavoces.

El repositorio de Android se mantiene por separado en [NyxBox](https://github.com/Box-Hibi/NyxBox). Iconos de interfaz de [Phosphor](https://phosphoricons.com/) mediante egui-phosphor.

La distribución incluye la licencia de DM Sans en `OFL.txt`.
