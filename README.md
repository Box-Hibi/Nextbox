# Nextbox para Windows

Ajustes → Sonido → Reproducción más rápida permite precargar hasta 64 KiB comprimidos de la próxima canción. El modo normal se conserva por defecto. Para Connect usa la beta Android 36 con QR o código de seis dígitos. Para la beta 35 y anteriores activa el QR de compatibilidad.

Nextbox 0.21.1 para Windows 10 y 11 de 64 bits. El instalador conserva la biblioteca de la versión normal. La edición de prueba mantiene sus datos por separado.

## Instalación

Si usas Nextbox 0.20.0 o 0.21.0, abre Ajustes → Actualizaciones → Buscar actualizaciones y pulsa Instalar. Conserva tu biblioteca y la identidad de Connect. En una PC nueva, abre Nextbox-Setup.exe y sigue el asistente. Cierra la otra versión antes de abrir la nueva.

## Cambios de esta versión

**Controles de Windows**. Reproduce una canción y abre el panel multimedia con Win+A. Comprueba el título, el artista, la portada, la posición y la pausa con Nextbox minimizado. Los widgets deben admitir sesiones multimedia de Windows (SMTC).

**Videoclips**. El reproductor busca el video asociado y comprueba el formato MP4 H.264. Al entrar en Video o cambiar de pista, la búsqueda es automática. Se respeta el área visible del fotograma. Para canciones locales se prioriza el MP4 asociado. Si falta y abres Video, se buscan coincidencias por título y artista en línea. Puedes arrastrar tu propio MP4 al reproductor ampliado. La disponibilidad de cada clip depende del proveedor. Si falla la carga, pulsa Reintentar o Buscar en YouTube. Esta última opción abre el navegador y pausa la música. Copia el enlace del video, pégalo en Nextbox, pulsa Usar y reanuda la canción. La elección dura hasta cambiar de pista.

