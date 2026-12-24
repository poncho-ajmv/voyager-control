use std::borrow::Cow;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Language {
    #[default]
    Spanish,
    English,
}

impl Language {
    pub fn native_label(self) -> &'static str {
        match self {
            Self::Spanish => "Español",
            Self::English => "English",
        }
    }

    pub fn from_u8(value: u8) -> Option<Self> {
        match value {
            0 => Some(Self::Spanish),
            1 => Some(Self::English),
            _ => None,
        }
    }

    pub fn to_u8(self) -> u8 {
        match self {
            Self::Spanish => 0,
            Self::English => 1,
        }
    }

    pub fn tr<'a>(self, text: &'a str) -> Cow<'a, str> {
        if self == Self::English {
            match translation(text) {
                Some(translated) => Cow::Borrowed(translated),
                None => Cow::Borrowed(text),
            }
        } else {
            Cow::Borrowed(text)
        }
    }

    pub fn tr_args(self, template: &str, args: &[&str]) -> String {
        let mut text = self.tr(template).into_owned();
        for arg in args {
            text = text.replacen("{}", arg, 1);
        }
        text
    }

    pub fn tr_dynamic(self, text: &str) -> String {
        if self == Self::Spanish {
            return text.to_owned();
        }
        if let Some(translated) = translation(text) {
            return translated.to_owned();
        }
        translate_dynamic(text).unwrap_or_else(|| text.to_owned())
    }
}

macro_rules! translation_table {
    ($($spanish:literal => $english:literal),* $(,)?) => {
        const TRANSLATIONS: &[(&str, &str)] = &[$(($spanish, $english)),*];

        fn translation(text: &str) -> Option<&'static str> {
            match text {
                $($spanish => Some($english),)*
                _ => None,
            }
        }
    };
}

