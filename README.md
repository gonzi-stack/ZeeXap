# zeexap

Panel de control para desarrollo local escrito en Rust. Reemplaza el panel clasico de XAMPP con una interfaz nativa, supervision real de procesos, reasignacion automatica de puertos, respaldos programados y reparacion de bases de datos.

Version actual: 0.2.1 (Windows; la base es multiplataforma y compila para Linux).

## Capturas

**Panel**: cada servicio con su estado, su puerto y sus propios botones.

![Panel](docs/screenshots/panel.png)

**Consola**: la salida de los servicios en vivo, con niveles y colores.

![Consola](docs/screenshots/consola.png)

**Editor SQL**: consulta, estructura de tablas para insertar con un clic y resultados.

![Editor SQL](docs/screenshots/editor-sql.png)

**Autocompletado**: palabras clave, tablas y columnas; Tab completa.

![Autocompletado](docs/screenshots/autocompletado.png)

**Respaldos**: creacion manual o automatica, retencion y restauracion.

![Respaldos](docs/screenshots/respaldos.png)

**Despliegue**: elige el servidor, mira que hay y compara archivos antes de subir.

![Despliegue](docs/screenshots/despliegue.png)

**Agentes de IA (MCP)**: se activa en Ajustes con un token y una URL.

![Ajustes](docs/screenshots/ajustes.png)

## Caracteristicas

- Arranque y parada de Apache, MariaDB/MySQL y PHP desde una sola ventana.
- MariaDB se configura a partir del `my.ini` que ya trae la pila: se respeta su `datadir`, su tamano de redo log y el resto de ajustes de InnoDB, y solo se sobrescriben puerto, temporales y registros. Asi zeexap usa la misma base de datos que XAMPP en lugar de una carpeta distinta.
- PhpMyAdmin, Apache y PHP se cargan igual: PHP como modulo de Apache cuando la pila lo incluye (php8apache2_4.dll), y si no existe cae a FastCGI con php-cgi.
- Deteccion de puertos ocupados: si el puerto preferido esta en uso, zeexap busca el siguiente libre y lo muestra en pantalla.
- Boton phpMyAdmin que abre `http://127.0.0.1:{puerto}/phpmyadmin/` y opcion de descargar la ultima version oficial si no esta instalado.
- Respaldos automaticos cada X minutos, con politica de retencion, creacion manual y restauracion de cualquier copia anterior.
- Editor SQL integrado: se escribe con autocompletado de palabras clave, tablas y columnas (Tab acepta), la tarjeta crece con la consulta y se pliega al ejecutar para dejar ver los resultados; incluye estructura para insertar con un clic, grilla con desplazamiento, historial y exportacion a CSV.
- Despliegue a un servidor propio: con OpenSSH y tu llave sube la carpeta htdocs, empaqueta las bases marcadas, levanta Docker o Podman con compose, crea las bases e importa las tablas, con un respaldo previo en el servidor y modo simulacion.
- Deteccion de servidores guardados: lee las sesiones de MobaXterm del equipo, resuelve la ruta real de cada llave privada y completa el perfil solo. Con `Conectar y ver` revisa el servidor sin subir nada: sistema, recursos, contenedores, servicios, sitios, puertos, carpetas y sudo.
- Vista de archivos del servidor y boton `Comparar`: muestra la carpeta remota y luego, archivo por archivo, que se agregaria, que se modificaria y que existe solo en el servidor, como la vista previa de un cambio en GitHub.
- Servidor MCP integrado (Ajustes): con `http://127.0.0.1:{puerto}/mcp` un agente de IA puede leer el estado, la consola, los registros, el informe del VPS y las sugerencias de SQL, y pedir acciones como iniciar o detener un servicio, crear un respaldo, ejecutar una consulta, cambiar de pestana o escribir en un campo. Se puede exigir un token.
- Conexiones: zeexap detecta sola las bases de datos locales activas y permite agregar servidores remotos indicando solo host, puerto y usuario. Prueba la conexion antes de guardarla y la publica como servidor adicional de phpMyAdmin, sin editar archivos a mano.
- Los respaldos en caliente usan `mysqldump` sobre las bases de datos del usuario; los respaldos en frio copian el directorio de datos completo.
- Restauracion de volcados mediante el cliente `mysql` y, si no esta disponible, mediante PHP con mysqli.
- Reparacion asistida: verifica binarios, configuraciones, carpetas, puertos, tablas MyISAM/Aria y analiza los registros en busca de corrupcion.
- Los servicios siguen activos en segundo plano al cerrar la ventana; el boton Salir detiene todo y cierra.
- Supervisión con reinicio automatico tras caidas, con limite de intentos y registro de errores.
- Sin dependencias de framework web: una sola interfaz nativa, sin Electron ni servidores locales adicionales.

