# Nextbox Connect y distribución de Windows 0.13.0

## Primer uso

1. Extrae el ZIP completo en una carpeta propia donde tu usuario tenga permiso para escribir. Conserva la carpeta motor.
2. Abre **Ajustes → Nextbox Connect**. Si hay varias interfaces, elige la IPv4 privada que comparte red con el móvil y activa el servicio.
3. En el aviso de Windows permite únicamente redes privadas. Si Windows ya lo bloqueó, en Firewall avanzado limita la regla de entrada de Nextbox.exe a TCP 9473, perfil privado y subred local. Evita abrir el puerto en el router. La aplicación no modifica el firewall ni pide permisos de administrador.
4. Pulsa **Vincular teléfono** y escanea el QR en Android. Comprueba la dirección del móvil en la PC antes de aprobar. La red de invitados, el aislamiento Wi-Fi y las VLAN pueden impedir el acceso incluso con un mismo router.
5. La PC sigue reproduciendo por su cuenta. Desconectar cierra la sesión, desvincular revoca el permiso. Android puede intentar reconectar. Si cambia la dirección IP, desactiva y vuelve a activar en la interfaz correcta y vincula otra vez.

## Contrato

Referencia [Android 2.1.0-beta.28](https://github.com/Box-Hibi/NyxBox/tree/6875249ea0d57ed0c565a33a199318a16979f943) en nextbox-beta. Se revisaron NEXTBOX-CONNECT.md, ConnectClient.java, MainActivity.java, connect.js, social.js, ShareLinks.java y SharePayload.java. Android conserva su protocolo.

El servidor escucha solo en una dirección privada IPv4 y comprueba la máscara de la interfaz. Usa `wss://IP:9473/nextbox/v1` y rechaza solicitudes con Origin. El QR es JSON con format nextbox-connect-1, host, port, sha256 del DER y token. El certificado incluye la IP como SAN. La clave TLS y el registro de dispositivos se guardan con DPAPI por usuario de Windows, separados de library.json. No se publican tokens en registros. Cada secreto contiene 32 bytes aleatorios en base64url sin relleno. El QR caduca en 90 segundos y se consume al solicitar pair. Tras la aprobación local de hasta 15 segundos, ready incluye el nombre de equipo y una credencial distinta. Solo se conserva su huella. resume autoriza una sesión por credencial. unlink la revoca. El cierre por acceso denegado usa 1008. Hay un máximo de 6 conexiones simultáneas y 12 vínculos.

| Mensaje | Datos y respuesta |
| --- | --- |
| state | title, artist, cover, playing, positionMs, durationMs, volume, shuffle, repeat y hasta 100 pistas siguientes. Se actualiza al cambiar y aproximadamente cada segundo durante la reproducción |
| play, pause, previous, next | Controlan el motor de PC independientemente de la sesión |
| volume, seek | value de 0 a 100 y positionMs en milisegundos |
| shuffle, repeat | enabled booleano. Repetición de cola |
| search, playResult | query y key. Se consulta la biblioteca y la vista actual, con búsqueda del catálogo en segundo plano si faltan coincidencias. results incluye hasta 40 resultados y claves válidas para la última búsqueda de la sesión |
| playList, enqueue, saveList | data con format nyx-playlist-1, name y tracks. Orden y duplicados conservados. Guardar crea una copia con nombre independiente |

Los comandos llevan id numérico creciente, según connect.js. Una respuesta ack confirma la aceptación de la orden por la PC. El estado posterior indica si el motor consiguió reproducir. Se devuelve error para parámetros incompatibles. Se conservan las últimas 16 respuestas y se impide volver a ejecutar identificadores anteriores. Se limita cada mensaje de entrada a 520000 bytes y de salida a 128000 bytes. Las listas admiten 1000 canciones y 500000 bytes. Se comprueban las URL públicas, sin abrir las recibidas. SoundCloud y Bandcamp se intentan identificar por título y artista en el catálogo propio. Si falta una coincidencia o se excede el plazo se rechaza la operación completa. No se sincronizan cuentas, historial ni biblioteca. Android v1 no incluye órdenes de reordenación o eliminación individual a distancia.

## Pruebas de integración

Se usó un cliente JVM basado en ConnectClient.java, OkHttp 4.12, sustitutos para las API de Activity, preferencias y escáner, y una excepción de loopback solo en el banco de pruebas. El QR se leyó de una imagen con ZXing. Se ejecutó el servidor Rust de la aplicación con una pista WAV de silencio, Rodio y un mezclador de prueba sin altavoces. El ensayo de integración opcional está en src/connect/tests.rs y necesita el cliente externo. No equivale a ejecutar el APK.

| Caso | Resultado |
| --- | --- |
| QR, WSS, pin y autorización | Correcto en loopback. La caducidad se verificó por separado |
| Búsqueda local, playResult, pausa, reanudación, volumen, seek | Correcto. Se observó avance tras desplazar a 6 segundos |
| Cambios de PC hacia el cliente | Correcto. Volumen de 37 a 48 |
| Enqueue y saveList | Correcto. 99 entradas con duplicados. Reenviar el mismo id no duplicó la cola |
| Cerrar cliente y volver | Correcto. La PC continuó y se recuperó el estado mediante resume |
| QR repetido y permiso revocado | Ambos rechazados |
| Activar repetición y aleatorio | Se verificó la recepción de ack. No se midió la distribución del orden |
| APK, bloqueo de pantalla, pérdida real de Wi-Fi, Wi-Fi con Ethernet | Pendientes en equipos físicos. MainActivity.onStop llama pc.stop y onResume intenta reanudar. El cliente actual controla la PC desde la Activity |
| Catálogo y videoclips comerciales | Sin ensayo de reproducción externa. Las pruebas usan archivos de silencio, metadatos y URLs ficticias |
| Actualización sobre instalación anterior | Verificación de firma, tamaño, alteraciones y versiones probada. Pendiente actualización completa entre dos versiones firmadas en Windows |

La suite local pasó 75 pruebas con dos ensayos opcionales omitidos. El ensayo JVM se ejecutó por separado. El flujo de Windows comprueba también la lectura del MP4 local con Media Foundation. No integrar en main antes de la validación en equipos reales.

## Actualizaciones privadas

En **Ajustes → Actualizar** introduce un token de GitHub limitado a Box-Hibi/Nextbox con lectura de Contents. No uses una clave de firma, un token con permisos de escritura ni credenciales de Android. Puedes quitar el acceso cuando quieras. La PC revisa al arrancar y mientras la app está activa cada cuatro horas. La campana permite iniciar la descarga y el reinicio tras confirmación.

El canal de publicación es la rama **signed-windows** y el archivo **windows.sig**. La primera línea contiene la firma Ed25519 en base64 y la segunda el JSON exacto UTF-8 sin salto final con version, asset numérico de GitHub Releases, bytes y sha256 hexadecimal del ZIP. La clave pública de assets/actualizaciones.pub no tiene fecha de caducidad. Ante pérdida de la clave privada o una rotación sin puente de confianza habrá que distribuir una nueva base manualmente. Mantén la clave cifrada y su contraseña en lugares separados y fuera del repositorio.

Para publicar una nueva versión, aumenta el número de versión, comprueba las pruebas y el SHA256 del ZIP de la release privada y ejecuta scripts/sign.py con sus metadatos. Publica únicamente el archivo windows.sig en la rama del canal. Un ZIP nuevo sin manifiesto firmado no activa la actualización. La firma verifica el paquete completo y no identifica al editor del EXE ante SmartScreen. El instalador verifica el ZIP antes de sustituir los archivos, conserva una copia durante el cambio e intenta revertir si falla el arranque.

## Archivos principales

- src/connect, src/vault.rs, src/main.rs, src/engine.rs y src/desktop.rs gestionan red, secretos, controles y ciclo de vida.
- src/updates.rs, scripts/install.ps1, scripts/sign.py, assets/actualizaciones.pub y .github/workflows/windows.yml gestionan publicación e instalación.
- src/catalog.rs, src/gallery.rs, src/video.rs y src/media.rs gestionan búsqueda y asociación del clip.
- src/view.rs, src/view/explore.rs, src/view/notices.rs, src/motion.rs, src/imports.rs y src/downloads.rs gestionan acciones, portadas, enlaces y selección múltiple.
- src/view/radio.rs y assets/land.txt incluyen las costas de [Natural Earth 1:110m](https://www.naturalearthdata.com/downloads/110m-physical-vectors/110m-land/) con iluminación solar aproximada según UTC.
- assets/services.txt contiene iconos rasterizados y recoloreados de Simple Icons v14 y Deezer de Font Awesome Free 6.7.2 © 2024 Fonticons, Inc. bajo [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Las marcas pertenecen a sus titulares.

## Resultado de la beta privada 0.13.0 · compilación 18.1

El [trabajo de Windows x64](https://github.com/Box-Hibi/Nextbox/actions/runs/52456246820) compiló el [código de la beta](https://github.com/Box-Hibi/Nextbox/commit/af2fe9a65362ee9e67e63f8e16d20fbfde4e59fd). Se mantuvo main en 0.12.0 a la espera de la prueba física.

- Windows completó 77 pruebas con éxito, 2 omitidas. Se repitió una prueba con 10 000 entradas. Se verificaron el arranque de la ventana y la lectura de fotogramas de un MP4 local de prueba con desplazamientos adelante y atrás.
- En la máquina virtual, Nextbox mostró 84,4 MiB de RAM inicial y 92,9 MiB de pico al medir el arranque. La CPU media en reposo fue 8,85 %. El controlador no entregó datos de GPU. Estas cifras corresponden al proceso de la ventana, sin evaluar el coste de los procesos auxiliares durante la reproducción.
- En un ensayo adicional con el mismo cliente JVM se enviaron 99 entradas de prueba con 3 identificadores repetidos, respaldados por archivos locales M4A de silencio. Se probó playList, next y previous, con el cambio de título y estado de reproducción de la PC. Se verificaron las 99 entradas de saveList en una biblioteca aislada en disco. SharePayload.java de Android pudo descomprimir un enlace compartido por la PC con un título acentuado y pistas repetidas.
- El [ZIP de la beta](https://github.com/Box-Hibi/Nextbox/releases/tag/windows-0.13.0-18.1) tiene 58 195 344 bytes. Se cotejaron el tamaño y el SHA-256 calculado en el runner con los del archivo publicado en GitHub. OpenSSL y la función verify de src/updates.rs verificaron la firma de [windows.sig](windows.sig) con la clave pública de la aplicación.
- Antes de integrar en main quedan por probar los casos físicos de la tabla anterior, la disponibilidad de clips en línea y una actualización completa entre dos versiones firmadas en Windows.