translation_table! {
    "Efectos de iluminación" => "Lighting effects",
    "Fijos" => "Static",
    "Animados" => "Animated",
    "Reactivos" => "Reactive",
    "Degradado A/B" => "A/B gradient",
    "Aurora A/B" => "A/B aurora",
    "Cometa" => "Comet",
    "Onda al teclear" => "Typing ripple",
    "Un color uniforme en todas las teclas." => "One color across all keys.",
    "Dos colores fijos a lo largo del teclado." => "Two fixed colors across the keyboard.",
    "Apaga la iluminación de las teclas." => "Turns off key lighting.",
    "Dos colores se desplazan en franjas suaves por el teclado." => "Two colors move in soft bands across the keyboard.",
    "Una franja de luz recorre las teclas y deja una estela." => "A band of light moves across the keys and leaves a trail.",
    "Un espectro multicolor en movimiento." => "A moving spectrum of colors.",
    "Un color sube y baja de intensidad en ondas." => "One color brightens and fades in waves.",
    "Todo el teclado se ilumina y se atenúa lentamente." => "The entire keyboard slowly brightens and dims.",
    "Todo el teclado late con ciclos cortos." => "The entire keyboard pulses in short cycles.",
    "Gotas de luz recorren el teclado y se desvanecen." => "Drops of light travel across the keyboard and fade.",
    "Todo el teclado recorre el espectro al mismo tiempo." => "The entire keyboard cycles through the spectrum together.",
    "Todo el teclado alterna gradualmente entre dos colores." => "The entire keyboard gradually alternates between two colors.",
    "Al pulsar una tecla, esa tecla se ilumina y se desvanece." => "A pressed key lights up and fades.",
    "Cada pulsación origina una onda en las teclas cercanas." => "Each keypress sends a ripple across nearby keys.",
    "Pausar vista previa" => "Pause preview",
    "Reproducir vista previa" => "Play preview",
    "Tocá una tecla de la vista para probarlo." => "Click a key in the preview to try it.",
    "Tocá una tecla física o hacé clic en la vista para probarlo." => "Press a physical key or click a key in the preview to test it.",
    "Dirección" => "Direction",
    "Orientación" => "Orientation",
    "Horizontal" => "Horizontal",
    "Vertical" => "Vertical",
    "Izquierda a derecha" => "Left to right",
    "Derecha a izquierda" => "Right to left",
    "Arriba hacia abajo" => "Top to bottom",
    "Abajo hacia arriba" => "Bottom to top",
    "Brillo del color" => "Color brightness",
    "Código HEX" => "HEX code",
    "Aplicar código HEX" => "Apply HEX code",
    "Matiz" => "Hue",
    "Ajustar saturación y luminosidad" => "Adjust saturation and brightness",
    "Ingresá un color HEX como #5AD2DC." => "Enter a HEX color such as #5AD2DC.",
    "Acciones y colores de la barra superior" => "Actions and colors for the top bar",
    "Barra superior" => "Top bar",
    "{} de 10 asignadas" => "{} of 10 assigned",
    "Flechas de la LCD" => "LCD arrows",
    "Acción al presionar" => "Action on press",
    "Color de la tecla" => "Key color",
    "Color de la flecha" => "Arrow color",
    "Color automático" => "Automatic color",
    "Personalizar color" => "Customize color",
    "Automático" => "Automatic",
    "El color se aplica al cambiar." => "Color applies as you change it.",
    "El color se previsualiza al cambiar. Guardá para conservarlo." => "Color updates in the preview. Save to keep it.",
    "Vuelve a la página anterior de la LCD." => "Returns to the previous LCD page.",
    "Avanza a la página siguiente de la LCD." => "Advances to the next LCD page.",
    "Ámbar" => "Amber",
    "Blanco" => "White",
    "Azul" => "Blue",
    "Coral" => "Coral",
    "Verde" => "Green",
    "Violeta" => "Violet",
    "Cian" => "Cyan",
    "Asignaciones" => "Assignments",
    "Flecha izquierda" => "Left arrow",
    "Flecha derecha" => "Right arrow",
    "Editar {}" => "Edit {}",
    "En pausa" => "Paused",
    "Pausar rotación" => "Pause rotation",
    "Reanudar" => "Resume",
    "Durante esta sesión" => "For this session",
    "Página anterior" => "Previous page",
    "Página siguiente" => "Next page",
    "Inicio y bandeja" => "Startup and tray",
    "Perfil de inicio" => "Startup profile",
    "Administrar" => "Manage",
    "Cambiar" => "Switch",
    "Nuevo" => "New",
    "Tema" => "Theme",
    "Vista del equipo" => "Device preview",
    "Efecto de iluminación" => "Lighting effect",
    "Iluminación RGB" => "RGB lighting",
    "Se aplica al cambiar" => "Applies immediately",
    "Elegí una tecla S arriba para abrir su asignación." => "Select an S key above to edit its assignment.",
    "Español" => "Español",
    "English" => "English",
    "Idioma" => "Language",
    "Estado" => "Status",
    "Pantalla" => "Display",
    "Teclas S" => "S Keys",
    "Teclado" => "Keyboard",
    "Sistema" => "System",
    "Modo térmico y estado de la Voyager" => "Thermal mode and Voyager status",
    "Conectada" => "Connected",
    "Desconectada" => "Disconnected",
    "Perfil" => "Profile",
    "Ocultar" => "Hide",
    "Pantalla central" => "Central display",
    "Editar pantalla" => "Edit display",
    "Página {} de {} · {} widgets" => "Page {} of {} · {} widgets",
    "Resumen" => "Summary",
    "Página {} de {}, con {} widget" => "Page {} of {}, with {} widget",
    "Página {} de {}, con {} widgets" => "Page {} of {}, with {} widgets",
    "Cambios" => "Changes",
    "1 pendiente" => "1 pending",
    "2 pendientes" => "2 pending",
    "Teclas S y pantalla guardadas" => "S Keys and display saved",
    "Teclas S sin guardar" => "Unsaved S Keys",
    "Pantalla sin guardar" => "Unsaved display",
    "Teclas S y Pantalla sin guardar" => "Unsaved S Keys and display",
    "Abre en la bandeja y aplica {}" => "Opens in the tray and applies {}",
    "Abre la ventana y aplica {}" => "Opens the window and applies {}",
    "Abre en la bandeja sin perfil de inicio" => "Opens in the tray without a startup profile",
    "Abre la ventana sin perfil de inicio" => "Opens the window without a startup profile",
    "Rotación de pantalla" => "Display rotation",
    "Cada {}" => "Every {}",
    "Intervalo entre páginas" => "Interval between pages",
    "Rotación desactivada" => "Rotation disabled",
    "Extra activa el perfil Usuario de la BIOS." => "Extra activates the BIOS User profile.",
    "Enfriamiento" => "Cooling",
    "Enfriamiento usa los ventiladores de Extremo y limita el procesador para buscar 65 °C, con un máximo de 70 °C." => "Cooling uses the Extreme fans and limits the processor to aim for 65 °C, with a 70 °C maximum.",
    "Chill usa los ventiladores de Silencioso con el procesador sin boost. Acepta temperaturas como las de Extremo, con un máximo de 90 °C." => "Chill uses the Quiet fans with processor boost off. It accepts temperatures like Extreme, with a 90 °C maximum.",
    "{} · {} °C · procesador al {} %" => "{} · {} °C · processor at {} %",
    "{}{} activo: ventiladores de {}, procesador sin boost hacia {}–{} °C, máximo {} °C." => "{}{} active: {} fans, processor boost off toward {}–{} °C, {} °C maximum.",
    "{}{} ya está activo." => "{}{} is already active.",
    "{} terminado: el modo térmico cambió fuera de Voyager." => "{} ended: the thermal mode changed outside Voyager.",
    "{}: la temperatura sigue en {} °C con el procesador al mínimo." => "{}: the temperature is still {} °C with the processor at its minimum.",
    "No se pudo activar {}: {}" => "Could not activate {}: {}",
    "No se pudo mantener el modo elegido con S5: {}" => "Could not keep the mode chosen with S5: {}",
    "Se restauró el plan de energía de una sesión anterior de un modo administrado." => "The power plan from a previous managed mode session was restored.",
    "No se restauró el plan de energía: {}. Se volverá a intentar al abrir Voyager." => "The power plan was not restored: {}. It will be retried when Voyager opens.",
    "Se descartó una copia dañada del plan de energía." => "A damaged power plan backup was discarded.",
    "No se pudo restaurar el plan de energía anterior: {}" => "Could not restore the previous power plan: {}",
    "{} de {} configuradas" => "{} of {} configured",
    "Perfil {}" => "Profile {}",
    "Guardado" => "Saved",
    "Teclas S, teclado y pantalla guardados" => "S Keys, keyboard and display saved",
    "Sin guardar: Teclas S y Pantalla" => "Unsaved: S Keys and Display",
    "Sin guardar: Teclas S" => "Unsaved: S Keys",
    "Sin guardar: Pantalla" => "Unsaved: Display",
    "Inicio con Windows" => "Windows startup",
    "Inicio con el sistema" => "Start at login",
    "Abre minimizado · aplica {}" => "Opens minimized · applies {}",
    "Abre completo · aplica {}" => "Opens fully · applies {}",
    "Abre minimizado · sin perfil de inicio" => "Opens minimized · no startup profile",
    "Abre completo · sin perfil de inicio" => "Opens fully · no startup profile",
    "No inicia con Windows" => "Does not start with Windows",
    "No inicia con el sistema" => "Does not start at login",
    "Activo" => "Active",
    "Inactivo" => "Inactive",
    "{} páginas · cambia cada {} min" => "{} pages · changes every {} min",
    "{} páginas · rotación desactivada" => "{} pages · rotation disabled",
    "1 página · rotación desactivada" => "1 page · rotation disabled",
    "Manual" => "Manual",
    "El teclado y el modo térmico se aplican al instante, sin guardar." => "Keyboard and thermal mode apply instantly; no save needed.",
    "Teclas S tienen cambios pendientes." => "S Keys have pending changes.",
    "Pantalla tiene cambios pendientes." => "Display has pending changes.",
    "Teclas S y Pantalla tienen cambios pendientes." => "S Keys and Display have pending changes.",
    "{} sin guardar" => "{} unsaved",
    "Guardar" => "Save",
    "Cambios sin guardar" => "Unsaved changes",
    "¿Querés guardar los cambios antes de aplicar el otro perfil?" => "Save your changes before applying the other profile?",
    "¿Querés guardar los cambios antes de salir?" => "Save your changes before exiting?",
    "No se pudo conservar el archivo de perfiles anterior: {}" => "Could not preserve the previous profiles file: {}",
    "No se pudo actualizar la lista de dispositivos: {}" => "Could not refresh the device list: {}",
    "Guardar todo" => "Save all",
    "Al día" => "Up to date",
    "Sin perfil" => "No profile",
    "Cambiar perfil  {}" => "Switch profile  {}",
    "Cambiar perfil" => "Switch profile",
    "No disponible" => "Unavailable",
    "Actual" => "Current",
    "Sin páginas" => "No pages",
    "Color sólido" => "Solid color",
    "Imagen" => "Image",
    "{} · {} páginas" => "{} · {} pages",
    "Estado guardado" => "Saved state",
    "Modo térmico" => "Thermal mode",
    "Empezará desde cero" => "Start from scratch",
    "Valores de fábrica" => "Factory defaults",
    "No copia tus ajustes actuales." => "Does not copy your current settings.",
    "Sin cambiar" => "Unchanged",
    "Perfiles" => "Profiles",
    "Elegí uno y revisá lo que va a cambiar." => "Choose one and review what will change.",
    "+ Nuevo" => "+ New",
    "Buscar perfil" => "Search profiles",
    "{} · En uso" => "{} · In use",
    "No hay un perfil seleccionado." => "No profile is selected.",
    "Vista previa" => "Preview",
    "Editar" => "Edit",
    "Modo {}" => "Mode {}",
    "Perfil en uso" => "Profile in use",
    "Aplicar {}" => "Apply {}",
    "Editar perfil" => "Edit profile",
    "Actualizá el nombre o guardá el estado actual." => "Update the name or save the current state.",
    "Volver" => "Back",
    "Perfil seleccionado" => "Selected profile",
    "Nombre" => "Name",
    "Aplicar al iniciar" => "Apply at startup",
    "Este perfil se cargará al abrir Voyager Control." => "This profile will load when Voyager Control opens.",
    "¿Eliminar este perfil?" => "Delete this profile?",
    "Eliminar" => "Delete",
    "Cancelar" => "Cancel",
    "Eliminar perfil" => "Delete profile",
    "Actualizar perfil" => "Update profile",
    "Nuevo perfil" => "New profile",
    "Tu configuración actual quedará como Predeterminado." => "Your current configuration will become Default.",
    "La configuración actual se guarda completa y queda como perfil de inicio." => "The current configuration is saved in full and becomes the startup profile.",
    "Guardar y crear" => "Save and create",
    "Apariencia e inicio" => "Appearance and startup",
    "Apariencia" => "Appearance",
    "Oscuro" => "Dark",
    "Claro" => "Light",
    "Inicio" => "Startup",
    "Abrir al iniciar sesión" => "Open at sign-in",
    "Inicio automático activado." => "Startup enabled.",
    "Inicio automático desactivado." => "Startup disabled.",
    "Empezar en la bandeja" => "Start in the system tray",
    "Bandeja" => "System tray",
    "Al cerrar, la app sigue en la bandeja; para salir usá el menú del icono." => "Closing keeps the app in the system tray; use the icon menu to exit.",
    "Rendimiento" => "Performance",
    "Sin lectura" => "No reading",
    "Perfil actual: {}" => "Current profile: {}",
    "Silencioso" => "Quiet",
    "Equilibrado" => "Balanced",
    "Extremo" => "Extreme",
    "Diez teclas, una acción por tecla." => "Ten keys, one action per key.",
    "Borrador" => "Draft",
    "Falta el destino de una aplicación." => "An application destination is missing.",
    "Guardar teclas" => "Save keys",
    "Descartar cambios" => "Discard changes",
    "Sin acción" => "No action",
    "Bloquear pantalla" => "Lock screen",
    "Suspender equipo" => "Suspend computer",
    "Captura de pantalla" => "Take screenshot",
    "Abrir aplicación / archivo / sitio" => "Open app / file / website",
    "Abrir app / archivo / sitio" => "Open app / file / website",
    "Reproducir / pausar" => "Play / pause",
    "Pista siguiente" => "Next track",
    "Pista anterior" => "Previous track",
    "Silenciar audio" => "Mute audio",
    "Subir volumen" => "Volume up",
    "Bajar volumen" => "Volume down",
    "Perfil completo" => "Full profile",
    "Macro / secuencia" => "Macro / sequence",
    "Destino: aplicación, archivo, carpeta o URL" => "Destination: app, file, folder or URL",
    "Examinar app" => "Browse app",
    "Sitio web" => "Website",
    "Abrir ahora" => "Open now",
    "{}: abriendo {}…" => "{}: opening {}…",
    "Color" => "Color",
    "Auto" => "Auto",
    "Color aplicado; guardá para conservarlo o descartá para volver al anterior." => "Color applied; save to keep it or discard to restore the previous one.",
    "Color aplicado; coincide con el guardado." => "Color applied; it matches the saved color.",
    "Hay cambios sin guardar; presioná Guardar teclas." => "There are unsaved changes; press Save keys.",
    "Los cambios coinciden con las asignaciones guardadas." => "The changes match the saved assignments.",
    "160 × 80 · página {} de {}" => "160 × 80 · page {} of {}",
    "LCD de 160 × 80 píxeles" => "160 × 80 pixel LCD",
    "Vista limpia" => "Clean view",
    "Guías" => "Guides",
    "Mostrar los ejes de la LCD" => "Show LCD center guides",
    "Ajustar" => "Fit",
    "Alternar entre tamaño real y ajuste al panel" => "Switch between actual size and fit to panel",
    "Herramientas de la pantalla" => "Display tools",
    "Más ajustes" => "More settings",
    "Posición en la LCD" => "Position on the LCD",
    "Centrar X" => "Center X",
    "Centrar Y" => "Center Y",
    "Rotación automática" => "Automatic rotation",
    "Desactivada" => "Off",
    "Arrastrá para alinear. Mantené Alt para mover libremente." => "Drag a widget to align it. Hold Alt to disable snapping.",
    "Widget de página completa" => "Full-screen widget",
    "LCD completa" => "Full display",
    "Gráfica de página completa" => "Full-screen graph",
    "Gráfica compacta" => "Compact graph",
    "Formato de la gráfica" => "Graph layout",
    "Página completa" => "Full screen",
    "Compacta" => "Compact",
    "Arrastrá los tiradores para ajustar el tamaño. Arrastrá dentro para mover." => "Drag the handles to resize. Drag inside to move.",
    "Ancho" => "Width",
    "Alto" => "Height",
    "Cabecera" => "Header",
    "Escala proporcional" => "Proportional scale",
    "Hora local" => "Local time",
    "Calendario" => "Calendar",
    "Ajustes avanzados" => "Advanced settings",
    "Alineación y estilo" => "Alignment and style",
    "Formato de hora" => "Time format",
    "12 horas" => "12 hours",
    "24 horas" => "24 hours",
    "Mostrar segundos" => "Show seconds",
    "Mostrar AM/PM" => "Show AM/PM",
    "Estilo de gráfica" => "Graph style",
    "Más estilos" => "More styles",
    "Elegir…" => "Choose…",
    "Historial" => "History",
    "Mostrar valor actual" => "Show current value",
    "Mostrar el último valor arriba" => "Show the latest reading above the chart",
    "Guía de umbral" => "Threshold guide",
    "Tamaño de cabecera" => "Header size",
    "Mostrar máximo y mínimo" => "Show minimum and maximum",
    "Mostrar el mínimo y el máximo de la serie principal bajo la gráfica" => "Show the minimum and maximum of the primary series below the graph",
    "Escala automática" => "Auto scale",
    "Suavizar la curva" => "Smooth the curve",
    "Estilo en la LCD" => "LCD style",
    "Alinear a un borde" => "Align to edge",
    "Temperatura del equipo" => "Device temperature",
    "Sobre el sensor EC" => "About the EC sensor",
    "Esta lectura viene del sensor EC de la Voyager. La temperatura del paquete de CPU se mide por separado." => "This reading comes from the Voyager EC sensor. CPU package temperature is measured separately.",
    "Mostrar etiqueta TEMP" => "Show TEMP label",
    "Mostrar etiqueta BAT" => "Show BAT label",
    "Mostrar etiqueta CPU" => "Show CPU label",
    "Mostrar etiqueta RAM" => "Show RAM label",
    "Guardar en la LCD" => "Save to LCD",
    "Descartar" => "Discard",
    "Devolviendo la LCD al control predeterminado del equipo…" => "Returning the LCD to the computer's default control…",
    "La conexión con la barra no está activa." => "The bar connection is not active.",
    "Páginas" => "Pages",
    "Arrastrá para ordenar" => "Drag to reorder",
    "+ Página" => "+ Page",
    "Agrega una página en blanco después de esta" => "Add a blank page after this one",
    "Duplicar" => "Duplicate",
    "Copia esta página con sus widgets" => "Copy this page with its widgets",
    "Quita esta página" => "Remove this page",
    "Mueve esta página un lugar a la izquierda" => "Move this page one place to the left",
    "Mueve esta página un lugar a la derecha" => "Move this page one place to the right",
    "Salida apagada. Se conserva el último color para el próximo encendido." => "Output is off. The last color is kept for the next power-on.",
    "Color A" => "Color A",
    "Color B" => "Color B",
    "Aplicar" => "Apply",
    "Brillo" => "Brightness",
    "Velocidad" => "Speed",
    "Enviando…" => "Sending…",
    "El teclado no está disponible; se reintenta al reconectar." => "The keyboard is unavailable; it will retry after reconnecting.",
    "Tocá una tecla o la vista previa. Orden físico de LEDs sin verificar." => "Press a key or the preview. Physical LED order has not been verified.",
    "Efecto en curso: la app envía cada cuadro; se detiene al cerrar." => "Effect running: the app sends every frame; it stops when closing.",
    "El teclado queda apagado hasta que elijas otro efecto." => "The keyboard stays off until you choose another effect.",
    "Aplicado y guardado; se reaplica al reconectar." => "Applied and saved; it will be reapplied after reconnecting.",
    "Elegí un efecto para aplicarlo y guardarlo." => "Choose an effect to apply and save it.",
    "El perfil admite hasta {} páginas." => "The profile supports up to {} pages.",
    "Página duplicada; guardá el perfil LCD para confirmarla." => "Page duplicated; save the LCD profile to confirm it.",
    "Página nueva; agregá widgets y guardá el perfil LCD." => "New page; add widgets and save the LCD profile.",
    "Página eliminada; guardá el perfil LCD para confirmar." => "Page removed; save the LCD profile to confirm it.",
    "Orden de páginas actualizado; guardá el perfil LCD." => "Page order updated; save the LCD profile.",
    "Rotación" => "Rotation",
    "Faltan páginas" => "Not enough pages",
    "Sin conexión" => "Not connected",
    "Intervalo" => "Interval",
    "Cambiar de página cada {}" => "Change page every {}",
    "Otro…" => "Other…",
    "Elegir la cantidad exacta de segundos" => "Choose the exact number of seconds",
    "Intervalo personalizado" => "Custom interval",
    "Segundos" => "Seconds",
    "Arrastrá un widget; doble clic lo centra." => "Drag a widget; double-click to center it.",
    "Página" => "Page",
    "Buscar GIF o imagen…" => "Browse for GIF or image…",
    "Abrí el explorador para elegir PNG, JPG, BMP o GIF" => "Open the browser to choose PNG, JPG, BMP or GIF",
    "Imagen de fondo para esta página; guardá el perfil LCD." => "Background image for this page; save the LCD profile.",
    "Quitar imagen" => "Remove image",
    "Fondo de esta página: color liso." => "This page background: solid color.",
    "Vista previa GIF" => "GIF preview",
    "GIF · {} cuadros" => "GIF · {} frames",
    "Pausar" => "Pause",
    "Reproducir" => "Play",
    "Widgets" => "Widgets",
    "Acciones del widget" => "Widget actions",
    "Duplicar widget" => "Duplicate widget",
    "Copiar a otra página" => "Copy to another page",
    "Página {}" => "Page {}",
    "Esta página ya tiene seis widgets." => "This page already has six widgets.",
    "Widget copiado; guardá el perfil LCD para conservarlo." => "Widget copied. Save the LCD profile to keep it.",
    "Respaldo de perfiles" => "Profile backup",
    "El respaldo incluye los fondos de la LCD. El perfil importado queda disponible en Cambiar perfil." => "Backups include LCD backgrounds. Imported profiles appear in Switch profile.",
    "Perfil para exportar" => "Profile to export",
    "Sin perfiles" => "No profiles",
    "Exportar perfil" => "Export profile",
    "Importar perfil" => "Import profile",
    "Respaldo del perfil guardado." => "Profile backup saved.",
    "Perfil {} importado. Disponible en Cambiar perfil." => "Profile {} imported. Available in Switch profile.",
    "No se pudo exportar el perfil: {}" => "Could not export the profile: {}",
    "No se pudo importar el perfil: {}" => "Could not import the profile: {}",
    "Conexión del equipo" => "Device connection",
    "Barra y LCD" => "Bar and LCD",
    "Teclado RGB" => "RGB keyboard",
    "Conectado" => "Connected",
    "Reconectar" => "Reconnect",
    "Reconectando la LCD y el teclado…" => "Reconnecting the LCD and keyboard…",
    "+ Widget" => "+ Widget",
    "Mostrar la paleta de widgets" => "Show the widget palette",
    "Grupo de widgets para agregar" => "Widget group to add",
    "GPU por el driver AMD (ADL): uso del motor 3D." => "GPU through the AMD (ADL) driver: 3D engine usage.",
    "Esperando datos de la GPU del controlador AMD." => "Waiting for GPU data from the AMD driver.",
    "Quitar este widget" => "Remove this widget",
    "Página vacía: usá + Widget." => "Empty page: use + Widget.",
    "{} agregado a esta página; guardá el perfil LCD." => "{} added to this page; save the LCD profile.",
    "Widget quitado de esta página; guardá el perfil LCD." => "Widget removed from this page; save the LCD profile.",
    "Restaurar pantalla" => "Restore display",
    "Patrón de prueba" => "Test pattern",
    "Patrón de prueba enviado; en 30 s vuelve esta página." => "Test pattern sent; this page will return in 30 s.",
    "Ajustes" => "Settings",
    "Elegí un widget para ajustarlo." => "Choose a widget to configure it.",
    "Tamaño" => "Size",
    "Tamaño del texto en la pantalla" => "Text size on the display",
    "Carga de CPU: {} %" => "CPU load: {} %",
    "Carga de CPU: midiendo…" => "CPU load: measuring…",
    "{} °C · resolución 1 °C" => "{} °C · 1 °C resolution",
    "no disponible" => "unavailable",
    "Alinear" => "Align",
    "Izquierda" => "Left",
    "Pegar al borde izquierdo" => "Snap to the left edge",
    "Centro" => "Center",
    "Centrar horizontalmente" => "Center horizontally",
    "Derecha" => "Right",
    "Pegar al borde derecho" => "Snap to the right edge",
    "Arriba" => "Top",
    "Pegar al borde superior" => "Snap to the top edge",
    "Medio" => "Middle",
    "Centrar verticalmente" => "Center vertically",
    "Abajo" => "Bottom",
    "Pegar al borde inferior" => "Snap to the bottom edge",
    "Opciones" => "Options",
    "Mostrar los segundos" => "Show seconds",
    "12 h" => "12 h",
    "Formato de 12 horas: {}" => "12-hour format: {}",
    "AM/PM" => "AM/PM",
    "Mostrar AM o PM después de la hora" => "Show AM or PM after the time",
    "Zona 2" => "Zone 2",
    "UTC" => "UTC",
    "Estilo" => "Style",
    "Normal" => "Normal",
    "Texto blanco sobre el fondo" => "White text over the background",
    "Invertido" => "Inverted",
    "Texto negro sobre un recuadro blanco" => "Black text on a white box",
    "Sigla del perfil: SIL, EQU, EXT o USU" => "Profile abbreviation: QUI, BAL, EXT or USR",
    "Invert." => "Inv.",
    "Sigla negra sobre un recuadro blanco" => "Black abbreviation on a white box",
    "Nombre completo del perfil" => "Full profile name",
    "Nombre completo en el color del perfil" => "Full profile name in the profile color",
    "Punto" => "Dot",
    "Punto del color del perfil junto a la sigla" => "Profile-colored dot next to the abbreviation",
    "Tira" => "Strip",
    "Franja del color del perfil arriba de la sigla" => "Profile-colored strip above the abbreviation",
    "Cuadro" => "Square",
    "Solo un cuadrado lleno con el color del perfil" => "A single square filled with the profile color",
    "Texto" => "Text",
    "Valor y etiqueta como hoy" => "Value and label as before",
    "Barra" => "Bar",
    "Valor con barra de nivel debajo" => "Value with a level bar below",
    "Celdas" => "Cells",
    "Ícono de batería con cinco celdas" => "Battery icon with five cells",
    "Autonomía" => "Battery life",
    "Porcentaje y tiempo restante o AC" => "Percentage and remaining time or AC",
    "Medidor" => "Gauge",
    "Valor grande y barra segmentada" => "Large value and segmented bar",
    "Valor con barra de 0 a 100 °C" => "Value with a 0 to 100 °C bar",
    "Termómetro" => "Thermometer",
    "Tubo vertical con mercurio" => "Vertical tube with mercury",
    "Etiqueta" => "Label",
    "Mostrar BAT, CPU, TEMP o RAM junto al valor" => "Show BAT, CPU, TEMP or RAM next to the value",
    "Línea" => "Line",
    "Una línea de 1 px por segundo" => "A 1 px line per second",
    "Área" => "Area",
    "Relleno tramado bajo la línea" => "Dithered fill below the line",
    "Barras" => "Bars",
    "Una barra cada dos segundos" => "One bar every two seconds",
    "Escalón" => "Step",
    "Mantiene el valor hasta la muestra siguiente" => "Hold the value until the next sample",
    "Puntos" => "Dots",
    "Un punto cada tres píxeles, sin línea" => "One dot every three pixels, without a line",
    "Doble" => "Double",
    "Trazo de 2 px sin relleno" => "2 px stroke without fill",
    "Banda" => "Band",
    "Banda con el mínimo y el máximo de los últimos 16 s" => "Band with the minimum and maximum from the last 16 s",
    "Picos" => "Spikes",
    "Impulsos verticales desde la base" => "Vertical impulses from the baseline",
    "Espejo" => "Mirror",
    "La curva reflejada bajo un eje central" => "The curve reflected below a central axis",
    "La segunda serie va fina y punteada; el estilo se aplica a la principal." => "The second series is thin and dotted; the style applies to the main series.",
    "Valores" => "Values",
    "Mostrar el último valor en el recuadro de arriba" => "Show the latest value in the top box",
    "Máx/mín" => "Max/min",
    "Mostrar el máximo y el mínimo del rango en la cabecera" => "Show the range maximum and minimum in the header",
    "Ajustar la escala al rango real de los datos" => "Fit the scale to the actual data range",
    "Suavizado" => "Smoothing",
    "Media móvil de 5 s para quitar el temblor" => "5 s moving average to remove jitter",
    "Umbral" => "Threshold",
    "Guía horizontal; el tramo que la supera se tiñe ámbar" => "Horizontal guide; the portion above it is tinted amber",
    "Rango" => "Range",
    "1 min" => "1 min",
    "Un minuto de historial" => "One minute of history",
    "5 min" => "5 min",
    "Cinco minutos de historial" => "Five minutes of history",
    "15 min" => "15 min",
    "Quince minutos de historial" => "Fifteen minutes of history",
    "Guía" => "Guide",
    "El valor 0 oculta la guía" => "A value of 0 hides the guide",
    "Hasta 8 caracteres; se dibuja en mayúsculas." => "Up to 8 characters; drawn in uppercase.",
    "Mostrar los segundos de la hora UTC" => "Show seconds in the UTC time",
    "Reloj" => "Clock",
    "Tamaño del widget" => "Widget size",
    "Preajustes" => "Presets",
    "Día" => "Day",
    "Batería" => "Battery",
    "Carga de CPU" => "CPU load",
    "Temp. EC" => "EC temp.",
    "Memoria RAM" => "RAM usage",
    "Fecha" => "Date",
    "Día + fecha" => "Day + date",
    "Reloj dual" => "Dual clock",
    "Hora UTC" => "UTC time",
    "Perfil activo" => "Active profile",
    "Texto fijo" => "Fixed text",
    "Estado de conexión" => "Connection status",
    "Gráfica CPU" => "CPU graph",
    "Gráfica RAM" => "RAM graph",
    "Gráfica batería" => "Battery graph",
    "Gráfica GPU" => "GPU graph",
    "CPU + GPU" => "CPU + GPU",
    "CPU + RAM" => "CPU + RAM",
    "Temp. GPU" => "GPU temp.",
    "Red" => "Network",
    "Disco" => "Disk",
    "Medidor CPU" => "CPU gauge",
    "Batería grande" => "Large battery",
    "Temp. equipo" => "System temp.",
    "Widget" => "Widget",
    "Reloj y fecha" => "Clock and date",
    "Sensores" => "Sensors",
    "Gráficas" => "Graphs",
    "Texto y sistema" => "Text and system",
    "hora y minutos" => "hours and minutes",
    "doble tamaño" => "double size",
    "día de la semana" => "day of the week",
    "nivel y etiqueta" => "level and label",
    "uso en %" => "usage in %",
    "sensor de zona" => "zone sensor",
    "día y mes" => "day and month",
    "día con fecha" => "day with date",
    "local y zona 2" => "local and zone 2",
    "sin zona" => "no zone",
    "sigla o nombre" => "abbreviation or name",
    "hasta 8 letras" => "up to 8 letters",
    "barra conectada" => "bar connected",
    "historial 1 min" => "1 min history",
    "uso del motor 3D" => "3D engine usage",
    "dos líneas" => "two lines",
    "CPU y memoria" => "CPU and memory",
    "grados del motor" => "engine degrees",
    "bajada y subida" => "download and upload",
    "actividad del disco" => "disk activity",
    "barra grande" => "large bar",
    "carga y tiempo" => "charge and time",
    "temperatura del equipo" => "system temperature",
    "Encender o apagar la rotación automática" => "Enable or disable automatic rotation",
    "Estático" => "Static",
    "Respiración" => "Breathing",
    "Pulso" => "Pulse",
    "Ciclo de color" => "Color cycle",
    "Mezcla A/B" => "A/B blend",
    "Onda" => "Wave",
    "Arcoíris" => "Rainbow",
    "Lluvia" => "Rain",
    "Reactiva" => "Reactive",
    "Apagado" => "Off",
    "Mostrar ventana" => "Show window",
    "Salir" => "Exit",
    "No se pudo crear el icono de la bandeja; la ventana permanecerá visible." => "Could not create the tray icon; the window will remain visible.",
    "No se pudo ubicar el ejecutable: {}" => "Could not locate the executable: {}",
    "No se pudo quitar el inicio automático: {}" => "Could not remove startup entry: {}",
    "Windows no quitó el inicio automático para este usuario." => "Windows did not remove the startup entry for this user.",
    "No se pudo guardar el inicio automático: {}" => "Could not save the startup entry: {}",
    "Windows rechazó el inicio automático para este usuario." => "Windows rejected the startup entry for this user.",
    "Imágenes y GIF (*.gif;*.bmp;*.png;*.jpg;*.jpeg)" => "Images and GIF (*.gif;*.bmp;*.png;*.jpg;*.jpeg)",
    "Buscar GIF o imagen para LCD" => "Browse for GIF or image for LCD",
    "Aplicaciones (*.exe;*.lnk)" => "Applications (*.exe;*.lnk)",
    "Seleccionar aplicación para una tecla S" => "Select an app for an S key",
    "Conectando con la barra…" => "Connecting to the bar…",
    "Barra física" => "Physical bar",
    "Probar secuencia" => "Run sequence",
    "En vivo" => "Live",
    "No se pudieron leer las preferencias: {}" => "Could not read preferences: {}",
    "No se pudieron leer los perfiles: {}" => "Could not read profiles: {}",
    "El perfil de inicio está dañado; se conservó la configuración actual." => "The startup profile is damaged; the current configuration was kept.",
    "No se pudo aplicar el perfil de inicio: {}" => "Could not apply the startup profile: {}",
    "No se pudieron leer las asignaciones: {}" => "Could not read assignments: {}",
    "Mapa fijo S1–S10 activo, pero no se pudo guardar: {}" => "Fixed S1–S10 map enabled, but could not be saved: {}",
    "Perfil LCD: {}" => "LCD profile: {}",
    "Aplicaciones: {}" => "Applications: {}",
    "Acciones avanzadas: {}" => "Advanced actions: {}",
    "Modo del perfil: {}" => "Profile mode: {}",
    "No se pudo crear el perfil inicial: {}" => "Could not create the initial profile: {}",
    "Iniciando la escucha física de las teclas S…" => "Starting the physical S key listener…",
    "No se pudo guardar el teclado: {}" => "Could not save keyboard settings: {}",
    "Se detuvo la animación GIF: la barra no está conectada." => "GIF animation stopped: the bar is not connected.",
    "Barra y LCD conectadas, LCD {} × {}, {}" => "Bar and LCD connected, LCD {} × {}, {}",
    "Colores de S y flechas aplicados y verificados." => "S key and arrow colors applied and verified.",
    "No se aplicaron los colores de la barra: {}" => "Bar colors were not applied: {}",
    "No se inició HID: {}" => "Could not start HID: {}",
    "Reintentando conexión…" => "Retrying connection…",
    "No se cambió el color de la LCD: {}. Reconectando…" => "Could not change the LCD color: {}. Reconnecting…",
    "No se envió la imagen: {}. Reconectando…" => "Could not send the image: {}. Reconnecting…",
    "No se cambió la iluminación del teclado: {}" => "Could not change keyboard lighting: {}",
    "La LCD volvió al control predeterminado del equipo." => "The LCD returned to the computer's default control.",
    "La barra dejó de aceptar el modo de software: {}. Reconectando…" => "The bar stopped accepting software mode: {}. Reconnecting…",
    "Se perdió la conexión con la barra: {}. Reconectando…" => "The connection to the bar was lost: {}. Reconnecting…",
    "Windows no pudo iniciar la escucha física de las teclas S." => "Windows could not start the physical S key listener.",
    "Windows no pudo abrir la escucha física de las teclas S." => "Windows could not open the physical S key listener.",
    "Windows no permitió escuchar los botones físicos de la barra." => "Windows did not allow listening to the bar's physical buttons.",
    "Escucha física lista. Probá S1–S10 y el efecto Reactiva." => "Physical listener ready. Try S1–S10 and the Reactive effect.",
    "Página {} de {}" => "Page {} of {}",
    "{} → {}" => "{} → {}",
    "No se pudo cambiar el modo: {}" => "Could not change the mode: {}",
    "{} → aplicación abierta." => "{} → app opened.",
    "{} → pantalla bloqueada." => "{} → screen locked.",
    "{} → suspendiendo el equipo…" => "{} → suspending the computer…",
    "{} → captura de pantalla abierta." => "{} → screenshot opened.",
    "{} está configurada sin acción." => "{} is configured with no action.",
    "Teclas guardadas en {}." => "Keys saved to {}.",
    "No se pudieron guardar las asignaciones: {}" => "Could not save assignments: {}",
    "La imagen no contiene cuadros para mostrar." => "The image contains no frames to display.",
    "Perfil LCD ({} páginas) guardado en {}; enviando a la pantalla…" => "LCD profile ({} pages) saved to {}; sending to the display…",
    "Color #{} aplicado en la LCD." => "Color #{} applied to the LCD.",
    "Imagen aplicada en la LCD." => "Image applied to the LCD.",
    "Perfil LCD guardado en {}; la barra no está conectada y se enviará al reconectar." => "LCD profile saved to {}; the bar is not connected and it will be sent after reconnecting.",
    "No se pudo guardar el perfil LCD: {}" => "Could not save the LCD profile: {}",
    "Teclado apagado; se guarda en un instante." => "Keyboard off; settings will be saved in a moment.",
    "Teclado: {}; se envía y se guarda en un instante." => "Keyboard: {}; it will be sent and saved in a moment.",
    "Voyager Control sigue en segundo plano. Reabrí desde el icono del sistema." => "Voyager Control is still running in the background. Reopen it from the system tray icon.",
    "Cambios del perfil LCD descartados." => "LCD profile changes discarded.",
    "Cambios descartados; colores anteriores restaurados." => "Changes discarded; previous colors restored.",
    "Cambios descartados; se conservaron las asignaciones guardadas." => "Changes discarded; saved assignments were kept.",
    "Modo cambiado a {}." => "Mode changed to {}.",
    "Color #{} en esta página; guardá el perfil LCD para enviarlo." => "Color #{} on this page; save the LCD profile to send it.",
    "Color de flecha izquierda #{} aplicado y guardado." => "Left arrow color #{} applied and saved.",
    "Color de flecha derecha #{} aplicado y guardado." => "Right arrow color #{} applied and saved.",
    "Color de flecha izquierda #{} guardado; se aplicará al conectar la barra." => "Left arrow color #{} saved; it will be applied when the bar connects.",
    "Color de flecha derecha #{} guardado; se aplicará al conectar la barra." => "Right arrow color #{} saved; it will be applied when the bar connects.",
    "No se pudieron guardar las preferencias: {}" => "Could not save preferences: {}",
    "No se pudo capturar Predeterminado: {}" => "Could not capture Default: {}",
    "No se pudo preparar el perfil desde cero: {}" => "Could not prepare the blank profile: {}",
    "Perfil {} creado desde cero, pero Predeterminado no quedó para el inicio: {}" => "Profile {} created from scratch, but Default was not set as the startup profile: {}",
    "Perfil {} creado desde cero. Tu configuración quedó como Predeterminado." => "Profile {} created from scratch. Your configuration became Default.",
    "Elegí un perfil para actualizar." => "Choose a profile to update.",
    "No se pudo capturar el perfil: {}" => "Could not capture the profile: {}",
    "Perfil actualizado con el estado actual." => "Profile updated with the current state.",
    "Perfil eliminado." => "Profile deleted.",
    "Perfil de inicio actualizado." => "Startup profile updated.",
    "El perfil tiene teclas inválidas: {}" => "The profile has invalid keys: {}",
    "El perfil tiene aplicaciones inválidas: {}" => "The profile has invalid apps: {}",
    "El perfil tiene acciones inválidas: {}" => "The profile has invalid actions: {}",
    "El perfil LCD está dañado: {}" => "The LCD profile is damaged: {}",
    "El perfil tiene ajustes de teclado inválidos." => "The profile has invalid keyboard settings.",
    "Perfil {} aplicado parcialmente; no se pudo cambiar el modo: {}." => "Profile {} applied partially; the mode could not be changed: {}.",
    "Perfil {} aplicado." => "Profile {} applied.",
    "No se pudo abrir la imagen: {}" => "Could not open the image: {}",
    "No se pudo identificar la imagen: {}" => "Could not identify the image: {}",
    "Formato de imagen no válido: {}" => "Invalid image format: {}",
    "No se pudo iniciar GDI+ para leer el GIF ({})." => "Could not start GDI+ to read the GIF ({}).",
    "Este equipo no es una Voyager a1600." => "This computer is not a Voyager a1600.",
    "Falta el módulo acpi_call. Instalalo (acpi-call-dkms) y volvé a abrir la app." => "The acpi_call module is missing. Install it (acpi-call-dkms) and reopen the app.",
    "Faltan los permisos. Instalá el .deb o ejecutá la AppImage con sudo y --setup." => "Permissions are missing. Install the .deb or run the AppImage with sudo and --setup.",
    "Linux no autorizó el control de energía y modos." => "Linux did not authorize power and mode control.",
    "Linux no permite limitar este procesador (falta cpufreq)." => "Linux cannot limit this processor (cpufreq is missing).",
    "Linux no permite desactivar el boost de este procesador." => "Linux cannot turn off boost on this processor.",
    "Linux no aceptó el límite del procesador." => "Linux did not accept the processor limit.",
    "Linux no pudo bloquear la pantalla." => "Linux could not lock the screen.",
    "Linux no pudo suspender el equipo." => "Linux could not suspend the computer.",
    "Linux no pudo iniciar la captura de pantalla." => "Linux could not start the screenshot.",
    "Linux no pudo cambiar el volumen." => "Linux could not change the volume.",
    "No hay un reproductor abierto que Linux pueda controlar." => "There is no open player that Linux can control.",
    "Escucha física lista. Probá las teclas S1–S10." => "Physical listener ready. Try the S1–S10 keys.",
    "Linux no dio acceso a las teclas S. Instalá el .deb o ejecutá la AppImage con sudo y --setup." => "Linux denied access to the S keys. Install the .deb or run the AppImage with sudo and --setup.",
    "Linux no pudo abrir la escucha física de las teclas S." => "Linux could not open the physical S key listener.",
    "Linux no encontró la barra de teclas S." => "Linux did not find the S key bar.",
    "Aplicaciones y archivos" => "Applications and files",
    "firefox, /ruta/app, /carpeta o https://sitio" => "firefox, /path/app, /folder or https://site",
    "Instalá zenity o kdialog para elegir archivos, o escribí la ruta." => "Install zenity or kdialog to choose files, or type the path.",
    "No se pudo abrir el GIF ({})." => "Could not open the GIF ({}).",
    "Windows no pudo abrir el GIF ({})." => "Windows could not open the GIF ({}).",
    "El GIF tiene dimensiones no válidas." => "The GIF has invalid dimensions.",
    "No se pudieron consultar los cuadros del GIF." => "Could not query the GIF frames.",
    "No se pudo leer la secuencia del GIF." => "Could not read the GIF sequence.",
    "No se pudo contar los cuadros del GIF." => "Could not count the GIF frames.",
    "El GIF debe tener entre 1 y 300 cuadros." => "The GIF must contain between 1 and 300 frames.",
    "No se encontró la barra CORSAIR 1B1C:0D02." => "Could not find the CORSAIR 1B1C:0D02 bar.",
    "La colección HID no coincide con la barra esperada." => "The HID collection does not match the expected bar.",
    "No se abrió la barra: {}" => "Could not open the bar: {}",
    "No se leyó la LCD: {}" => "Could not read the LCD: {}",
    "La LCD reportó un tamaño inesperado: {} × {}." => "The LCD reported an unexpected size: {} × {}.",
    "No se activó la barra S: {}" => "Could not activate the S bar: {}",
    "No se encontró el teclado CORSAIR 1B1C:1BD0." => "Could not find the CORSAIR 1B1C:1BD0 keyboard.",
    "No se abrió el teclado: {}" => "Could not open the keyboard: {}",
    "La barra está desconectada; no se envió esa acción." => "The bar is disconnected; that action was not sent.",
    "el nombre Predeterminado está reservado" => "the Default name is reserved",
    "Escribí un nombre para el perfil." => "Enter a name for the profile.",
    "No se pudo iniciar Voyager Control:" => "Could not start Voyager Control:",
    "La ruta de aplicación supera los 4096 bytes" => "The application path exceeds 4096 bytes",
    "Las rutas de aplicaciones guardadas están dañadas" => "The saved application paths are damaged",
    "Las rutas de aplicaciones guardadas están incompletas" => "The saved application paths are incomplete",
    "Una ruta de aplicación supera el límite permitido" => "An application path exceeds the allowed limit",
    "Una ruta de aplicación está incompleta" => "An application path is incomplete",
    "Una ruta de aplicación no es UTF-8" => "An application path is not UTF-8",
    "Los datos de acciones están incompletos" => "The action data is incomplete",
    "Un texto de acción supera el límite permitido" => "An action text exceeds the allowed limit",
    "Un texto de acción está incompleto" => "An action text is incomplete",
    "Un texto de acción no es UTF-8 válido" => "An action text is not valid UTF-8",
    "Los datos de acciones avanzadas están dañados" => "The advanced action data is damaged",
    "El perfil LCD no tiene páginas" => "The LCD profile has no pages",
    "El perfil LCD admite hasta {} páginas" => "The LCD profile supports up to {} pages",
    "La rotación debe estar entre {} y {} segundos" => "Rotation must be between {} and {} seconds",
    "Una página tiene widgets o imagen no válidos" => "A page has invalid widgets or an invalid image",
    "El perfil LCD está dañado o pertenece a otra versión" => "The LCD profile is damaged or belongs to another version",
    "El widget guardado no es válido" => "The saved widget is invalid",
    "La posición guardada del widget no es válida" => "The saved widget position is invalid",
    "La ruta guardada en el perfil LCD está dañada" => "The path saved in the LCD profile is damaged",
    "El perfil LCD tiene un número de páginas no válido" => "The LCD profile has an invalid page count",
    "El estado de rotación del perfil LCD no es válido" => "The LCD profile rotation state is invalid",
    "Los segundos de rotación del perfil LCD no son válidos" => "The LCD profile rotation seconds are invalid",
    "Una página del perfil LCD tiene demasiados widgets" => "An LCD profile page has too many widgets",
    "Un widget del perfil LCD tiene opciones no válidas" => "An LCD profile widget has invalid options",
    "El texto de un widget del perfil LCD no es válido" => "An LCD profile widget's text is invalid",
    "Un widget del perfil LCD no es válido" => "An LCD profile widget is invalid",
    "El perfil LCD está dañado" => "The LCD profile is damaged",
    "El perfil LCD está dañado o incompleto" => "The LCD profile is damaged or incomplete",
    "El mapa está dañado; vuelve a configurar las asignaciones S1–S10" => "The map is damaged; reconfigure the S1–S10 assignments",
    "La asignación S{} está dañada" => "The S{} assignment is damaged",
    "Acción multimedia desconocida" => "Unknown media action",
    "Las acciones multimedia solo están disponibles en Windows" => "Media actions are only available on Windows",
    "Bloquear pantalla solo está disponible en Windows" => "Lock screen is only available on Windows",
    "Suspender solo está disponible en Windows" => "Suspend is only available on Windows",
    "Captura de pantalla solo está disponible en Windows" => "Screenshot is only available on Windows",
    "Elegí una aplicación para esta tecla S." => "Choose an app for this S key.",
    "Abrir aplicaciones solo está disponible en Windows" => "Opening apps is only available on Windows",
    "Opción inválida; usa 0, 1, 2 o 3" => "Invalid option; use 0, 1, 2 or 3",
    "Modo inválido. Usa quiet, balanced o extreme" => "Invalid mode. Use quiet, balanced or extreme",
    "Modo actual desconocido (0x{}); no se cambiará" => "Unknown current mode (0x{}); it will not be changed",
    "El controlador no confirmó el cambio: pedido {}, leído {}" => "The driver did not confirm the change: requested {}, read {}",
    "El controlador no confirmó la restauración: pedido {}, leído {}" => "The driver did not confirm the restoration: requested {}, read {}",
    "Esta aplicación solo funciona en Windows" => "This app only works on Windows",
    "La zona térmica EC informó una lectura fuera de rango ({})" => "The EC thermal zone reported an out-of-range reading ({})",
    "PowerShell terminó con error: {}" => "PowerShell finished with an error: {}",
    "No se encontró la carpeta APPDATA" => "Could not find the APPDATA folder",
    "Apariencia, idioma e inicio" => "Appearance, language and startup",
    "Cerrar" => "Close",
    "HOLA" => "HELLO",
    "Color personalizado" => "Custom color",
    "Formato de 12 horas: 08:14" => "12-hour format: 08:14",
    "C:\\ruta\\app.exe, C:\\carpeta o https://sitio" => "C:\\path\\app.exe, C:\\folder or https://site",
    "La gráfica ocupa toda la pantalla; dejála sola en su página. El historial se junta mientras la app está abierta." => "The chart fills the screen; keep it alone on its page. History is collected while the app is open.",
    "Es el sensor de zona EC, no la temperatura del paquete de CPU; usá --thermal para compararla con las zonas del sistema." => "This is the EC thermal-zone sensor, not the CPU package temperature; use --thermal to compare it with the system zones.",
    "Predeterminado" => "Default",
    "No se pudieron guardar los perfiles: {}" => "Could not save the profiles: {}",
    "No se pudo leer el cuadro {} del GIF." => "Could not read GIF frame {}.",
    "No se pudo preparar el cuadro {} del GIF." => "Could not prepare GIF frame {}.",
    "No se pudo convertir el cuadro {} del GIF." => "Could not convert GIF frame {}.",
    "No se pudo iniciar Voyager Control:\n{}" => "Could not start Voyager Control:\n{}",
    "{}. No se pudieron leer las asignaciones: {}" => "{}. Could not read the assignments: {}",
    "{}. Mapa fijo S1–S10 activo, pero no se pudo guardar: {}" => "{}. Fixed S1–S10 map enabled, but it could not be saved: {}",
    "{}. Perfil LCD: {}" => "{}. LCD profile: {}",
    "{}. Aplicaciones: {}" => "{}. Applications: {}",
    "{}. Acciones avanzadas: {}" => "{}. Advanced actions: {}",
    "{}. Modo del perfil: {}" => "{}. Profile mode: {}",
    "{}. No se pudo crear el perfil inicial: {}" => "{}. Could not create the initial profile: {}",
    "{}. {}" => "{}. {}",
    "{} Reintentando conexión…" => "{} Retrying connection…",
    "S{} → {}" => "S{} → {}",
    "{} · #{} · {} %" => "{} · #{} · {} %",
    "Linux no pudo abrir {}." => "Linux could not open {}.",
    "Windows no pudo abrir {}." => "Windows could not open {}.",
    "El color debe tener el formato #RRGGBB." => "The color must use the #RRGGBB format.",
    "No se pudo verificar el cambio de modo; se restaurará el anterior." => "Could not verify the mode change; the previous mode will be restored.",
    "No se pudo restaurar el modo anterior: {}" => "Could not restore the previous mode: {}",
    "Se esperaba una respuesta Corsair de {} bytes, pero llegaron {}." => "Expected a Corsair response of {} bytes, but received {}.",
    "No se pudo ejecutar PowerShell: {}" => "Could not run PowerShell: {}",
    "respuesta IOCTL incompleta: {} bytes" => "incomplete IOCTL response: {} bytes",
    "El archivo no es un BMP válido." => "The file is not a valid BMP.",
    "El informe del dispositivo está incompleto." => "The device report is incomplete.",
    "No se pudo obtener el estado de la barra: {}" => "Could not get the bar status: {}",
    "No se pudo cerrar el dispositivo: {}" => "Could not close the device: {}",
    "La operación falló: {}" => "The operation failed: {}",
    "La restauración del modo falló: {}" => "Restoring the mode failed: {}",
    "La imagen no es BMP válido: {}" => "The image is not a valid BMP: {}",
}

