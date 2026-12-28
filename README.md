# Nextbox para Windows

Versión 0.1.0 para Windows 10 y 11 de 64 bits. Reproductor local escrito en Rust con egui y Rodio. Usa el icono del gato y el tema oscuro con acento lila de Nextbox para Android.

## Probar la versión portable

En [Releases](https://github.com/Box-Hibi/Nextbox/releases) descarga **Nextbox-Windows-x64.zip** de la última prueba privada. Extrae el ZIP y abre **Nextbox.exe**. Esta compilación privada carece de firma digital.

Arrastra canciones o carpetas a la ventana o usa **Añadir música**. La biblioteca conserva las rutas de los originales. Si mueves una canción, vuelve a importarla desde la nueva ubicación. Se admiten MP3, FLAC, WAV, OGG Vorbis, M4A compatible, AAC y AIFF sin protección. Los códecs concretos dependen de Symphonia.

- Selecciona una pista para reproducir desde esa posición en la vista actual. **Mezclar** genera otro orden. **A continuación** muestra la cola completa.
- El corazón guarda favoritas. El icono de lista junto a cada pista permite crear playlists y añadir o quitar canciones.
- Usa **Espacio** para reproducir o pausar y **Ctrl + flecha izquierda o derecha** para cambiar de pista.
- **Modo juego** recuerda un volumen independiente que empieza en el 25 %. El control de volumen afecta solo a Nextbox.
- Las carátulas se leen de imágenes JPEG y PNG integradas en el archivo activo. Las imágenes demasiado grandes se omiten.

Los datos se guardan localmente en `%LOCALAPPDATA%\Box-Hibi\Nextbox\data\library.json`. No se copian los audios. Esta entrega aún no incluye el catálogo de internet, radio Hibi, sincronización ni enlaces entre Android y Windows.

## Consumo

La ventana dibuja directamente en memoria con la CPU y responde a eventos. Funciona sin OpenGL. Windows puede usar la GPU para componer el escritorio. Durante la reproducción solicita una actualización del progreso por segundo mientras está visible. El motor cambia de pista en un hilo independiente. Se dibujan solo las filas visibles y la importación usa lotes limitados.

La meta es mantenerse por debajo de 300 MB de RAM, con 400 MB como límite deseado, y alrededor del 2–3 % de GPU o menos. Son objetivos que requieren medición en el equipo de uso.

Con una instancia abierta ejecuta `./medir.ps1 -Segundos 60` en PowerShell desde la carpeta extraída. Repite en reposo, con música y con la ventana minimizada. El script muestra media y máximo, y guarda un CSV temporal. RAM_MiB es el conjunto de trabajo del proceso. 300 MB decimales equivalen a unos 286 MiB. GPU_porcentaje es el motor de GPU más ocupado del proceso y queda vacío si Windows no ofrece contadores. El consumo depende del equipo, el controlador, la escala de pantalla y los archivos.

## Desarrollo

Con Rust estable MSVC y las herramientas de compilación C++ de Visual Studio instaladas, ejecuta `cargo test --locked` y `cargo build --release --locked`. El ejecutable se crea en `target/release/nextbox.exe`. Las pruebas usan silencio generado en memoria y archivos temporales. No necesitan altavoces.

El repositorio de Android se mantiene por separado en [NyxBox](https://github.com/Box-Hibi/NyxBox). Iconos de interfaz de [Phosphor](https://phosphoricons.com/) mediante egui-phosphor.