## Instalacion

Descarga `zeexap-0.2.1-setup.exe` desde la pagina de releases y ejecutalo. El instalador abre una ventana con la ruta de instalacion (por defecto `%LOCALAPPDATA%\Programs\zeexap`), deja cambiarla con el boton Examinar y permite marcar el acceso directo en el escritorio y la apertura de zeexap al terminar. Crea el acceso del menu Inicio y aparece en Agregar o quitar programas.

zeexap no esta atado a XAMPP: si no encuentra una pila de servidores, la descarga el mismo desde los sitios oficiales de Apache, PHP y MariaDB y la deja en una carpeta `runtime` junto al programa. Si ya tenias XAMPP u otra pila, la respeta tal cual, la usa y no modifica sus archivos.

## Requisitos

- Windows 10 o superior, arquitectura x64.
- Rust estable (probado con 1.100) para compilar.
- Una pila de servidores con `apache`, `mysql` o `mariadb` y `php` en disco, o dejar que zeexap la descargue desde Ajustes. Detecta automaticamente `C:\xampp`, `D:\xampp`, `%ProgramFiles%\xampp` o una carpeta `runtime` junto al ejecutable; tambien puedes indicarla a mano.

zeexap no distribuye binarios de terceros dentro del proyecto. Reutiliza los que ya tengas instalados, o los descarga en el momento de instalar, y genera su propia configuracion en su carpeta de datos, sin modificar los archivos originales de la pila.

## Compilacion

```powershell
cargo build --release
```

El binario queda en `target\release\zeexap.exe`. Para desarrollo:

```powershell
cargo run -p zeexap
```

Pruebas del nucleo y verificacion real contra una pila instalada:

```powershell
cargo test --workspace
$env:ZEEXAP_STACK_ROOT = "C:\ruta\a\una\copia\de\la\pila"
cargo run -p zeexap-core --example self_check
```

`self_check` arranca la base de datos, crea la base de prueba `zeexap_check`, genera un respaldo en caliente, borra la tabla, restaura el respaldo y comprueba el contenido, luego levanta Apache y ejecuta el diagnostico completo. Apunta la variable a una copia o a una pila de laboratorio: si la apuntas a una instalacion en uso, el ejemplo inicia un segundo motor sobre ese directorio de datos.

## Uso rapido

1. Abre zeexap. En el Panel ves el estado del servidor web y de la base de datos, uno debajo del otro.
2. Pulsa Iniciar en cada uno. Cuando estan funcionando, el boton cambia a Detener y aparece Reiniciar.
3. Con Apache y MariaDB activos, el boton Abrir phpMyAdmin de la barra lateral queda disponible.
4. La pestana Consola muestra todo lo que hace zeexap con codigos de color: INFO, OK, AVISO y ERROR.
5. La pestana Registros muestra la salida tecnica de Apache y MariaDB para Diagnosticos profundos.
6. Respaldos, Reparacion y Ajustes se abren desde los botones al pie del Panel; cada pantalla tiene Volver.
7. Al cerrar la ventana los servicios siguen activos. Cada servicio se detiene desde su propio boton, igual que en el panel de XAMPP.

