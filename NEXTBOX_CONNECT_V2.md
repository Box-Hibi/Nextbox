# Nextbox Connect 2.0 · contrato para Android y Windows

Implementación de referencia de Windows 0.21.0-rc.1. Esta rama solo genera un ZIP de pruebas. Android 2.1.0 beta 33 debe seguir usando el QR anterior hasta que implemente v2. No se modifica el proyecto Android.

## Inicio rápido

1. Cierra la otra instancia de Nextbox. Extrae el ZIP completo y ejecuta `Nextbox.exe` junto a `motor`. No reemplaces el ejecutable de la instalación oficial.
2. En Ajustes → Nextbox Connect elige la IPv4 del adaptador físico y activa la red. Abre **Vincular teléfono**. El QR y el PIN comparten la misma ventana de 60 segundos.
3. Android descubre la PC o permite escribir su IP, ejecuta el intercambio de abajo y espera la aprobación en Windows. Al terminar guarda la identidad y el token. Tras reiniciar usa `resume`.
4. Compara título, posición y volumen en ambos extremos. Cambia de pista desde la PC y desde Android. Cierra Android y comprueba que la PC sigue sonando. Prueba también la suspensión, un cambio de IP y la revocación individual.
5. La carpeta de datos de esta compilación es `Pruebas-Connect2` dentro de los datos locales de Nextbox. Al crearse toma una copia de la biblioteca y reutiliza la clave local existente si se puede descifrar. Las autorizaciones se conceden por separado. No copia el audio descargado ni importa los tokens antiguos. Las listas guardadas persisten en el perfil de pruebas.

## Transporte y descubrimiento

Windows es servidor. IPv4 privada, TCP 9473. DNS-SD de tipo `_nextbox._tcp.local.` con SRV y A. Nombre de instancia `Nextbox-` seguido de los 12 primeros caracteres de la identidad. TXT con `name` (equipo), `id` (huella SPKI), `version=2` y `path=/nextbox/v2`. Android puede usar NsdManager y normalizar el sufijo local. La dirección manual usa el mismo puerto. No consideres fiables los anuncios ni los nombres.

Todas las sesiones de reproducción usan `wss://<IPv4>:9473/nextbox/v2` con TLS 1.2 o 1.3 y HTTP/1.1 Upgrade. Ruta exacta, sin query, Origin, subprotocolo ni compresión. Solo JSON UTF-8 en marcos de texto. Usa un objeto por mensaje. El único paso previo a WSS es una conexión separada para el PAKE de alta inicial que autentica el certificado antes del primer TLS. No existe control por WS plano.

Dependencias de Windows fijadas en Cargo.lock

| Función | Implementación |
|---|---|
| PAKE | RustCrypto spake2 0.4.0, SPAKE2 balanceado, Ed25519Group, roles asimétricos A/B |
| Aleatoriedad, hashes y confirmación | ring 0.17.14, SystemRandom, SHA-256, HMAC-SHA256 |
| TLS | rustls 0.23.49 con ring, rcgen 0.13.2, clave P-256 PKCS#8 y certificado autofirmado con SAN IP |
| Red | mdns-sd 0.17.2, if-addrs 0.13.4, tungstenite 0.26.2 |
| Persistencia | DPAPI del usuario de Windows en connect.dat. La PC guarda SHA-256 de los bytes ASCII de cada token, el nombre y la clave privada. |

**Importante para la otra implementación**. Esta variante es SPAKE2 balanceado de la biblioteca indicada. SPAKE2+, el modo simétrico y otros grupos o formatos no son intercambiables. Para evitar diferencias de serialización se recomienda compilar el mismo crate Rust para Android y exponer el rol A por JNI. Cliente de referencia ejecutable en `src/connect/tests.rs`, prueba `pinned_wss_pair_resume_and_revoke`. Segunda prueba de confirmación y repetición en `src/connect/pairing.rs`.

## Alta de una cuenta de dispositivo

Convenciones de bytes

- B64 significa Base64 URL-safe sin relleno, sin saltos de línea. Los hashes son 64 caracteres hexadecimales en minúscula, sin separadores.
- `deviceId` es SHA-256 del DER SubjectPublicKeyInfo del certificado. En Android usa `cert.publicKey.encoded`. `sha256` es SHA-256 del certificado completo en DER, `cert.encoded`. Cambiar la IP puede cambiar esta última huella y el SAN, manteniendo deviceId.
- PIN decimal aleatorio de seis caracteres ASCII incluidos los ceros iniciales. Caduca a los 60 s y admite hasta cinco intentos de intercambio por ventana. Nunca se envía por red. No registres el PIN, token, secretos ni QR.
- QR alternativo, ejemplo esquemático