fn translate_dynamic(text: &str) -> Option<String> {
    translate_dynamic_inner(text, 0)
}

fn translate_dynamic_inner<'a>(text: &'a str, depth: u8) -> Option<String> {
    if let Some(translated) = translation(text) {
        return Some(translated.to_owned());
    }
    if let Some(without_period) = text.strip_suffix('.')
        && let Some(translated) = translation(without_period)
    {
        return Some(format!("{translated}."));
    }
    let mut best: Option<(&str, &str, Vec<&'a str>, usize)> = None;
    for &(template, english) in TRANSLATIONS {
        if !template.contains("{}") {
            continue;
        }
        let Some(captures) = match_template(text, template) else {
            continue;
        };
        if best
            .as_ref()
            .is_none_or(|(_, _, _, best_length)| template.len() > *best_length)
        {
            best = Some((template, english, captures, template.len()));
        }
    }
    let (template, english, captures, _) = best?;
    let mask = dynamic_capture_mask(template);
    let captures: Vec<String> = captures
        .into_iter()
        .enumerate()
        .map(|(index, capture)| {
            if mask & (1 << index) != 0 && depth < 4 {
                translate_dynamic_inner(capture, depth + 1).unwrap_or_else(|| capture.to_owned())
            } else {
                capture.to_owned()
            }
        })
        .collect();
    Some(fill_template(english, &captures))
}

fn match_template<'a>(text: &'a str, template: &str) -> Option<Vec<&'a str>> {
    let parts: Vec<&str> = template.split("{}").collect();
    let prefix = parts.first()?;
    if !text.starts_with(prefix) {
        return None;
    }
    let mut rest = &text[prefix.len()..];
    let mut captures = Vec::new();
    for (index, literal) in parts.iter().enumerate().skip(1) {
        if literal.is_empty() {
            captures.push(rest);
            rest = "";
        } else {
            let position = if index + 1 == parts.len() {
                rest.rfind(literal)?
            } else {
                rest.find(literal)?
            };
            captures.push(&rest[..position]);
            rest = &rest[position + literal.len()..];
        }
    }
    (rest.is_empty()).then_some(captures)
}

