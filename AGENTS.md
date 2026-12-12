# Guia para agentes de IA

Este archivo es el contrato de trabajo para cualquier agente de IA que colabore en zeexap. Si algo de aca contradice a tu intuicion, manda el archivo. Si algo contradice al pedido del usuario, manda el usuario y avisale.

zeexap es un panel de control nativo para Windows (Linux mas adelante) escrito en Rust, sin Electron, sin webview y sin Node en tiempo de ejecucion. Reemplaza a XAMPP: levanta Apache, PHP, MariaDB, FileZilla, Mercury y Tomcat, crea respaldos, repara instalaciones, administra bases con un editor SQL propio, despliega a un VPS y expone un servidor MCP para agentes.

- Repo: https://github.com/gonzi-stack/ZeeXap
- Autor: gonzi-stack (https://github.com/gonzi-stack)
- Licencia: ZAL-1.0, uso y modificacion libres con atribucion obligatoria al repo original.

## Antes de escribir una linea

1. Lee el README y este archivo completos.
2. Corre `cargo test --workspace` y verifica que este en verde antes de tocar nada.
3. Reproduce el problema o entiende el pedido. Si el pedido es ambiguo, pregunta antes de inventar.
4. Busca si ya existe la pieza: casi todo tiene un modulo (supervisor, config, backup, repair, deploy, mcp). Reutiliza antes de crear.

## Reglas de codigo (obligatorias)

- **Maximo 500 lineas por archivo.** Si no entra, se divide en modulos y se importa. No hay excepciones.
- **Sin comentarios.** Ni de linea, ni de bloque, ni docstrings. El codigo se explica con nombres y funciones.
- **Sin separadores decorativos.** Nada de `//====`, banners ni cajas.
- **Sin emojis** en codigo, textos, commits ni documentacion.
- **Guard clauses primero.** Las negaciones van arriba y se sale temprano. Prohibido el `if` anidado profundo.
- **Una funcion hace una cosa.** Si necesitas "y" para describirla, son dos.
- **Sin dependencias nuevas** salvo que sea imprescindible y este justificado en el PR. Hoy el proyecto es egui + serde + zip + chrono + thiserror.
- **Identificadores en ingles**, textos de interfaz en espanol y **sin tildes** (la interfaz usa ASCII: "reparacion", "instalacion", "version").
- **Nunca borres** funciones publicas ni campos de configuracion sin migracion: `settings.json`, `state.json`, `connections.json` y `deploy.json` tienen `serde(default)` y deben seguir cargando.
- **Nada de `unwrap()`/`expect()`** en rutas de ejecucion; solo en pruebas.
- **Errores con contexto** usando `ZeexapError`, no strings sueltos.

## Flujo de trabajo

1. Rama nueva desde `main`: `feat/algo-corto`, `fix/algo-corto`, `docs/algo-corto`.
2. Commits en formato Conventional Commits, en minusculas, sin punto final:
   - `feat: editor sql con autocompletado`
   - `fix: la sonda de salud llenaba el log de mysql`
   - `docs: guia para agentes de ia`
   - `refactor: dividir el worker en modulos`
   - `chore: actualizar dependencias`
3. Un commit = un cambio coherente. No mezcles refactor y feature en el mismo commit.
4. Antes de abrir el PR corre:
   - `cargo fmt --all`
   - `cargo clippy --workspace --all-targets -- -D warnings`
   - `cargo test --workspace`
5. Abri el PR contra `main` con: que problema resuelve, como lo probaste, capturas si toca interfaz, y que no rompe.

## Tamano de los PR (obligatorio)

- **Un PR trae una funcionalidad o dos como maximo.** Nada de "aproveche y arregle todo".
- Si el pedido implica cinco cosas, se abre un PR por cada una, o como mucho dos por PR si estan acopladas (por ejemplo: modelo y su pantalla).
- Los refactors grandes van en un PR aparte, sin features mezcladas.
- Un PR de mas de 800 lineas cambiadas necesita justificacion explicita en la descripcion.
- Quien revisa es una persona: un PR chico se revisa en minutos, uno enorme se queda sin revisar.

## Estructura del proyecto

```
Cargo.toml                  workspace
crates/
  zeexap-core/              motor sin interfaz
    src/
      supervisor/           arranque, estado, salud y adopcion de servicios
      config/               plantillas y render de httpd.conf, my.ini y php.ini
      backup/               respaldos en caliente y en frio, restauracion
      repair/               revision de binarios, puertos, tablas y registros
      deploy/               ssh, archivos remotos, comparacion, compose y despliegue
      mcp/                  servidor MCP: estado compartido, herramientas y HTTP
      sql/                  cliente SQL por PHP CLI, esquema y autocompletado
      stack.rs              descarga de Apache, PHP y MariaDB cuando no hay pila
      layout.rs             deteccion de la pila y rutas de datos
      ports.rs, process.rs, platform.rs, fsutil.rs, archive.rs, download.rs
  zeexap-app/               interfaz egui
    src/
      app.rs                estado de la ventana y despacho de acciones
      app_sql.rs            acciones del editor SQL
      agent.rs              sincronizacion del estado con el MCP
      bridge.rs             canal entre interfaz y worker
      worker/               hilos: servicios, respaldos, servidores, despliegue, sql, shell
      ui/                   pantallas: panel, consola, sql, registros, respaldos, etc.
      theme.rs, state.rs, diagnose.rs
  zeexap-setup/             instalador por usuario (crate aparte, fuera del workspace)
  zeexap-build/             icono compartido: escribe el .res que se enlaza en cada .exe
assets/                     zeexap-logo.png y zeexap.ico (icono del ejecutable y del instalador)
.husky/                     ganchos de git: formato, mensaje de commit y pruebas
AGENTS.md                   esta guia
```

El instalador es un crate aparte porque embebe el binario ya compilado: se genera despues de `cargo build --release`, con `cargo build --release --manifest-path crates/zeexap-setup/Cargo.toml`. Es una ventana nativa de egui (no consola) con ruta de instalacion, acceso directo opcional al escritorio y barra de progreso. Los ganchos necesitan Rust instalado; si `cargo` no esta en el PATH, el control de formato se saltea con un aviso.

El icono del ejecutable sale de `assets/zeexap.ico`: `crates/zeexap-build/icon_res.rs` arma el archivo `.res` (RT_ICON mas RT_GROUP_ICON) y cada `build.rs` lo pasa a `link.exe`, sin dependencias nuevas ni `rc.exe`. Si cambia el logotipo, se regenera el `.ico` y se recompilan la app y el instalador.

Reglas de arquitectura:

- `zeexap-core` no conoce a la interfaz: nunca importes `eframe` ni `egui` ahi.
- La interfaz no bloquea: toda operacion lenta se pide al worker por `Command` y vuelve como `Event`.
- Los servicios se vigilan con procesos y puertos, nunca con bucles de espera en el hilo de interfaz.
- Todo lo que se puede probar sin interfaz vive en el core y tiene prueba.

## Pruebas

- `cargo test --workspace` antes de cada PR.
- Las pruebas no deben depender de una instalacion real de Apache, MySQL ni de red. Para red hay mocks o datos de ejemplo embebidos.
- Si agregas una herramienta MCP, agrega prueba de la herramienta y, si toca HTTP, prueba del servidor.
- No borres pruebas para "hacer pasar" el build.

## Husky, commitlint y ESLint (obligatorios)

El repo trae ganchos que se instalan con `npm install` (o `pnpm install`):

- **Husky** activa los ganchos al instalar.
- **commitlint** valida el mensaje de commit con Conventional Commits. Si el mensaje no cumple, el commit se rechaza.
- **lint-staged** corre `rustfmt --check` sobre los `.rs` que esten en el indice y `eslint` sobre los `.js/.ts` si los hay.
- **pre-push** corre `cargo test -p zeexap-core` para no subir algo roto.

Si el entorno no tiene Node, igual tenes que correr a mano lo mismo que corre el gancho: `cargo fmt --all -- --check` y `cargo test --workspace`. No uses `--no-verify` salvo que estes reparando el propio gancho.

ESLint esta configurado para los scripts JavaScript del repo. El programa no usa JavaScript en tiempo de ejecucion: si tu cambio toca la app, el lint que importa es `cargo clippy`.

## Servidor MCP: avisale al usuario

zeexap trae un servidor MCP que te da acceso directo a lo que hace la app, sin que el usuario copie y pegue nada.

**Es obligatorio avisar al usuario que esta opcion existe** cuando empezas a trabajar en su maquina, sobre todo si te pide leer registros, revisar servicios o mirar un VPS. Pedile:

1. Abrir zeexap, ir a **Ajustes**, tarjeta **Agentes de IA (MCP)**.
2. Activar "Permitir que un agente se conecte".
3. Generar un token con **Generar token** y guardar los ajustes.
4. Pasarte la URL (`http://127.0.0.1:8790/mcp`) y el token.

Con eso podes:

- `estado`: servicios, puertos, URLs, pila, pestana activa y consola reciente.
- `consola` y `registro`: leer la salida en vivo y los archivos `.txt` de cada servicio.
- `servicio`: iniciar, detener o reiniciar Apache, MySQL, FileZilla, Mercury o Tomcat.
- `accion`: respaldo, reparar, phpmyadmin, abrir_sitio, detectar_vps, instalar_pila, conectar_vps, comparar, ejecutar_sql.
- `pestana`, `escribir`, `leer`: mover la interfaz y leer o escribir campos.
- `sugerencias`: autocompletado de SQL con las tablas y columnas reales.
- `vps_archivos` y `vps_comparar`: listar el VPS y ver que archivos cambiarian antes de desplegar.

Reglas de uso:

- Es **solo local** (127.0.0.1). No lo expongas a internet.
- El token es del usuario: no lo escribas en un archivo, ni en un commit, ni en la descripcion de un PR.
- Antes de tocar algo que cambia estado (detener servicios, desplegar, restaurar un respaldo), confirma con el usuario.
- El MCP no puede desplegar ni restaurar respaldos a proposito. Si lo necesitas, pedilo en el PR como herramienta nueva y con confirmacion explicita.

## Seguridad y datos

- **Nunca subas claves privadas, tokens, contrasenas ni archivos de datos de usuario.** El repo es publico.
- `.gitignore` cubre `target`, `*.zip`, `zeexap.exe`, `node_modules` y archivos de datos locales. Si agregas un archivo nuevo con datos, agregalo al `.gitignore` en el mismo PR.
- El ADN de zeexap: las llaves SSH y las contrasenas de bases **nunca** se copian al servidor ni se guardan en el repo; solo se guarda la ruta de la llave y, como mucho, la contrasena si el usuario lo pide.
- No subas binarios al repo. Los binarios van como assets del release.

## Checklist antes de abrir el PR

- [ ] Una o dos funcionalidades como maximo.
- [ ] Ningun archivo pasa de 500 lineas.
- [ ] Cero comentarios y cero separadores nuevos.
- [ ] `cargo fmt --all` aplicado.
- [ ] `cargo clippy --workspace --all-targets -- -D warnings` sin errores.
- [ ] `cargo test --workspace` en verde.
- [ ] Probado a mano contra una instalacion real si toca servicios.
- [ ] Sin claves, tokens ni datos personales.
- [ ] Descripcion con que cambia, como se prueba y que no se toco.