```json
{"format":"nextbox-connect-2","host":"192.168.1.20","port":9473,"deviceId":"<SPKI-hex>","sha256":"<DER-hex>","code":"004217"}
```

**1. Android inicia SPAKE2** con `Password::new(code.as_bytes())`, `Identity::new(b"Nextbox Android v2")` e `Identity::new(b"Nextbox Windows v2")` en ese orden. Llama a `Spake2::<Ed25519Group>::start_a` y conserva el estado solo para este intento. A es B64 del mensaje íntegro, 33 bytes que incluyen el byte de rol 0x41.

En un socket TCP nuevo al puerto 9473 envía el prefijo ASCII `NB2 `, un espacio incluido, el JSON compacto y un LF 0x0A. Máximo 1024 bytes en total, sin BOM. Solo se transmiten el nombre elegido y datos públicos del PAKE. El nombre es visible en la LAN durante este paso. Puede ser un alias de 1 a 96 bytes UTF-8, sin controles ni marcas de dirección.

```text
NB2 {"version":2,"type":"pake","deviceName":"Mi teléfono","A":"<B64>"}
```

**2. Windows contesta** con una línea JSON sin prefijo terminada en LF y cierra ese socket. Genera una instancia nueva con `start_b` usando las mismas identidades, en el mismo orden. B incluye el rol 0x42. `ticket` es B64 de 32 bytes aleatorios.

```json
{"version":2,"type":"pake","deviceId":"<SPKI-hex>","sha256":"<DER-hex>","ticket":"<ticket>","B":"<B64>","proof":"<B64>"}
```

Android calcula K con `estadoA.finish(B64decode(B))`. Usa los bytes devueltos directamente como clave HMAC. T es la siguiente concatenación literal UTF-8. Los campos entre llaves se sustituyen sin comillas, espacios adicionales ni LF. Conserva el nombre original byte a byte.

```text
T = NB2|{deviceId}|{sha256}|{ticket}|{B64(UTF8(deviceName))}|{A}|{B}
proofWindows = B64(HMAC-SHA256(K, UTF8("server|" + T)))
proofAndroid = B64(HMAC-SHA256(K, UTF8("client|" + T + "|" + challenge)))
```

Compara proofWindows en tiempo constante antes de conectar. Si falla, cancela. Si hay QR exige que coincidan ambas huellas del QR. Si la PC ya estaba guardada exige la misma identidad. Un cambio de identidad requiere intervención del usuario. Nunca adoptes automáticamente una clave obtenida por mDNS o del primer certificado recibido.

**3. Nueva conexión WSS**. Usa un verificador limitado a este destino. Valida el certificado autofirmado mediante la identidad autenticada, comprueba la firma, fechas, SAN de tipo IP para la dirección usada, la huella SPKI y, en el alta, también la huella DER recién confirmada. TLS debe comprobar la posesión de la clave privada. Mantén la verificación del nombre/IP. Nunca instales un TrustManager permisivo ni desactives la comprobación del host. No uses la CA pública del sistema como única validación de este certificado privado.

Windows envía primero un reto B64 de 32 bytes. Comprueba que deviceId es el autenticado y responde en menos de 5 s con el comprobante de Android correspondiente a este reto. Máximo 2048 bytes de JSON de autenticación.

```json
{"version":2,"type":"challenge","deviceId":"<SPKI-hex>","challenge":"<B64>"}
{"version":2,"type":"pair","ticket":"<ticket>","proof":"<proofAndroid>"}
```

El ticket se consume una sola vez antes de caducar el PIN. Windows muestra nombre e IP y espera autorización humana hasta 35 s. Espera al menos 40 s sin enviar comandos ni pings de aplicación. Solo tras aceptar y persistir se recibe

```json
{"version":2,"type":"ready","name":"PC","token":"<B64 de 32 bytes>"}
```

Guarda `deviceId`, nombre, última IP y token protegido por Android Keystore. Descarta K y el estado PAKE. No envíes el token fuera de WSS.

