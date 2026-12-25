# Primera prueba en la Voyager a1600 con Linux

Usá Ubuntu 24.04. Si arrancás desde un USB sin instalar, creá el USB con almacenamiento persistente: si no, todo se pierde al reiniciar.

## 1. Compilar e instalar

```sh
sudo apt install git
git clone https://github.com/poncho-ajmv/voyager-control.git
cd voyager-control
bash packaging/linux/dev.sh
```

El mismo comando sirve después de cada cambio. Si solo querés probar la app, alcanza con instalar el `.deb` de [Releases](https://github.com/poncho-ajmv/voyager-control/releases).

## 2. Revisar el informe antes de abrir la app

Mirá `dist/report.txt`. No cambia nada del equipo.

- La barra es `00001B1C:00000D02` y el teclado `00001B1C:00001BD0`. La barra y la interfaz 1 del teclado deben decir `read and write allowed`.
- Es normal que las otras interfaces del teclado digan `Permission denied`: por ahí pasan las teclas que escribís.
- En `[control]`, `pkexec`, `usr/bin/voyager-control`, las reglas de `usr/lib/udev` y la política tienen que decir `present`. Las rutas `usr/local` y `etc/udev` son de la AppImage y con el `.deb` dicen `missing`.
- `proc/acpi/call` puede decir `missing` hasta abrir la app, que carga el módulo.

## 3. Probar en este orden

Va de lo más seguro a lo más delicado. Anotá en qué paso falla.

1. La ventana abre y el icono aparece en la bandeja.
2. La LCD muestra un color, después una imagen y después un GIF.
3. El teclado cambia de color y el efecto animado va parejo.
4. Cada tecla S y las dos flechas hacen su acción.
5. Los sensores muestran CPU, memoria, GPU y temperatura.
6. Modos Silencioso, Equilibrado y Extremo: tiene que cambiar el ruido de los ventiladores.
7. Modos Enfriamiento y Chill: la CPU baja de velocidad y, al salir del modo, la recupera.
8. Suspender y volver: la barra se reconecta.
9. Cerrar la app desde la bandeja: la LCD vuelve a su pantalla normal.

## 4. Si algo falla

| Síntoma | Qué revisar |
| :--- | :--- |
| No detecta la barra o el teclado | Reiniciá una vez para que se apliquen los permisos y volvé a sacar el informe |
| Los modos no cambian | `sudo modprobe acpi_call`. Si dice `Key was rejected by service`, falta firmar el módulo por Secure Boot |
| Las luces andan, pero el efecto Reactivo no | Es opcional: ver la tabla de Linux en el [README](../../README.es.md) |
| La ventana no se oculta | El escritorio no tiene iconos de bandeja, y es a propósito |

Para guardar un informe nuevo y los mensajes de la app:

```sh
voyager-control --report > informe.txt
voyager-control 2>&1 | tee mensajes.txt
```
