---
id: colors-and-threads
title: Colores e hilos
group: production
keywords: color, hilo, carta, marca, madeira, isacord, sulky, combinación de colores, fondo, color de la tela, paleta, ajustar, cambiar color, rueda, complementario, rotar, separar hilo, quitar sin usar, importar carta, gpl, csv, consumo de hilo, bobina, coste, cono
---
# Colores e hilos

## El panel Hilos

**Color > Hilos** muestra el panel Hilos.

- **Hilos del diseño** lista los hilos del diseño. Haga clic en el color de
  un hilo para cambiarlo. Haga clic en su nombre para que sea el hilo de
  los objetos nuevos.
- **Tipo** y **Grosor** son para el hilo actual. El tipo (poliéster,
  rayón, algodón, metálico, lana o acrílico, brilla en la oscuridad)
  define cómo toma la luz el hilo en el aspecto de hilo 3D; las puntadas
  no cambian. El grosor es el número del grueso del hilo: 40 es el grosor
  habitual, y un número mayor es un hilo más fino. Las vistas muestran un
  hilo más fino o más grueso. La densidad de los objetos es para un hilo
  de grosor 40: para otro grosor, una nota le indica el espaciado que
  debe usar.
- **Parte** es lo que borda el hilo actual, por ejemplo "hojas". El panel
  Secuencia, la hoja de trabajo y la hoja de aprobación muestran el
  nombre. Es el mismo en todas las combinaciones de colores.
- Para dar otro hilo a un objeto, seleccione el objeto y haga clic en el
  hilo. O haga clic en el color en Propiedades del objeto o en el panel
  Secuencia: se abre un cuadro con los hilos del diseño, una búsqueda en su
  carta de hilos y un color libre. El **+** después de los hilos abre el
  mismo cuadro para añadir un hilo.
- **Añadir hilo** añade un hilo.
- **Quitar sin usar** quita los hilos que ningún objeto usa.
- **Rotar colores**: cada hilo usado toma el color del siguiente. Repítalo
  para probar más combinaciones.
- **Separar hilo**: da a la selección su propio hilo, para que su color
  pueda cambiar solo.

## Cartas de hilos

Una carta de hilos es la lista de colores de una marca de hilo. El
programa tiene las cartas de 75 marcas y tipos de hilo (Brother, Madeira,
Isacord, Sulky, Robison-Anton, Gunold, Marathon, Floriani y más).

- Seleccione una carta en **Color > Carta de hilos**, o en el panel Hilos.
- **Buscar** encuentra un hilo por su nombre o su código.
- Haga clic en un hilo de la carta para dar su color, su nombre y su tipo
  al hilo actual. **Ctrl+clic** lo añade como hilo nuevo. Una carta cuyo
  nombre indica el tipo de su hilo (por ejemplo Rayon o Polyester) da ese
  tipo; otra carta da poliéster.
- **Ajustar a la carta** da a cada hilo usado el color más cercano de la
  carta.
- **Importar carta** lee una carta de una paleta de GIMP (`.gpl`) o de un
  archivo CSV (`code,name,#rrggbb`). La carta se conserva para el próximo
  inicio. Si ya hay una carta con su nombre, la nueva recibe un número, y
  usted conserva las dos.

Imagen a diseño puede tomar sus colores de la carta: vea [Imágenes e
Imagen a diseño](pictures).

### Sus propias cartas

**Color > Cartas de hilos** crea una carta con los hilos del diseño
(**Nuevo**) o a partir de otra carta (**Copiar**). En su carta puede
cambiar el nombre, el tipo, el grosor y cada hilo, y añadir los hilos del
diseño. **Exportar** escribe una carta en un archivo CSV (todos los
valores) o en una paleta de GIMP (nombres, códigos y colores). Las cartas
del programa no cambian, y un cambio de una carta no cambia los hilos de un
diseño.

## Combinaciones de colores

Una combinación de colores es un conjunto de colores para el diseño. Cree
más combinaciones para bordar el mismo diseño en otros colores, por
ejemplo para telas de otros colores.

- **Combinación de colores nueva** crea una copia de los colores actuales,
  para cambiarla.
- **Actual** (pestaña Color) o un clic en el panel Hilos muestra una
  combinación.
- **Eliminar combinación de colores** borra la combinación actual. Las
  flechas del panel Hilos cambian el orden de las combinaciones.
- El color de la tela forma parte de la combinación.

Exportar y Producir diseño escriben la combinación actual.

## El color de la tela

**Color > Color de la tela** define el **Fondo**: el color de la tela
dentro del bastidor. El lienzo, el aspecto del hilo y las imágenes
muestran la tela en ese color. **Sin fondo** lo quita. El aspecto del hilo
en 3D muestra la superficie de la tela del diseño (Bastidor > Tela) en ese
color. **Segundo color** (en el panel Hilos, bajo **Fondo**) da a la tela
dos colores: los hilos claros de un denim, o la segunda fibra de una tela
jaspeada. **Ninguno** le devuelve un solo color. **Ver > Tela** también
tiene el **Fondo**, con el comando **Tela**.

**Imágenes de telas** (junto al fondo) pone una foto de su tela detrás del
diseño: **Añadir imagen…**, defina el ancho real de la tela de la foto y
active **Detrás del diseño** en ella. Está en el archivo del proyecto, y
cada combinación de colores puede tener la suya. Un color de fondo nuevo la
reemplaza, y **Sin tela detrás del diseño** recupera el color de antes.

## La rueda de colores

Abra **Rueda de colores** en el panel Hilos. Muestra los colores del
diseño en una rueda. Haga clic en un punto para que sea el hilo actual.
Bajo la rueda hay colores que combinan con el hilo actual (el color
opuesto, los colores vecinos y otros), como hilos de la carta. Haga clic
en uno para usarlo en el hilo actual; Ctrl+clic lo añade como hilo nuevo.

## Cuánto hilo usa un diseño

La **Información del diseño** muestra el hilo superior de cada color y el
hilo de bobina del diseño. La hoja de trabajo también los muestra. Los
números son una estimación a partir de las puntadas y del grosor de la
tela del diseño (Bastidor > Tela). La tensión, el hilo y la tela los
cambian.

Para ver el coste del hilo, defina en **Opciones** la longitud y el precio
de un cono y de una bobina, y la moneda. Un precio de 0 no muestra coste.

La estimación supone que el hilo de bobina se ve en el 40 % del revés de
una columna de satén. Si sus pruebas muestran otra parte, ajuste **Hilo de
bobina en el revés** para la tela (**Bastidor > Tela**) o para la máquina
(**Bastidor > Ajustes de la máquina**). El valor de la tela va primero.

## Consejos

- Formatos como DST no tienen colores. La máquina muestra sus propios
  colores. **Producir diseño** puede escribir archivos de colores de hilo
  junto al archivo de máquina. Vea [Archivos y salida](files-and-output).
- Mantenga juntos los objetos de un color en el orden de bordado, para que
  la máquina cambie el hilo menos veces. Vea [Organizar y el orden de
  bordado](arranging).