**4. Reconexión**. Redescubre por identidad o IP. Omite NB2. El certificado puede renovarse con otra IP. Valida SPKI guardada, autofirma, fechas y SAN actual antes de enviar nada. Espera challenge y verifica deviceId. Envía

```json
{"version":2,"type":"resume","token":"<token guardado>"}
{"version":2,"type":"ready","name":"PC"}
```

La segunda línea es la respuesta de Windows, sin token nuevo. Una conexión válida sustituye la sesión previa de ese teléfono. Al perder la red vuelve a intentar desde Android tras 1, 2, 4, 8 y hasta 30 s con variación aleatoria, y al recuperar Wi-Fi. Después de ready pide getPlaybackState. No reenvíes play automáticamente. Si la identidad cambió o el token fue revocado detén los intentos y pide nueva vinculación. Windows no detiene el audio al desconectar.

## Mensajes de control

`id` es una cadena única de 1 a 64 bytes UTF-8 por conexión. `payload` es siempre un objeto, incluso vacío. Envía comandos en serie y procesa eventos aunque esperes una respuesta. Windows conserva las 16 últimas respuestas por sesión para repeticiones del mismo id. No reutilices un id con otro significado ni repitas a ciegas mutaciones después de reconectar.

```json
{"version":2,"id":"req-001","type":"command","action":"play","payload":{"source":"youtube","trackId":"abcdefghijk","title":"Ejemplo","artist":"Artista","durationMs":185000}}
{"version":2,"id":"req-001","type":"response","ok":true,"payload":{"count":1}}
{"version":2,"id":"req-002","type":"response","ok":false,"error":{"code":"NOT_FOUND"}}
```

La respuesta confirma que la acción fue aceptada. El éxito del proveedor y el estado real del audio se reflejan en eventos. Una pista tiene source y trackId de tipo cadena. Para youtube usa el ID de 11 caracteres de YouTube, no una URL. Para local usa exclusivamente el identificador decimal de la biblioteca de esta PC. No se aceptan rutas del teléfono. title (hasta 720 bytes), artist (560 bytes) y durationMs (0 a 86400000) son opcionales, recomendados al enviar música nueva. La biblioteca redondea duraciones al segundo. El campo cover de salida contiene una URL de miniatura o null. Para la pista local actual, si Windows ya cargó su portada y el JPEG no supera 256 KiB, track.cover es un URI de datos con prefijo data:image/jpeg;base64, y Base64 estándar con relleno. Los índices, offsets e identificadores numéricos de playlist empiezan en cero. Refresca índices al editar o borrar listas.

| action | payload | payload de éxito |
|---|---|---|
| play | una pista, o `{}` para continuar | `{"count":1}` o `{}` |
| pause, resume, next, previous | `{}` | `{}` |
| seek | `{"positionMs":124000}` dentro de la duración | `{}` |
| setVolume | `{"volume":65}` entero 0 a 100, alias value | `{}` |
| setShuffle | `{"enabled":true}` | `{}` |
| setRepeat | `{"mode":"off"}` o one, all | `{}` |
| search | `{"query":"ejemplo"}` hasta 200 bytes | `{"tracks":[]}` hasta 40 coincidencias |
| getQueue, getLibrary | `{"offset":0,"limit":100}` | `{"tracks":[],"offset":0,"total":0,"name":null}` |
| addToQueue | una pista o un objeto con tracks | `{"count":1}` |
| removeFromQueue | `{"index":2}` | `{}` si se elimina. Eliminar la pista actual inicia la siguiente disponible |
| clearQueue | `{}` | `{}` detiene y vacía |
| getPlaylists | paginación | `{"playlists":[{"playlistId":0,"name":"Ruta","count":750}],"offset":0,"total":1}` |
| getPlaylist | playlistId y paginación | tracks, offset, total y name |
| playPlaylist | tracks e index inicial opcional | count |
| savePlaylist | name y tracks | playlistId, name y count. En caso de nombre repetido crea otro con sufijo |
| transferPlayback | una pista o tracks, index opcional y positionMs | count. Inicia reproducción en PC y solicita desplazamiento al abrir el audio |
| getPlaybackState | `{}` | mismo objeto que el evento playbackState |
| disconnect | `{}` | `{}` y cierre, conserva credencial |
| unlink | `{}` | `{}` y cierre, revoca credencial |

## Estado y eventos

Se entrega el estado inicial y se vuelve a emitir al cambiar. La posición avanza aproximadamente cada segundo en reproducción. Interpola localmente entre eventos y corrige al recibir el siguiente.