## Diagnostico rapido

```powershell
.\zeexap.exe --diagnostico
```

Otros modos de linea de comandos: `--ejecutar-sql "SELECT ..." [base]`, `--probar-conexion host puerto usuario [clave]`, `--preparar-phpmyadmin` y `--plan-despliegue`.

Escribe en `%APPDATA%\zeexap\logs\diagnostico.txt` la pila detectada, las rutas de cada binario, el `my.ini` de la pila, el directorio de datos, el `my.ini` generado y los valores efectivos de `datadir`, puerto y ajustes de InnoDB. No arranca ni modifica ningun servicio.

## Estructura

```
crates/zeexap-core
  archive.rs      compresion y extraccion de respaldos
  backup/         creacion, volcados, restauracion y purga
  commands.rs     mensajes entre interfaz y motor
  config/         generacion de httpd.conf, my.ini y php.ini
  download.rs     descarga con curl y respaldo en PowerShell
  error.rs        errores tipados sin panicos
  fsutil.rs       escritura atomica y utilidades de archivos
  layout.rs       rutas de la aplicacion y deteccion de la pila
  logging.rs      registro con rotacion
  phpmyadmin.rs   deteccion, apertura e instalacion
  platform.rs     procesos, puertos ocupados y apertura del navegador
  ports.rs        busqueda de puertos libres y sondeos
  process.rs      ciclo de vida de un proceso supervisado
  repair/         diagnostico y reparacion de bases de datos
  schedule.rs     calculo de intervalos de respaldo
  schemas.rs      deteccion de esquemas de sistema y de usuario
  service.rs      identificadores y estados de servicio
  settings.rs     ajustes persistidos con validacion
  state.rs        estado de procesos entre sesiones
  supervisor/     maquina de estados, arranque y estado observado
  templates/      plantillas de configuracion
  examples/       verificacion integral contra una pila real
crates/zeexap-app
  app.rs          aplicacion eframe y despacho de acciones
  bridge.rs       canal entre interfaz y motor
  state.rs        estado de la vista
  theme.rs        colores y estilos
  ui/             panel, servicios, respaldos, reparacion, ajustes y registros
  worker.rs       hilo de trabajo que ejecuta comandos
```

Cada archivo se mantiene por debajo de 500 lineas, sin comentarios, sin emojis y con retorno temprano en lugar de anidamiento.

## Contribuir

Las reglas de trabajo, el flujo de ramas y commits, el tamano maximo de cada PR, la estructura del proyecto y el uso del servidor MCP para agentes de IA estan en [AGENTS.md](AGENTS.md). Leelo antes de abrir un pull request.

Los ganchos de git (formato, mensaje de commit y pruebas) se instalan con:

```powershell
npm install
```

## Datos de la aplicacion

- Configuracion generada: `%APPDATA%\zeexap\conf`
- Registros: `%APPDATA%\zeexap\logs`
- Respaldos: `%APPDATA%\zeexap\backups`
- Temporales de PHP y MySQL: `%APPDATA%\zeexap\tmp`
- Estado y ajustes: `%APPDATA%\zeexap\state.json` y `settings.json`

La variable `ZEEXAP_DATA_DIR` permite mover esa carpeta.

## Puertos por defecto

| Servicio | Puerto |
| --- | --- |
| Apache | 8080 |
| MariaDB/MySQL | 3307 |
| PHP FastCGI | 9000 |

Se eligieron puertos altos para convivir con una instalacion de XAMPP en 80 y 3306. Si el puerto esta ocupado, zeexap asigna el siguiente libre y lo informa.

## Licencia

Zeexap Attribution License 1.0 (ZAL-1.0): uso, modificacion y distribucion libres, con la condicion de mantener el credito al proyecto original https://github.com/gonzi-stack/ZeeXap. Consulta el archivo LICENSE.
