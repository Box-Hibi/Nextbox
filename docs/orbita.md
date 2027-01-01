# Órbita para Nextbox PC

Esta rama contiene una vista para Windows en Rust y egui. Usa el catálogo, la cola, la caché y el motor de audio de Nextbox.

## Probarla

En la ejecución correcta más reciente de [Interfaz Rust · Windows](https://github.com/Box-Hibi/Nextbox/actions/workflows/interfaz-rust.yml?query=branch%3Ainterfaz-rust), descarga **Nextbox-Orbita-Windows-x64**. Extrae el ZIP en una carpeta de prueba y abre `Nextbox-Portable.exe`. No reemplaces el ejecutable de tu instalación estable.

La compilación de prueba guarda el índice y las preferencias en `Pruebas-Orbita`. La primera vez intenta copiar el índice de la instalación estable. Las rutas siguen apuntando a los mismos archivos de música. Las actualizaciones automáticas están desactivadas en las compilaciones de prueba.

## Recorrido

- **Inicio** ofrece accesos a canciones, importación y mezclas. Cada mezcla abre una radio basada en una canción del historial, las favoritas o las recomendaciones. La selección evita repetir artistas.
- **Buscar** muestra un artista junto a los primeros resultados cuando hay espacio. Pulsa la ficha para ver las canciones, seguir al artista o abrir su mezcla.
- **F11** o un clic en la carátula del reproductor inferior abre la vista ampliada mientras suena una pista. **Esc** vuelve a la biblioteca.
- **Portada y Vinilo** se alternan también al pulsar la imagen. Con letras sincronizadas, pulsa una línea para saltar a su instante. El resaltado por palabra requiere tiempos por palabra. En las letras sin tiempos, usa la rueda.
- **− y +** ajustan la letra en pasos de 100 ms por pista. Pulsa la cifra para volver a cero.
- **Cine** ofrece catorce composiciones con las flechas inferiores. Tras tres segundos sin interacción durante la reproducción se ocultan los controles. Mueve el ratón para recuperarlos.
- **Ajustes → Apariencia** permite regresar a la interfaz Nextbox o conservar Órbita y usar un reproductor clásico.

## Verificación

El flujo de la rama ejecuta las pruebas en Windows, comprueba el empaquetado del motor y genera un ejecutable portátil. No publica una versión oficial. El archivo **Orbita-capturas** contiene vistas de 850 × 545 y 1240 × 752 dibujadas por el renderizador de Nextbox con metadatos, ilustraciones y letras de ejemplo. Los números 00, 01 y 02 corresponden a Inicio, Portada y Vinilo. Del 03 al 16 se muestra Cine. El 17 corresponde al artista, el 18 a la búsqueda y el 19 a Cine sin controles.