En **Ajustes → Discord**, vincula la sesión de Discord de escritorio y comprueba el avatar, el nombre y el usuario. Puedes mantener la conexión sin compartir música. Al pausar o desactivar el interruptor se solicita retirar la actividad. El indicador «Discord aceptó la actividad» confirma la respuesta de Discord para la canción actual. La visibilidad para otras personas depende de tus ajustes de privacidad en Discord. La foto se obtiene del CDN de Discord. Tras recibir la identidad desde la aplicación de escritorio, Nextbox conserva el último perfil y su imagen en este equipo con la protección de Windows (DPAPI). Si Discord se cierra, el perfil aparece sin conexión. Desvincular elimina esta copia. Si nunca se recibió una identidad, abre Discord de escritorio con tu sesión iniciada y pulsa Reintentar. Para [reportar errores](https://discord.gg/4eFGkYukW4) no hace falta vincular la cuenta.

El símbolo de Discord se distribuye como recurso local a partir de [Simple Icons](https://github.com/simple-icons/simple-icons/blob/develop/icons/discord.svg), que cita la [identidad visual de Discord](https://discord.com/branding). Discord y su logotipo pertenecen a Discord Inc.

El reproductor inicia la misma pista con hasta tres intentos automáticos ante errores recuperables. Descarta los enlaces rechazados, conserva la información de formato y admite respuestas progresivas con tamaño exacto. Si una transmisión se interrumpe, intenta recuperar la posición una vez. Un rechazo persistente del proveedor puede impedir la reproducción. El mapa de Radio, el panel para compartir y la identificación del equipo en Connect se integran en la ventana de Nextbox.

En Ajustes → Apariencia puedes elegir un acento o personalizarlo y revisar el resultado sobre la canción actual. En Favoritas usa Ordenar o Seleccionar para trabajar con varias pistas. La ventana de Descargas muestra el progreso y la cola. Radio se abre desde la biblioteca.

En Video, abre el menú de la esquina superior derecha para encuadrar la imagen, controlar las letras y limitar la resolución. Auto admite hasta 720p. También puedes elegir 480p, 720p o 1080p. La resolución efectiva depende del formato disponible y del decodificador. Los botones Encajar y Llenar usan el fotograma actual como vista previa. En ventanas pequeñas se sustituyen las miniaturas por iconos. Restablecer devuelve la calidad a Auto, centra el video, quita el zoom y oculta la letra. Ante un fallo de decodificación se intenta otro formato compatible. Las restricciones del proveedor se mantienen.

Radio se abre dentro de Nextbox con un globo político de Natural Earth (mapa de QGIS) y una vista satelital de día y noche de NASA GIBS. Al pulsar Ecuador, se amplía el mapa con etiquetas de Quito, Manta, Guayaquil y Cuenca. Usa la rueda para acercarte y arrastra para girar. De día y De noche muestran la hora de 32 capitales. Pulsa un país para ir a su ubicación y consultar sus emisoras. En Radios puedes buscar por nombre, género, país o provincia, guardar con + y ver Mis radios con el marcador. El volumen se comparte con Nextbox. Cerrar el mapa libera las texturas sin detener la señal. Las coordenadas y los enlaces dependen del directorio.

La pestaña Artista del panel derecho pide la ficha sin salir de la página actual. La cola tiene desplazamiento propio. En Ajustes las seis secciones se abren dentro del mismo panel. Para diagnosticar una demora, usa Ajustes → Almacenamiento → Copiar diagnóstico de audio. El informe incluye tiempos de preparación y de primera imagen sin enlaces ni títulos.


En Ajustes → Reproducción activa Recomendaciones infinitas para continuar pistas del catálogo con sugerencias de la radio de la canción. El modo Mismo artista le da prioridad. Funciona con conexión y sin repetición. En Radio puedes guardar emisoras MP3 HTTPS o buscar por código de país de dos letras. Para borrar una playlist, usa clic derecho y confirma. Las copias importadas se renombran automáticamente.

Abre **Ajustes → Nextbox Connect**, selecciona el adaptador y genera un código de 60 s. Confirma en la PC el nombre del teléfono. Con Android beta 33 selecciona **QR anterior**. Consulta el contrato y las pruebas en [NEXTBOX_CONNECT_V2.md](NEXTBOX_CONNECT_V2.md).

Las playlists permiten seleccionar pistas en bloque y compartir enlaces compatibles con Android desde el menú de tres puntos. El indicador de flecha señala las copias disponibles sin conexión. La disponibilidad depende del proveedor. La radio tiene zoom con rueda, giro en dos ejes y luz solar estimada.

## Interfaz y radio

Las portadas y los resultados aparecen con una transición breve. El brillo recorre las siluetas visibles mientras carga el contenido. Se detiene tras dos pasadas si falta una imagen. En **Ajustes → Apariencia → Menos movimiento** puedes desactivar estos efectos.

En **Biblioteca → Radio**, arrastra el globo y elige una emisora por su punto o por su nombre. El directorio de [Radio Browser](https://api.radio-browser.info/) muestra una selección mundial y accesos a Ecuador, México y Colombia. Nextbox admite emisoras MP3 con conexión HTTPS directa. El contenido, los anuncios de la emisora y la disponibilidad dependen de quien transmite. La reproducción en directo sustituye la canción actual. Detén la radio con el cuadrado de la barra inferior.

La importación de playlists trabaja en segundo plano. Pulsa el aviso superior para revisar coincidencias. El botón de orden está a la derecha del buscador de la lista.

## Probar la versión portable

El portable incluye el motor y las DLL. Al abrirlo, prepara una caché verificada en los datos locales del usuario y utiliza el mismo perfil que la versión instalada. No requiere instalación. Cada formato tiene su propio manifiesto Ed25519. Estas firmas de actualización no son certificados Authenticode y Windows puede indicar editor desconocido.

## Reproductor

Pulsa la portada de la barra inferior o **F11** para ampliar el reproductor. Pulsa **Esc** para volver a la biblioteca. En **Ajustes → Apariencia → Interfaz del reproductor** puedes cambiar de diseño sin interrumpir la pista. La aplicación conserva el diseño que ya tenías.

- **Carrusel** coloca la canción activa en el centro, con hasta cuatro portadas por lado según la cola y el espacio disponible. Las portadas laterales permiten cambiar de canción.
- **Hikiwi** centra la portada, la desplaza a la izquierda al mostrar letras y aprovecha la ventana completa para el video.
- **Escritorio** muestra el video de la canción de fondo cuando está disponible y el movimiento está activo. Haz doble clic en la hora para desbloquearla. Arrástrala, elige números clásicos, ligeros o digitales y escoge un color. Pulsa **Listo**, **Esc** o haz doble clic de nuevo para fijarla. **Restablecer** recupera la posición, el color y la tipografía iniciales.
- **Cristal** mantiene la portada o el video en el centro y presenta los controles y el panel de lectura en perspectiva. Puedes regular la profundidad del 0 al 100 % desde Apariencia. El temporizador, el sonido y Connect tienen paneles flotantes. Desde la pestaña de cola puedes cambiar el orden o retirar una pista. **Letra** y **A continuación** alternan entre la letra y la cola. **Aa** cambia el tamaño de la letra.

El fondo toma sus tonos de la carátula. Puedes detener el fondo, reducir el movimiento, ocultar la letra sobre el video y compactar la biblioteca. El temporizador pausa la música en la sesión actual. Pulsa un intervalo o escribe entre 1 y 1440 minutos y pulsa **Personalizado**. La X junto al contador lo cancela.

Arrastra un **MP4 H.264** o un archivo de letras **LRC, TXT, SRT o VTT** sobre el reproductor ampliado para asociarlo a la canción actual, incluso si es del catálogo en línea. Los archivos propios tienen prioridad. En una canción en línea, al abrir Video se consulta el catálogo para localizar el clip asociado y se intenta abrir un MP4 progresivo compatible con Media Foundation. Puede faltar el clip, estar restringido o tener una edición diferente a la pista de audio. Al abrir Letras o activar los subtítulos en Video, si faltan letras locales se consulta [LRCLIB](https://lrclib.net/docs) y después [lyrics.ovh](https://github.com/NTag/lyrics.ovh) con el título y el artista. La primera opción prioriza versiones sincronizadas. Estos servicios externos pueden no responder o carecer de la canción. Para pistas locales puedes dejar `Tema.mp3`, `Tema.jpg`, `Tema.lrc` y `Tema.mp4` juntos. Se admiten también carátulas integradas y `cover.jpg`. Windows necesita Media Foundation para el video. El audio sigue a cargo de la canción.

En **Portada y letras**, haz doble clic para desbloquear el texto, arrástralo y vuelve a hacer doble clic para fijarlo. La posición se guarda y se bloquea también al cambiar de tema. En Video los subtítulos se pueden arrastrar directamente. Para cambiar el tamaño o la sincronización por canción usa **⋯ → Ajustar letra**. Las etiquetas LRC con tiempos por palabra activan el karaoke. Las letras con tiempos por línea se desplazan por línea. Un clic en una línea sincronizada del LRC salta a ese momento. Haz doble clic sobre el video para encajar la imagen, llenar la pantalla, cambiar el zoom o restablecer el encuadre. Arrastra el video para desplazarlo.

## Minirreproductor y panel lateral

Con una canción seleccionada, **Ctrl + Mayús + M** convierte la ventana en un minirreproductor flotante. Arrástralo desde la portada o el título. El icono de subtítulos despliega la letra. Esc o la X recuperan la ventana principal. En Windows se solicitan botones de transporte para la miniatura de la barra de tareas.

En ventanas de al menos 1080 puntos, abre **En reproducción** desde la barra inferior. Pulsa el nombre del artista para consultar su ficha o usa las pestañas **Cola**, **Letra** y **Artista**. Pulsa la letra para ampliarla.

## Inicio y cola

El gato vuelve al inicio. Busca en la barra superior con **Ctrl + K** o **/**. Los puntos de la franja del vinilo alternan entre canciones destacadas. Las portadas se adaptan al ancho de la ventana. Los tres puntos de una canción permiten guardarla, ponerla a continuación, añadirla al final, consultar el artista o gestionar una descarga.

Pulsa **Cola** en la barra inferior, en el panel lateral o en el menú del reproductor ampliado. Arrastra el asa de una canción o usa las flechas. Pulsa una fila para escucharla y la X para quitar una pista de la cola. Esc vuelve a la vista anterior. El historial y la música local están en Ajustes. No se necesita perfil.

## Favoritas y playlists

El corazón guarda o quita una canción en **Favoritas**, identificada por el gato con ojos de corazón. Los corazones rosas representan canciones guardadas. El icono de lista con un signo más permite añadir la misma canción a varias playlists. Pulsa una lista marcada para quitarla de esa lista. Cada cambio se aplica al pulsar. **Listo** cierra el panel. También puedes elegir **Nueva playlist** y escribir el nombre para crearla directamente con la canción seleccionada.

El botón **+** de la barra lateral crea una playlist vacía. Pulsa el lápiz o la cabecera para cambiar el nombre, elegir una portada y un banner o quitar las imágenes personalizadas. Se aceptan JPG y PNG de hasta 12 MB, con límites de resolución y memoria. El recorte es central. Puedes arrastrar una imagen al área correspondiente del editor. Las copias se guardan en la carpeta local `playlists` junto a la biblioteca. Una playlist sin portada usa las primeras canciones.

En la barra lateral expandida puedes ordenar por nombre, creación o cantidad de canciones. Arrastra para personalizar el orden y usa el clic derecho para fijar una playlist. Dentro de cada playlist puedes ordenar por título, artista, álbum, duración o incorporación reciente. El orden personalizado se conserva hasta que arrastres una canción. El botón de menos la quita solo de esa playlist. Al eliminar una canción de Favoritas se conservan sus demás listas.

## Biblioteca y artistas

El gato entre las flechas abre Inicio. Usa **Ctrl + K** o **/** para buscar. En **Artistas** encontrarás los perfiles que sigues y sugerencias. Para consultar uno, pulsa el nombre del artista en el reproductor o haz clic derecho sobre una pista y elige **Ver artista**. Cada ficha muestra los datos que entregue el catálogo, como canciones populares, álbumes, biografía, suscriptores y oyentes mensuales. **Seguir** guarda el perfil en este equipo. No modifica cuentas externas.

El menú contextual permite colocar pistas al principio o al final de la cola. Para añadir música propia arrastra archivos o carpetas a la biblioteca. Se conservan las rutas originales. Se admiten MP3, FLAC, WAV, OGG Vorbis, MP4 y M4A compatibles, AAC y AIFF sin protección según los códecs disponibles en Symphonia.

Usa **Espacio** para reproducir o pausar y **Ctrl + izquierda o derecha** para cambiar de pista. **Ctrl + M** silencia el audio y **Ctrl + arriba o abajo** cambia el volumen de Nextbox. Los datos se guardan en `%LOCALAPPDATA%\Box-Hibi\Nextbox\data\library.json`.

## Escuchar en línea

Al abrir aparece **Inicio**, con recomendaciones públicas de YouTube Music para Ecuador. Escribe el nombre de una canción o artista y pulsa **Enter** o la lupa. Cambia el país de **Top** desde Ajustes. El selector afecta las listas nacionales que ofrezca el catálogo. No necesitas importar archivos para usar estas funciones.

Al pulsar una portada se prepara la cola en segundo plano y puedes seguir navegando. El extractor residente se adaptó de HikibiBox de Box-Hibi/Nextbox-PC. La lectura de red, la caché y la reproducción usan componentes propios de Nextbox en Rust. El audio de primer plano tiene prioridad. El modo Video comprueba el clip asociado, el tipo del elemento y coincidencias de título y artista. El motor intenta resolver una fuente H.264 de hasta 720p en automático o hasta el límite que elijas. Durante la reproducción también se puede preparar en memoria el enlace de la siguiente pista. Se descarta al cambiar la cola o si caduca. El lector nativo comprueba el primer bloque de audio y reutiliza la preparación de la siguiente pista cuando coincide. La prueba usa NewPipeExtractor para audio público y prefiere WebM/Opus. Si no obtiene un enlace en 3,5 segundos o la fuente no funciona, puede recurrir a yt-dlp. Al abrir la ventana se prepara el motor de audio sin consultar canciones. El video prueba NewPipe en un proceso independiente con límite de calidad y conserva yt-dlp como respaldo. Solo se guarda el enlace en memoria después de obtener el primer fotograma, por video y calidad. El motor de audio puede mantenerse preparado cinco minutos en reposo. Los procesos se cierran tras un periodo de inactividad. La caché en memoria guarda hasta 40 enlaces válidos durante un máximo de ocho minutos. Las descargas autorizadas siguen en M4A. El primer bloque solicitado es de 32 KiB. Hay reintentos limitados ante lecturas interrumpidas y un intento de reconexión para retomar la posición si se corta la reproducción. El inicio admite hasta tres intentos automáticos en total para la misma pista. La primera fuente puede venir de la precarga. Si falla, Nextbox descarta la referencia y solicita un enlace actualizado. No vuelve a abrir una URL rechazada durante esa secuencia. Si el servidor responde 416 al primer bloque, se prueba la lectura continua. La autorización requerida, los límites de solicitudes y las restricciones explícitas detienen la búsqueda. Cambiar de canción cancela los intentos pendientes. El registro local audio.log identifica cada intento sin escribir enlaces ni identificadores de música.

Usa contenido al que tengas acceso autorizado. El catálogo se consulta sin cuenta. Las búsquedas y los identificadores se envían al proveedor. Las carátulas provienen de sus servidores de imágenes. Las imágenes se conservan como JPEG en covers y portraits junto a la biblioteca. Las fotos de artistas se preparan en segundo plano cuando el catálogo proporciona su canal. Los datos biográficos proceden del catálogo de YouTube Music y pueden incluir extractos de Wikipedia, disponibles con [atribución y licencia CC BY-SA](https://es.wikipedia.org/wiki/Wikipedia:Derechos_de_autor). El programa no inserta publicidad ni abre páginas externas. La disponibilidad depende del proveedor. Se reutilizan hasta diez enlaces recientes durante tres minutos, solo en memoria. La caché de audio es opcional y se activa en Ajustes para contenido autorizado. Las fichas de las canciones en cola se guardan localmente para poder usarlas en favoritas, historial y playlists. La biblioteca de Android todavía no se sincroniza.

## Consumo

La interfaz se dibuja con la CPU sin OpenGL y adapta la frecuencia de dibujo a la vista. Windows puede usar la GPU para componer el escritorio. La aplicación interpola los colores del fondo a partir de una malla de baja resolución. Las miniaturas se preparan en segundo plano y el video solo se decodifica en su vista. El motor cambia de pista en un hilo independiente.

La meta es mantenerse por debajo de 300 MB de RAM, con 400 MB como límite deseado, y alrededor del 2–3 % de GPU o menos. Son objetivos que requieren medición en el equipo de uso.

Con una instancia abierta ejecuta `./medir.ps1 -Segundos 60` en PowerShell desde la carpeta extraída. Repite en reposo, con música y con la ventana minimizada. El script muestra media y máximo, y guarda un CSV temporal. RAM_MiB suma los conjuntos de trabajo de Nextbox y los subprocesos Python y Node detectados. Las páginas compartidas pueden contarse varias veces. 300 MB decimales equivalen a unos 286 MiB. GPU_porcentaje es el motor de GPU más ocupado entre esos procesos y queda vacío si Windows no ofrece contadores. El consumo depende del equipo, el controlador, la escala de pantalla y los archivos.

## Sonido, descargas y avisos

En **Ajustes → Sonido** activa el ecualizador de nueve bandas. Arrastra cada control o haz doble clic para devolverlo a cero. La gráfica refleja la energía por banda mientras está abierta. El fundido entre pistas es opcional, de 0 a 10 segundos. Se acorta en canciones breves o si la nueva pista tarda en estar lista. No se aplica al salto manual ni al repetir una canción.

Para guardar material propio o con permiso del proveedor usa **⋯ → Descargar / gestionar**. Puedes continuar en segundo plano, cancelar o eliminar la copia desde el mismo menú. Una descarga a la vez, máximo 200 MiB por canción y 2 GiB en total. La sección **Descargas** reúne las copias terminadas. Se comprueba el audio antes de guardar el M4A. Las pistas guardadas se reproducen desde disco incluso si ya estaban en la cola. No se importan automáticamente archivos de otros programas.

Las portadas y fotos permanecen guardadas sin caducidad. **Ajustes → Almacenamiento** muestra el tamaño y permite eliminar solo esas imágenes. Las que sigan visibles se conservarán en memoria mientras se usen. Las nuevas solicitudes volverán a crear archivos. El borde derecho de la biblioteca se puede arrastrar con el ratón. La destacada deja de girar tras un periodo sin interacción.

## Avisos de Nextbox

El responsable puede [editar avisos.json](https://github.com/Box-Hibi/Nextbox/edit/signed-windows/avisos.json) sin compilar. Añade primero el mensaje más reciente. El archivo solo admite texto, hasta 64 KiB y 20 avisos. Conserva los anteriores que deban seguir en la bandeja. Guarda una lista vacía para retirar todos.

```json
[{"asunto":"Novedades de Nextbox","mensaje":"Puedes reportar errores desde Ajustes → Discord."}]
```

La aplicación comprueba los avisos al iniciar y cada diez minutos mientras se usa. Al abrir la campana puede actualizar antes. GitHub puede conservar unos minutos la versión anterior. Se guarda la última lista localmente. El asunto y el mensaje identifican cada aviso, también se admite un campo id opcional. Los avisos son públicos y no ejecutan código ni instalan actualizaciones.

## Desarrollo

Para compilar el portable desde la raíz, prepara el motor con scripts/motor.ps1 y scripts/pipe.ps1, ejecuta python scripts/pack_portable.py y después cargo build --release --locked --features portable. El canal firmado usa portable.sig para el ejecutable individual, windows.sig para las instalaciones existentes y setup.sig para el instalador.

Para preparar el instalador de Windows, usa PowerShell 7 y un JDK Temurin 21. Ejecuta scripts/motor.ps1 y después scripts/pipe.ps1. El flujo de Windows construye y comprueba Nextbox-Setup.exe con Inno Setup 6.

Con Rust estable MSVC y las herramientas de compilación C++ de Visual Studio instaladas, ejecuta `cargo test --locked` y `cargo build --release --locked`. El ejecutable se crea en `target/release/nextbox.exe`. Con PowerShell 7 y curl.exe, ejecuta `./scripts/motor.ps1 -Destination target/release/motor` para empaquetar el adaptador. Las dependencias se comprueban con SHA-256 y el paso de verificación de arranque no accede a música remota. Las pruebas usan archivos temporales y un MP4 sintético con un segundo de color y silencio. Para comprobar los metadatos en vivo ejecuta `cargo test live_metadata -- --ignored --nocapture`. No necesitan altavoces.

El repositorio de Android se mantiene por separado en [NyxBox](https://github.com/Box-Hibi/NyxBox). Iconos de interfaz de [Phosphor](https://phosphoricons.com/) mediante egui-phosphor.

La distribución incluye la licencia de DM Sans en `OFL.txt`.

## Cambios en 0.11

Inicio alterna tres destacados cada 3,8 segundos. En Video activa la letra desde los tres puntos cada vez que entres. En una playlist, pulsa otra vez el criterio para invertir el orden.

El enlace junto a Playlists importa metadatos públicos visibles de YouTube Music, Spotify, Apple Music y Deezer. Límite de 100 elementos de la primera página. Revisa las coincidencias antes de guardar. La aplicación busca por título y artista y permite seleccionar las canciones. La plataforma puede restringir el acceso. Las descargas de audio requieren permiso y se procesan en serie.

Ajustes > Caché de audio permite guardar pistas autorizadas completadas de hasta 64 MiB en un espacio de 256 MiB. Al desactivarla se dejan de consultar los archivos guardados. Para borrarlos usa Almacenamiento. El registro local audio.log anota tiempos por etapa y errores sin guardar enlaces ni títulos. Copia las últimas 20 entradas desde Almacenamiento. Los tiempos corresponden a la resolución, primera lectura, preparación y envío al dispositivo. No miden cuándo se oye el altavoz.
