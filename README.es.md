<p align="center">
  <img src="assets/voyager-logo.png" width="80" height="80" alt="">
</p>

<h1 align="center">Voyager Control V2</h1>

<p align="center"><a href="README.md" lang="en">English</a> · <strong>Español</strong></p>

<p align="center">
  Alternativa independiente a iCUE para la <strong>Corsair Voyager a1600</strong>. Controlá los modos térmicos, la pantalla LCD, las teclas S y el teclado RGB en Windows y Linux sin instalar iCUE.
</p>

<p align="center">
  <code>Windows x64</code> &nbsp; <code>Linux x64 (beta)</code> &nbsp; <code>Rust</code> &nbsp; <code>Desarrollo activo</code> &nbsp; <a href="#licencia"><code>Distribución gratuita</code></a>
</p>

<p align="center">
  <a href="#compatibilidad">Compatibilidad</a> ·
  <a href="#instalación">Instalación</a> ·
  <a href="#funciones">Funciones</a> ·
  <a href="#modos-térmicos">Modos térmicos</a> ·
  <a href="#guía-de-hardware">Guía de hardware</a> ·
  <a href="#hoja-de-ruta">Hoja de ruta</a> ·
  <a href="#arquitectura">Arquitectura</a> ·
  <a href="#soporte">Soporte</a>
</p>

<p align="center">
  <a href="assets/screenshots/overview.png"><img src="assets/screenshots/overview.png" width="100%" alt="Status de Voyager Control con el modo Chill activo, sensores de la pantalla central y resumen del sistema"></a>
  <br>
  <em>Estado del equipo · Modos térmicos, pantalla central y resumen del sistema</em>
</p>

## Origen del proyecto

Desarrollé Voyager Control después de probar iCUE en mi a1600. Encontré errores de funcionamiento y problemas de rendimiento, y las opciones disponibles limitaban lo que podía hacer con la pantalla y las teclas S. Quería diseñar mis propias páginas y elegir cómo equilibrar temperatura, ruido y rendimiento.

## Compatibilidad

Voyager Control es un proyecto independiente, sin afiliación con Corsair. Está diseñado para la **Corsair Voyager a1600**. La versión para Windows es la estable; la de Linux es una beta con las mismas secciones.