```json
{"version":2,"type":"event","event":"playbackState","payload":{"track":{"source":"youtube","trackId":"abcdefghijk","title":"Ejemplo","artist":"Artista","cover":"https://i.ytimg.com/vi/abcdefghijk/hqdefault.jpg","durationMs":185000},"playing":true,"loading":false,"playbackError":false,"positionMs":124000,"durationMs":185000,"volume":65,"repeat":"off","shuffle":false,"index":0,"queue":[{"source":"youtube","trackId":"abcdefghijk","title":"Ejemplo","artist":"Artista","cover":"https://i.ytimg.com/vi/abcdefghijk/hqdefault.jpg","durationMs":185000}],"queueCount":1}}
```

Sin pista, track e index pueden ser null. En radio track contiene source radio y title. queue contiene las primeras 100 filas incluidas las ya reproducidas. Para el resto usa getQueue. Responde automáticamente a Ping con Pong (Windows envía Ping cada 20 s y corta tras 65 s sin recibir nada). Hasta 6 conexiones simultáneas, 12 teléfonos guardados, 180 mensajes de texto por segundo y 2097152 bytes por mensaje autenticado. Evita enviar datos mientras se espera autorización.

## Playlists en ambas direcciones

Android → Windows. Envía directamente los metadatos ordenados. Usa la misma estructura con playPlaylist, addToQueue o savePlaylist. De 1 a 1000 pistas por operación dentro del límite de bytes, hasta 10000 en la cola al añadir. Se valida la lista antes de aplicarla, conservando orden y repeticiones. Los archivos locales de Android deben transferirse por separado y recibir un identificador local de Windows antes de incluirlos.

```json
{"version":2,"type":"command","id":"list-1","action":"savePlaylist","payload":{"name":"Ruta","tracks":[{"source":"youtube","trackId":"abcdefghijk","title":"Primera","artist":"Grupo"},{"source":"youtube","trackId":"12345678901","title":"Segunda","artist":"Grupo"}]}}
```

Windows → Android. Desde Ajustes → Nextbox Connect → Compartir playlist con el teléfono, Windows emite

```json
{"version":2,"type":"event","event":"playlistOffered","payload":{"playlistId":0,"name":"Ruta","count":750}}
{"version":2,"type":"command","id":"page-1","action":"getPlaylist","payload":{"playlistId":0,"offset":0,"limit":100}}
```

La segunda línea es la petición de Android tras aceptar. También se puede consultar getPlaylists directamente. Todas las consultas paginadas empiezan en offset 0 y usan limit de 1 a 100, por defecto 100. Avanza por la cantidad recibida hasta total. Si nombre, tamaño o índice cambiaron durante una edición, refresca la lista y reinicia. Esta versión no bloquea cambios concurrentes. No hay enlaces que codifiquen la playlist ni sincronización automática de bibliotecas.

## Archivos locales autorizados

Solo archivos de audio propios o con autorización. Windows requiere confirmación explícita por archivo en Ajustes y muestra dirección, teléfono, nombre, bytes y progreso. Tiempo de decisión 35 s, inactividad de transferencia 60 s. Un archivo por PC, de 1 a 536870912 bytes. Extensiones wav, mp3, m4a, flac, ogg, opus y aac. El tráfico se mantiene dentro de WSS. Cada paso es un comando con id diferente y espera su response antes del siguiente.

| action | payload | respuesta de éxito |
|---|---|---|
| fileOffer | `{"name":"prueba.wav","size":12345,"sha256":"<hex del archivo completo>"}` | `{"transferId":"...","name":"prueba.wav","size":12345,"chunkSize":49152}` |
| fileGet | `{"source":"local","trackId":"42"}` de esta PC | misma estructura tras aprobación. No se exportan fuentes remotas ni descargas del catálogo |
| fileChunk hacia PC | `{"transferId":"...","offset":0,"data":"<B64>"}` | `{"offset":12345}` siguiente byte esperado |
| fileChunk hacia Android | `{"transferId":"...","offset":0}` | `{"offset":12345,"data":"<B64>"}` |
| fileFinish | `{"transferId":"..."}` | `{"size":12345,"sha256":"<hex>"}` |
| fileCancel | `{"transferId":"..."}` | `{}` |

