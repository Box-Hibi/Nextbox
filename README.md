# Nextbox para Windows

Versión 0.7.0 para Windows 10 y 11 de 64 bits. Reproductor escrito en Rust con egui y Rodio. La interfaz reúne la biblioteca, el catálogo y la cola en una ventana nativa.

## Probar la versión portable

En [Releases](https://github.com/Box-Hibi/Nextbox/releases) descarga **Nextbox-Windows-x64.zip** de la última prueba privada. Extrae el ZIP completo y abre **Nextbox.exe**. Mantén la carpeta **motor** junto al ejecutable. Incluye el entorno que necesita el adaptador y funciona sin instalar Java por separado. Esta compilación privada carece de firma digital.

## Reproductor

Pulsa la portada de la barra inferior o **F11** para ampliar el reproductor. La flecha de la esquina superior izquierda y **Esc** vuelven a la biblioteca. Los tres iconos centrales alternan entre portada, video y letras. El engranaje abre **Ajustes**. En las vistas previas puedes elegir el diseño que prefieras.

- **Carrusel** coloca la canción activa en el centro, con hasta cuatro portadas por lado según la cola y el espacio disponible. Las portadas laterales permiten cambiar de canción.
- **Hikiwi** centra la portada, la desplaza a la izquierda al mostrar letras y aprovecha la ventana completa para el video.
- El fondo toma sus tonos de la carátula. Puedes detener el fondo, reducir el movimiento, ocultar la letra sobre el video y compactar la biblioteca. El temporizador pausa la música en la sesión actual.

Arrastra un **MP4 H.264** o un archivo de letras **LRC o TXT** sobre el reproductor ampliado para asociarlo a la canción actual, incluso si es del catálogo en línea. El videoclip y las letras se obtienen de archivos propios. Para pistas locales puedes dejar `Tema.mp3`, `Tema.jpg`, `Tema.lrc` y `Tema.mp4` juntos. Se admiten también carátulas integradas y `cover.jpg`. Windows necesita Media Foundation para el video. El audio sigue a cargo de la canción.

Arrastra la letra para moverla. Haz doble clic sobre ella para ajustar su tamaño. Un clic en una línea sincronizada del LRC salta a ese momento. Haz doble clic sobre el video para encajar la imagen, llenar la pantalla, cambiar el zoom o restablecer el encuadre. Arrastra el video para desplazarlo.

## Inicio y perfil

La portada junto al vinilo es la canción destacada. Usa las flechas de la franja para cambiarla o pulsa el artista para ver su ficha. El buscador está en la barra lateral. **Ver todo** abre las recomendaciones en forma de lista. Los accesos a **Cola** están en el reproductor inferior y en el ampliado.

Pulsa el avatar de la esquina superior izquierda para consultar la versión, el historial y la música local. Allí puedes escribir tu nombre y arrastrar una foto PNG o JPG de hasta 6 MB y 4096 píxeles por lado. Nextbox guarda una miniatura cuadrada local. No hay que mantener el archivo original.

## Favoritas y playlists

El corazón guarda o quita una canción en **Favoritas**, identificada por el gato con ojos de corazón. Los corazones rosas representan canciones guardadas. El icono de lista con un signo más permite añadir la misma canción a varias playlists. Pulsa una lista marcada para quitarla de esa lista. Cada cambio se aplica al pulsar. **Listo** cierra el panel. También puedes elegir **Nueva playlist** y escribir el nombre para crearla directamente con la canción seleccionada.

El botón **+** de la barra lateral crea una playlist vacía. El lápiz dentro de una playlist permite cambiarle el nombre. Las portadas provienen de sus primeras canciones. Al eliminar una canción de Favoritas se conservan sus demás listas.

## Biblioteca y artistas

El gato entre las flechas abre Inicio. Usa **Ctrl + K** o **/** para buscar. En **Artistas** encontrarás los perfiles que sigues y sugerencias. Para consultar uno, pulsa el nombre del artista en el reproductor o haz clic derecho sobre una pista y elige **Ver artista**. Cada ficha muestra los datos que entregue el catálogo, como canciones populares, álbumes, biografía, suscriptores y oyentes mensuales. **Seguir** guarda el perfil en este equipo. No modifica cuentas externas.

El menú contextual permite colocar pistas al principio o al final de la cola. Para añadir música propia arrastra archivos o carpetas a la biblioteca. Se conservan las rutas originales. Se admiten MP3, FLAC, WAV, OGG Vorbis, MP4 y M4A compatibles, AAC y AIFF sin protección según los códecs disponibles en Symphonia.

Usa **Espacio** para reproducir o pausar y **Ctrl + izquierda o derecha** para cambiar de pista. **Ctrl + M** silencia el audio y **Ctrl + arriba o abajo** cambia el volumen de Nextbox. Los datos se guardan en `%LOCALAPPDATA%\Box-Hibi\Nextbox\data\library.json`.

## Escuchar en línea

Al abrir aparece **Inicio**, con recomendaciones públicas de YouTube Music para Ecuador. Escribe el nombre de una canción o artista y pulsa **Enter** o la lupa. En **Top Ecuador** puedes explorar las listas del país. Haz clic derecho sobre una canción en línea y elige **Ir a la radio de la canción** para ver recomendaciones similares. No necesitas importar archivos para usar estas funciones.

Al pulsar una portada se prepara la cola en segundo plano y puedes seguir navegando. La versión de escritorio adapta la selección de audio de Catalog.java de NyxBox con NewPipeExtractor v0.27.1. El adaptador se ejecuta solo al solicitar una pista en línea. Rust y Rodio reciben audio M4A/AAC progresivo en bloques y gestionan la reproducción. Si el proveedor rechaza la solicitud o no ofrece un formato compatible, Nextbox muestra el error dentro de la aplicación. Pulsa reproducir para reintentar o pasa a otra canción.

Usa contenido al que tengas acceso autorizado. El catálogo se consulta sin cuenta. Las búsquedas y los identificadores se envían al proveedor. Las carátulas provienen de sus servidores de imágenes. El programa no inserta publicidad ni abre páginas externas. La disponibilidad depende del proveedor. No guarda los enlaces temporales ni copias del audio en disco. Las fichas de las canciones en cola se guardan localmente para poder usarlas en favoritas, historial y playlists. La biblioteca de Android todavía no se sincroniza.

## Consumo

La interfaz se dibuja con la CPU sin OpenGL y adapta la frecuencia de dibujo a la vista. Windows puede usar la GPU para componer el escritorio. La aplicación interpola los colores del fondo a partir de una malla de baja resolución. Las miniaturas se preparan en segundo plano y el video solo se decodifica en su vista. El motor cambia de pista en un hilo independiente.

La meta es mantenerse por debajo de 300 MB de RAM, con 400 MB como límite deseado, y alrededor del 2–3 % de GPU o menos. Son objetivos que requieren medición en el equipo de uso.

Con una instancia abierta ejecuta `./medir.ps1 -Segundos 60` en PowerShell desde la carpeta extraída. Repite en reposo, con música y con la ventana minimizada. El script muestra media y máximo, y guarda un CSV temporal. RAM_MiB suma los conjuntos de trabajo de Nextbox y los subprocesos Java detectados. Las páginas compartidas pueden contarse varias veces. 300 MB decimales equivalen a unos 286 MiB. GPU_porcentaje es el motor de GPU más ocupado entre esos procesos y queda vacío si Windows no ofrece contadores. El consumo depende del equipo, el controlador, la escala de pantalla y los archivos.

## Desarrollo

Con Rust estable MSVC y las herramientas de compilación C++ de Visual Studio instaladas, ejecuta `cargo test --locked` y `cargo build --release --locked`. El ejecutable se crea en `target/release/nextbox.exe`. Con Temurin JDK 21 x64 en JAVA_HOME y PowerShell 7, ejecuta `./scripts/motor.ps1 -Destination target/release/motor` para empaquetar el adaptador. Las dependencias se comprueban con SHA-256 y el paso de verificación de arranque no accede a música remota. Las pruebas usan archivos temporales y un MP4 sintético con un segundo de color y silencio. Para comprobar los metadatos en vivo ejecuta `cargo test live_metadata -- --ignored --nocapture`. No necesitan altavoces.

El repositorio de Android se mantiene por separado en [NyxBox](https://github.com/Box-Hibi/NyxBox). Iconos de interfaz de [Phosphor](https://phosphoricons.com/) mediante egui-phosphor.

La distribución incluye la licencia de DM Sans en `OFL.txt`.