fn fill_template(template: &str, captures: &[String]) -> String {
    let mut result = template.to_owned();
    let mut captures = captures.iter();
    while result.contains("{}") {
        let Some(capture) = captures.next() else {
            break;
        };
        result = result.replacen("{}", capture, 1);
    }
    result
}

fn dynamic_capture_mask(template: &str) -> u32 {
    if template.starts_with("{}. ") {
        return 0b11;
    }
    if matches!(
        template,
        "Modo cambiado a {}."
            | "S{} → {}"
            | "{} → {}"
            | "Teclado: {}; se envía y se guarda en un instante."
            | "{} agregado a esta página; guardá el perfil LCD."
    ) {
        return if template == "{} → {}" || template == "S{} → {}" {
            0b10
        } else {
            0b01
        };
    }
    if template == "Barra y LCD conectadas, LCD {} × {}, {}" {
        return 0b100;
    }
    if template.starts_with("{} Reintentando conexión…") {
        return 0b01;
    }

    let captures_an_error = template.starts_with("No se pudo")
        || template.starts_with("No se pudieron")
        || template.starts_with("Windows no pudo")
        || template.starts_with("Linux no pudo")
        || template.contains("falló: {}")
        || template.contains("error: {}")
        || template.starts_with("La operación falló")
        || template.starts_with("La restauración del modo falló")
        || template.starts_with("La imagen no es BMP válido");
    if captures_an_error {
        let capture_count = template.matches("{}").count();
        return 1 << capture_count.saturating_sub(1);
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn language_defaults_to_spanish_and_has_native_labels() {
        assert_eq!(Language::default(), Language::Spanish);
        assert_eq!(Language::Spanish.native_label(), "Español");
        assert_eq!(Language::English.native_label(), "English");
        assert_eq!(Language::from_u8(0), Some(Language::Spanish));
        assert_eq!(Language::from_u8(1), Some(Language::English));
        assert_eq!(Language::from_u8(2), None);
    }

    #[test]
    fn representative_translations_and_fallback() {
        let english = Language::English;
        assert_eq!(english.tr("Guardar teclas"), "Save keys");
        assert_eq!(english.tr("Teclado"), "Keyboard");
        assert_eq!(english.tr("Perfil activo"), "Active profile");
        assert_eq!(english.tr("Reactiva"), "Reactive");
        assert_eq!(
            english.tr("Texto creado por el usuario"),
            "Texto creado por el usuario"
        );
        assert_eq!(Language::Spanish.tr("Guardar teclas"), "Guardar teclas");
        assert_eq!(
            english.tr_args("Página {} de {}", &["2", "3"]),
            "Page 2 of 3"
        );
    }

    #[test]
    fn dynamic_status_preserves_profile_names_and_paths() {
        let english = Language::English;
        assert_eq!(
            english.tr_dynamic("Perfil Trabajo aplicado."),
            "Profile Trabajo applied."
        );
        assert_eq!(
            english.tr_dynamic("Teclas guardadas en C:\\Juegos\\app.exe."),
            "Keys saved to C:\\Juegos\\app.exe."
        );
        assert_eq!(
            english.tr_dynamic("Modo cambiado a Silencioso."),
            "Mode changed to Quiet."
        );
        assert_eq!(english.tr_dynamic("S1 → Silencioso"), "S1 → Quiet");
        assert_eq!(
            english.tr_dynamic("Reloj agregado a esta página; guardá el perfil LCD."),
            "Clock added to this page; save the LCD profile."
        );
        assert_eq!(
            english.tr_dynamic("No se pudo guardar el perfil LCD: El perfil LCD está dañado."),
            "Could not save the LCD profile: The LCD profile is damaged."
        );
        assert_eq!(english.tr_dynamic("Aplicar Teclado"), "Apply Teclado");
        assert_eq!(
            english.tr_dynamic("Perfil Teclado aplicado."),
            "Profile Teclado applied."
        );
        assert_eq!(
            Language::Spanish.tr_dynamic("Guardar teclas"),
            "Guardar teclas"
        );
    }
}
