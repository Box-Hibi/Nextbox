# Nextbox Connect y distribución de Windows 0.16.0

## Primer uso

1. Instala Nextbox-Setup.exe con la aplicación cerrada. Para el modo portable extrae el ZIP completo en una carpeta propia.
2. Abre **Ajustes → Nextbox Connect**. Si hay varias interfaces, elige la IPv4 privada que comparte red con el móvil y activa el servicio.
3. En el aviso de Windows permite únicamente redes privadas. Si Windows ya lo bloqueó, en Firewall avanzado limita la regla de entrada de Nextbox.exe a TCP 9473, perfil privado y subred local. Evita abrir el puerto en el router. La aplicación no modifica el firewall ni pide permisos de administrador.
4. Pulsa **Vincular teléfono** y escanea el QR en Android. Comprueba la dirección del móvil en la PC antes de aprobar. La red de invitados, el aislamiento Wi-Fi y las VLAN pueden impedir el acceso incluso con un mismo router.
5. La PC sigue reproduciendo por su cuenta. Desconectar cierra la sesión, desvincular revoca el permiso. Android puede intentar reconectar. Si cambia la dirección IP, desactiva y vuelve a activar en la interfaz correcta y vincula otra vez.

## Contrato

Referencia [Android beta · base de protocolo](https://github.com/Box-Hibi/NyxBox/tree/6875249ea0d57ed0c565a33a199318a16979f943) en nextbox-beta. Se revisaron NEXTBOX-CONNECT.md, ConnectClient.java, MainActivity.java, connect.js, social.js, ShareLinks.java y SharePayload.java. Android conserva su protocolo.

El servidor escucha solo en una dirección privada IPv4 y comprueba la máscara de la interfaz. Usa `wss://IP:9473/nextbox/v1` y rechaza solicitudes con Origin. El QR es JSON con format nextbox-connect-1, host, port, sha256 del DER y token. El certificado incluye la IP como SAN. La clave TLS y el registro de dispositivos se guardan con DPAPI por usuario de Windows, separados de library.json. No se publican tokens en registros. Cada secreto contiene 32 bytes aleatorios en base64url sin relleno. El QR caduca en 90 segundos y se consume al solicitar pair. Tras la aprobación local de hasta 35 segundos, ready incluye el nombre de equipo y una credencial distinta. Solo se conserva su huella. resume autoriza una sesión por credencial. unlink la revoca. El cierre por acceso denegado usa 1008. Hay un máximo de 6 conexiones simultáneas y 12 vínculos.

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
- src/view/radio.rs adapta el diseño Orbe. assets/orbe0.jpg y assets/orbe1.jpg son mosaicos Web Mercator de [NASA GIBS](https://nasa-gibs.github.io/gibs-api-docs/) derivados de BlueMarble_ShadedRelief_Bathymetry y VIIRS_Black_Marble (2016), nivel 3. La posición solar es aproximada. Las luces nocturnas son históricas.
- assets/services.txt contiene iconos rasterizados y recoloreados de Simple Icons v14 y Deezer de Font Awesome Free 6.7.2 © 2024 Fonticons, Inc. bajo [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Las marcas pertenecen a sus titulares.

## Cambios de la beta 0.14

[Corrección de Android](https://github.com/Box-Hibi/NyxBox/tree/fix/NextQR) desde 9ee013be5c9bf8d8d4a3b3f56f3b470a8af615cf. Solo se modifican ConnectClient.java y los mensajes de connect.js. Los errores de TLS genéricos se distinguen de una huella distinta, dirección incorrecta o fecha no válida. Si falla la negociación antes de abrir el socket, Android puede reintentar una vez con TLS 1.2 manteniendo la comprobación del certificado y de la IP. No se repite el envío del token en esa ruta. No hay cambios en el formato del QR.

La aprobación local pasa a 35 segundos con espera de Android de 55 segundos. Con el cliente anterior, aprueba en los primeros 15 segundos. Si se cambia de IP se necesita un QR nuevo. La firma del instalador y el certificado local de Connect son independientes. No compartas capturas con el QR visible.

## Pruebas de la beta 0.15.0

- Se mantuvo el protocolo de Connect y se reorganizó su sección dentro de Ajustes. No se modificó Android para esta entrega.
- Rust en Linux, 80 pruebas aprobadas y dos de integración ejecutadas por separado. La primera consulta en vivo al catálogo no encontró pistas. El segundo intento completó inicio, artista, álbum, búsqueda, Top Ecuador y radio relacionada.
- Conexión local mediante cliente Java en JVM y servidor Rust. Se comprobó el QR, la validación del certificado, reproducción de un archivo silencioso, pausa, salto, volumen, cola, envío de playlist, cambio de pista, continuidad de reproducción, reconexión y denegación tras revocación. Faltan pruebas físicas de Android, pantalla bloqueada, Ethernet y Wi-Fi.
- Orbe en Inicio → Radio. Se verificó la representación del globo y los clics en las pestañas, búsqueda, selector, añadir y Mis radios con un entorno de prueba local. La muestra mundial del directorio tenía 7.343 señales MP3 HTTPS distintas y 32 con código EC. La consulta de Ecuador sin exigir coordenadas devolvió 156. Son metadatos variables. Se probó el decodificador de radio con un archivo silencioso. Quedan sin verificar la disponibilidad de cada emisión, los videoclips remotos y los tiempos reales con cada proveedor.
- La firma Ed25519 de windows.sig autentica la actualización. setup.sig contiene el manifiesto firmado del instalador. El EXE carece de certificado Authenticode.
- [Windows x64, ejecución 21](https://github.com/Box-Hibi/Nextbox/actions/runs/52572716862). Pasaron 82 pruebas y se omitieron dos de integración. Se comprobó la decodificación de MP4 de prueba, el arranque de la ventana, la instalación silenciosa, el acceso directo y la desinstalación. El proceso de la ventana registró 82,3 MiB al inicio, un pico de 91,6 MiB en el arranque y 10,48 % de CPU media en reposo en el entorno virtual. Sin medición de GPU. Las cifras no cubren reproducción prolongada ni el globo en movimiento.

## Revisión local 0.16.0

El servicio de PC conserva la clave de la instalación y hasta ocho certificados de direcciones anteriores en el almacén protegido. Al volver a una de esas IP restaura el certificado exacto. Una dirección nueva exige elegir la interfaz y escanear un QR nuevo. Renovar anula el anterior. El panel enseña los primeros 12 caracteres de la huella para comparar. La comprobación del cliente utiliza los 64 caracteres de SHA-256.

Los cambios locales de Android preparados sobre fix/NextQR se limitan a ConnectClient.java y connect.js. Se cancela el reintento anterior al abrir el escáner, se descartan eventos de sesiones anteriores y se indica la huella esperada si hay un fallo. El aviso de identidad por sí solo en una beta antigua no determina la causa de un fallo TLS. Si las huellas difieren, detén la vinculación y comprueba el equipo antes de escanear un nuevo código.

Se ejecutaron 82 pruebas de Rust con éxito. De las dos opcionales, se corrió android_peer por separado con el cliente JVM mencionado arriba. Pasaron el rechazo de una huella errónea, el emparejamiento, búsqueda local, reproducción, pausa, salto, volumen bidireccional, avance, retroceso, aleatorio, repetición, envío y guardado de una lista de 99 entradas, reconexión con avance conservado y rechazo de credenciales revocadas y QR usado. La consulta de metadatos en vivo quedó fuera del ensayo. El destino Windows pasó cargo check. Quedan por validar el instalador, un Android físico, controles bloqueados, firewall, cambios de red y reproducción externa en Windows.

## Publicación de la beta 0.16.0

- [Windows x64, ejecución 22](https://github.com/Box-Hibi/Nextbox/actions/runs/52827075383). Pasaron 89 pruebas y se omitieron 2. Se comprobaron la instalación, el acceso directo y la desinstalación. La ventana registró 81.8 MiB al inicio y 89.4 MiB de pico en el arranque. La CPU media en reposo fue del 13.88 %. El entorno virtual no mide la GPU ni representa una sesión prolongada.
- Se probaron los controles de Cristal y la edición del reloj de Escritorio a 850 × 545 y 1440 × 860. El ensayo local adicional de Connect con el cliente JVM y archivos de silencio pasó. Quedan pendientes las pruebas en un Android físico y en redes reales.
- Los manifiestos Ed25519 de la actualización y el instalador son windows.sig y setup.sig. El instalador no tiene certificado Authenticode.

## Publicación de la beta 0.17.0

- [Windows x64, ejecución 23](https://github.com/Box-Hibi/Nextbox/actions/runs/52834229675). Pasaron 92 pruebas, se omitieron 2 y se verificaron instalación, acceso directo y desinstalación. La ventana registró 78,9 MiB al inicio y un pico de 86,9 MiB durante el arranque. La CPU media en reposo fue del 15,37 % en esta máquina virtual. Falta medir la GPU y una sesión prolongada en una PC física.
- Windows abrió y avanzó un MP4 de prueba servido por la ruta local de video. Se verificó el manejo de un 403 simulado con un enlace renovado. Estas pruebas no confirman la disponibilidad del catálogo externo.
- El ensayo adicional de Connect con cliente JVM, QR y pistas locales de silencio pasó tras incluir las tres pistas de prueba en la carpeta de descargas. Se comprobaron control, reconexión, cola, revocación y rechazo de QR reutilizado. Quedan pendientes los ensayos con teléfono físico y red real.
- Se verificaron los dos manifiestos con la clave pública y las funciones de validación de la versión 0.16.0. El instalador no tiene certificado Authenticode.