| Sistema operativo | Estado |
| :--- | :--- |
| Windows 11 de 64 bits | Probado en la a1600 |
| Windows 10 de 64 bits | Compatibilidad sin verificar |
| Linux de 64 bits | [Beta](#linux-beta), sin probar todavía en una a1600 |

## Instalación

Para los modos térmicos se requiere el controlador Uniwill ACPI, disponible en la [página de controladores de Corsair](https://help.corsair.com/hc/en-us/articles/28092964925453-Voyager-Gaming-Laptop-Drivers).

Descargá el **ZIP para Windows x64** desde [GitHub Releases](https://github.com/poncho-ajmv/voyager-control/releases/latest), extraelo y ejecutá `VoyagerControlV2.exe`. Para verificar el archivo, compará su hash SHA-256 con el que figura en `SHA256SUMS.txt` de la misma versión.

<details>
<summary><strong>Compilar desde el código fuente en Windows</strong></summary>

GitHub Actions compila el ZIP de Windows a partir de la etiqueta de cada versión. Para reconstruir una versión concreta, seleccioná su etiqueta antes de ejecutar estos comandos. Por ejemplo, `git switch --detach v0.1.0` selecciona el código de la versión v0.1.0.

Instalá [Rust mediante rustup](https://www.rust-lang.org/tools/install/) (1.95 o posterior) y Visual Studio C++ Build Tools con el SDK de Windows. Desde la raíz del repositorio, ejecutá estos comandos en PowerShell.

```powershell
rustup toolchain install stable-x86_64-pc-windows-msvc
cargo +stable-x86_64-pc-windows-msvc build --release --locked
.\target\release\voyager-control.exe
```

</details>

## Funciones

### Pantalla central

<p align="center">
  <a href="assets/screenshots/lcd.png"><img src="assets/screenshots/lcd.png" width="100%" alt="Editor de la pantalla LCD con tres páginas y una vista previa de memoria, carga de CPU y temperatura"></a>
  <br>
  <em>Pantalla central de 160 × 80 píxeles · Hasta 8 páginas con 6 widgets por página</em>
</p>

Agregá relojes, sensores o gráficas desde **Pantalla → + Widget**. Arrastrá cada elemento para ajustar su posición y tamaño. Podés usar imágenes o GIF como fondo y alternar las páginas automáticamente. Seleccioná **Guardar en la LCD** para enviar el diseño al equipo.

| Teclado RGB | Teclas S |
| :--- | :--- |
| [![Vista del teclado y selección de efectos de iluminación](assets/screenshots/keyboard.png)](assets/screenshots/keyboard.png) | [![Asignación de acciones y colores de la barra superior](assets/screenshots/s-keys.png)](assets/screenshots/s-keys.png) |
| Elegí entre 14 opciones de iluminación, incluidos efectos que reaccionan al escribir. Los cambios se guardan automáticamente. | Asigná programas, controles multimedia o modos térmicos a S1–S10. Personalizá los colores de la barra y confirmá con **Guardar teclas**. |

### Sistema y perfiles

<p align="center">
  <a href="assets/screenshots/system.png"><img src="assets/screenshots/system.png" width="61%" alt="Sistema con selección de tema, idioma y estado de conexión de los dispositivos"></a>
  <a href="assets/screenshots/profiles.png"><img src="assets/screenshots/profiles.png" width="35%" alt="Panel de creación de perfiles con la configuración inicial"></a>
</p>

- **Sistema** — Elegí español o inglés, cambiá el tema y configurá el inicio con Windows en la bandeja del sistema.
- **Cambiar perfil** — Guardá el diseño de la LCD, las acciones de la barra, el teclado y el modo térmico en un perfil. Desde **Sistema → Respaldo de perfiles** podés importar y exportar archivos `.voyager` con los fondos incluidos.

## Modos térmicos

[![Selector de los seis modos térmicos en Estado con Chill activo y la temperatura del equipo](assets/screenshots/status.png)](assets/screenshots/status.png)

En mis pruebas, pasar de Silencioso a Extremo duplicó las RPM de los ventiladores. El procesador rindió más, pero la temperatura estable apenas bajó de 90 a 89 °C. Por eso agregué dos modos que desactivan el *boost* de la CPU. **Enfriamiento** prioriza bajar la temperatura y **Chill** reduce el ruido a costa de admitir más calor.

### Comparativa de modos bajo carga

S1–S5 son los accesos predeterminados. Podés asignar Chill a cualquier tecla S. Las temperaturas corresponden a la zona térmica del controlador embebido (EC).

| Modo | Tecla | Ventilación | Temperatura EC | RPM | Referencia |
| :--- | :---: | :--- | ---: | ---: | :--- |
| Silencioso | S1 | Suave | 90 °C | 2.710 | Medición |
| Equilibrado | S2 | Intermedia | 89–90 °C | ≈4.100 | Estimación |
| Extremo | S3 | Alta | 89–95 °C | 5.440 | Estable a pico |
| **Enfriamiento** | S4 | Curva de Extremo | **61 °C** | **3.670** | Medición |
| Extra | S5 | Perfil Usuario de la BIOS | 89–95 °C | 2.710–5.440 | Solo comparación |
| **Chill** | Asignable | Curva de Silencioso | **69 °C** | **2.310** | A los 4 minutos |

**Condiciones de la prueba.** Probé cada modo medido durante 3–4 minutos en una Voyager a1600 con los 16 hilos del Ryzen 9 6900HS al 100 %. Enfriamiento se estabilizó en 61 °C con el estado máximo del procesador al 100 %. En Chill, la temperatura aún subía unos 2 °C por minuto al terminar la prueba.

**Equilibrado y Extra** quedaron fuera de la prueba. Para Equilibrado se tomaron las temperaturas estables y el promedio de RPM de Silencioso y Extremo. La fila de Extra muestra el intervalo completo de esas dos pruebas solo como comparación. Su comportamiento depende del perfil Usuario de la BIOS. Con el cargador de 230 W, [Corsair indica](https://www.corsair.com/us/en/explorer/gamer/gaming-laptops/corsair-voyager/) 130 W para Equilibrado y hasta 155 W para Extra.

<details>
<summary>Cuándo limita Voyager el rendimiento de la CPU</summary>

Cada dos segundos, Voyager ajusta el estado máximo del procesador en el plan de energía de Windows. Si Chill está a 69 °C y el límite ya está al 100 %, lo deja al 100 %. El equipo puede mantenerse por debajo de 80 °C.

| Ajuste del límite de CPU | Enfriamiento | Chill |
| :--- | ---: | ---: |
| Sube 5 puntos, hasta el 100 % | Menos de 62 °C | Menos de 80 °C |
| Mantiene el límite actual | 62–66 °C | 80–85 °C |
| Baja 5 puntos si el límite supera el 85 % | 67–69 °C | 86–89 °C |
| Fija el límite en el 50 % de inmediato | Desde 70 °C | Desde 90 °C |

Tras una intervención de emergencia, la recuperación gradual empieza por debajo de 62 °C en Enfriamiento o de 80 °C en Chill. Al salir del modo, Voyager intenta restaurar los ajustes originales.

</details>

## Guía de hardware

En **Sistema → Conexión del equipo**, comprobá que **Barra y LCD** y **Teclado RGB** aparezcan conectados. Al reanudar Windows, Voyager intenta recuperar ambos dispositivos. Si alguno no responde, seleccioná **Reconectar**.

| Componente | Cómo comprobarlo |
| :--- | :--- |
| Pantalla LCD | Guardá una página con un reloj y comparala con la vista previa. Al reconectar, la pantalla recupera el diseño guardado y el borrador queda en el editor. |
| Teclas S y flechas | Probá una acción y un color por tecla. Si una pulsación también activa un atajo de Windows, anotá qué tecla lo produjo. |
| Teclado RGB | Probá un color fijo y después **Onda al teclear**. La onda debe comenzar en la tecla pulsada. |
| Modos térmicos | Si no aparece la temperatura del equipo o no podés cambiar de modo, revisá el controlador Uniwill ACPI. |
| Sensores de GPU | La actividad y la temperatura solo están disponibles si el controlador AMD expone esos datos. |

<details>
<summary>Diagnóstico y recuperación desde PowerShell</summary>

Abrí PowerShell en la carpeta del ejecutable. Si compilaste el proyecto, usá `target\release` y reemplazá `VoyagerControlV2.exe` por `voyager-control.exe`.

```powershell
.\VoyagerControlV2.exe --lcd-info
.\VoyagerControlV2.exe --thermal
```

El primer comando debe informar **160 × 80 píxeles**. El segundo compara la zona térmica del controlador embebido (EC) con la lectura de Windows. Esa zona puede registrar una temperatura diferente de la del procesador.

Si la barra quedó en modo software tras un cierre inesperado, cerrá Voyager por completo desde la bandeja y ejecutá este comando para devolver el control al firmware.

```powershell
.\VoyagerControlV2.exe --restore-bar-mode
```

</details>

## Privacidad y almacenamiento

Voyager guarda los perfiles, las preferencias y las asignaciones de teclas en `%APPDATA%\VoyagerControl`. Para abrir la carpeta, presioná **Win + R**, pegá la ruta y pulsá **Enter**.

Antes de compartir un archivo `.voyager`, revisá los fondos de pantalla y las rutas de los programas asignados a las teclas S. El respaldo puede incluir imágenes personales y tu nombre de usuario de Windows.

### Linux (beta)

La app incluye en Linux la LCD, las teclas S, el teclado RGB, los perfiles, los sensores y los modos térmicos. **Todavía no se probó en una Voyager a1600 con Linux.** Las pruebas cubren la ventana, la bandeja, los permisos y los paquetes en Ubuntu 22.04 y 24.04 con hardware simulado.

Descargá el paquete desde [Releases](https://github.com/poncho-ajmv/voyager-control/releases). Requiere glibc 2.35 o posterior (Ubuntu 22.04, Debian 12 y sistemas más nuevos), X11 o XWayland, y OpenGL.

```sh
# Debian, Ubuntu y derivadas
sudo apt install ./voyager-control_*_amd64.deb

# Otras distribuciones: --setup instala los permisos una sola vez
chmod +x VoyagerControl-*-linux-x86_64.AppImage
sudo ./VoyagerControl-*-linux-x86_64.AppImage --setup
./VoyagerControl-*-linux-x86_64.AppImage
```

Para quitar los permisos de la AppImage, ejecutala con `sudo` y `--remove-setup`. Abrí siempre la app sin `sudo`.

| Función | Qué necesita en Linux |
| :--- | :--- |
| LCD, teclas S, teclado RGB | Los permisos del `.deb` o de `--setup` |
| Modos térmicos | Además, el módulo `acpi_call`: `sudo apt install acpi-call-dkms` en Debian y Ubuntu, `acpi_call-dkms` en Arch. Con Secure Boot hay que firmar el módulo; el instalador de Ubuntu lo guía |
| Efecto Reactivo del teclado | Leer las pulsaciones: `sudo usermod -aG input $USER` y volver a iniciar sesión. Es opcional porque permite a tus programas leer lo que escribís |
| Icono de la bandeja | KDE, Xfce, Cinnamon o Ubuntu. En GNOME sin la extensión AppIndicator la ventana queda siempre visible |
| Elegir archivos | `zenity` o `kdialog` |

La app no corre como administrador. Un proceso aparte, autorizado con polkit, solo acepta los cuatro modos térmicos y el límite del procesador, y comprueba que el equipo sea una Voyager a1600. Si la app se cierra de golpe, ese proceso restaura el procesador.

**Diagnóstico.** Si algo falla, guardá un informe con `voyager-control --report > informe.txt` (o la AppImage con `--report`) y adjuntalo a un Issue. El informe es de solo lectura. Incluye controladores, permisos, sensores y ajustes de la CPU, y omite números de serie, nombre del equipo y usuario.

<details>
<summary><strong>Compilar en Linux</strong></summary>

En Debian y Ubuntu, este comando instala las herramientas y el módulo `acpi_call`, corre las pruebas, crea los paquetes, instala el `.deb` y guarda un informe en `dist/report.txt`:

```sh
bash packaging/linux/dev.sh
```

La [guía de primera prueba](packaging/linux/PRUEBAS.md) tiene los pasos para probar en el equipo.

En otras distribuciones, usá la versión estable actual de Rust y un enlazador de C. `packaging/linux/build.sh` crea los dos paquetes en `dist/` y requiere `dpkg-deb`, `mksquashfs`, `objdump`, `curl` y `libxkbcommon-x11-0`.

```sh
cargo test --locked
cargo run --release --locked
bash packaging/linux/build.sh
```

</details>

## Hoja de ruta

- Probar la beta de Linux en una Voyager a1600 y corregir lo que aparezca.
- Publicar la versión estable para Linux.

## Arquitectura

Voyager Control es una aplicación de escritorio desarrollada en Rust con `eframe`. Los tres niveles del modelo C4 describen su relación con el equipo, la organización de los datos y la comunicación entre módulos.

### Nivel 1 · Contexto del sistema

Voyager utiliza las interfaces de Windows o de Linux para recibir pulsaciones, consultar sensores y gestionar la energía. La barra S, la pantalla LCD y el teclado reciben las órdenes de iluminación e imagen mediante USB HID.

```mermaid
flowchart TB
    User(["Usuario de la Voyager a1600"])
    App["Voyager Control V2"]
    OS["Windows o Linux y controladores"]
    Bar["Barra S y pantalla LCD"]
    Keys["Teclado RGB"]
    User -->|Configura el equipo| App
    App -->|Lee sensores y ajusta la energía| OS
    OS -->|Notifica pulsaciones y reanudación| App
    App -->|Envía imágenes y colores por USB HID| Bar
    App -->|Envía efectos por USB HID| Keys
```

### Nivel 2 · Contenedores y almacenamiento

Un único ejecutable reúne la interfaz gráfica y las herramientas de diagnóstico. Los ajustes se guardan en el equipo y los perfiles se pueden transferir mediante archivos `.voyager`.

```mermaid
flowchart TB
    subgraph Local["Voyager Control en Windows o Linux"]
        Exe["voyager-control · Rust y eframe"]
        Data[("Archivos locales · Perfiles y preferencias")]
        Exe -->|Lee y guarda los ajustes| Data
    end
    File["Perfil portátil · .voyager"]
    Exe -->|Importa y exporta perfiles con fondos| File
```

### Nivel 3 · Componentes del ejecutable

`VoyagerApp` coordina la interfaz y el estado de la aplicación. Tres hilos de trabajo independientes procesan la entrada física, la comunicación HID y las lecturas térmicas. Intercambian órdenes y eventos con el hilo principal mediante canales de Rust.

```mermaid
flowchart LR
    subgraph App["Voyager Control · Módulos de src/"]
        Main["app.rs · Arranque y diagnóstico"]
        Input["platform/…/raw_input.rs · Entrada física"]
        UI["gui.rs · VoyagerApp"]
        Store["profiles.rs · Perfiles"]
        Managed["gui/managed_mode.rs · Control térmico"]
        LCD["gui/lcd_render.rs · Pantalla"]
        RGB["gui/keyboard_effects.rs · Iluminación"]
        HID["gui/hid.rs · Dispositivos y sensores EC"]
        Main -->|Inicia| UI
        Input -->|Notifica pulsaciones| UI
        UI -->|Lee y guarda| Store
        UI -->|Aplica el modo térmico| Managed
        UI -->|Compone páginas| LCD
        UI -->|Genera efectos| RGB
        UI -->|Envía imágenes y colores| HID
        HID -->|Informa conexión y temperatura| UI
    end
```

## Soporte

Para informar de un problema, seleccioná **Issues → New issue → Report a bug** en GitHub. Incluí la versión de Windows o la distribución de Linux, qué hiciste y qué ocurrió. Si adjuntás una captura, ocultá los datos personales.

## Licencia

Copyright © 2026 poncho-ajmv.

Voyager Control se distribuye bajo la [Licencia de Voyager Control, versión 1.0](LICENSE). Se permite usar, estudiar, modificar y redistribuir el software y su documentación de forma gratuita.

Queda prohibida la venta del software y de sus obras derivadas, así como exigir pagos por su descarga, acceso, licencia o uso. Toda redistribución debe conservar la licencia, el aviso de derechos de autor y la condición de gratuidad. Las versiones modificadas deben identificar los cambios realizados.

Los componentes de terceros se rigen por sus respectivas licencias.