Los bloques contienen de 1 a 49152 bytes antes de B64. offset es el total confirmado de bytes binarios, inicialmente cero. Calcula progreso como offset/size. El emisor no escoge rutas. Windows escribe un nombre aleatorio en Recibidos dentro de los datos de prueba, verifica el SHA-256 completo, renombra el temporal y lo pasa al importador. Consulta getLibrary después de la importación. En Android calcula y compara el SHA-256 devuelto por fileFinish antes de publicar el archivo. Cancela eliminando el temporal ante error, cierre o discrepancia. No se reanudan archivos parciales tras desconexión. Una cancelación desde Windows puede responder CANCELLED al siguiente bloque.

## Errores y diagnóstico

En el intercambio inicial o durante la autenticación el error no tiene id, por ejemplo `{"version":2,"type":"error","code":"AUTH_FAILED"}`. Tras ready se usa el sobre response de error del ejemplo. Tramas inválidas, fallo TLS, tamaño excesivo o pérdida de red pueden provocar cierre sin JSON. Una denegación por política puede cerrar con 1008.

| Código | Significado y actuación |
|---|---|
| BAD_REQUEST, VERSION | Revisar sobre, etapa, versión, tipos y límites de los campos |
| CODE_EXPIRED, RATE_LIMIT | Renovar código si caducó o se agotaron los intentos. Reducir la frecuencia si ya conectado |
| IDENTITY, AUTH_FAILED | Fallo de clave local, prueba, ticket o credencial. Detener reconexión automática y comprobar la PC |
| DENIED, BUSY | Rechazo, espera agotada, límite de dispositivos o solicitud en curso |
| DISCONNECTED, TIMEOUT | Sesión cerrada o servidor ocupado. Consultar estado antes de repetir operaciones |
| UNKNOWN_ACTION, UNSUPPORTED_TRACK | Acción desconocida o fuente, ID o formato no admitidos |
| EMPTY_QUEUE, NOT_FOUND | Cola vacía o referencia obsoleta. Actualizar índices |
| LIMIT, OFFSET | Tamaño, paginación o posición de bloque incorrectos |
| STORAGE, INTEGRITY, CANCELLED | Fallo al guardar, hash distinto o transferencia cancelada. Descartar parcial |

Para v1 selecciona explícitamente **QR anterior**. Ese QR usa `nextbox-connect-1` con host, port, sha256 y token de un solo uso durante 90 s. El cliente existente usa WSS en `/nextbox/v1`, su huella DER y su modelo de mensajes original. Si cambió la IP en v1 genera otro QR. Las credenciales v1 y v2 son independientes. No se permite cambiar automáticamente de protocolo después de un error.

Elige el adaptador físico. La PC puede usar Ethernet y Android Wi-Fi en la misma LAN. Si falla mDNS usa la IP de Diagnóstico de red. Por defecto solo se recibe la subred privada seleccionada. Para otra subred privada enrutada habilita el ajuste explícito y verifica también las reglas del router y del firewall. La red de invitados o el aislamiento entre clientes pueden impedir el tráfico. No desactives TLS o el firewall.

En PowerShell, desde la carpeta extraída, `.\Connect-Diagnostico.ps1` solo consulta. Si eres administrador y reconoces la red, `.\Connect-Diagnostico.ps1 -PermitirRedPrivada -IP 192.168.1.20 -WhatIf` muestra los cambios propuestos. Quitar `-WhatIf` crea reglas limitadas al ejecutable, adaptador, subred local y perfil privado para TCP 9473 y UDP 5353. No cambia el perfil de red. Usa tu IP real.

## Pruebas de interoperabilidad pendientes en equipos reales

- PIN con cero inicial, PIN incorrecto, QR caducado, rechazo y reintento. Suplantación de anuncio con SPKI distinta debe abortar antes del token.
- Android v2 por DNS-SD e IP, reanudación tras dormir y DHCP, segundo teléfono y revocación de solo uno. Comparar con Android beta 33 en v1.
- Lista de 780 pistas, consulta de 8 páginas, transferencia de posición, pausa y control con Windows minimizado. Transferencia aprobada, rechazada, cancelada y con hash incorrecto.
- Para la sesión de Windows usa Win+A y un widget que lea SMTC. Verifica portada, nombre, avance, pausa y siguiente. Para video prueba un MP4 propio y una fuente autorizada, y adelanta mientras se carga. El reproductor permite seleccionar un enlace o ID de YouTube si no se encontró coincidencia.
