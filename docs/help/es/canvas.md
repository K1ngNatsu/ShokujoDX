---
id: canvas
title: El lienzo y la selección
group: design
keywords: acoplar, acoplada, ventana de comando, esquina, lienzo, zoom, desplazar, mover, vista, seleccionar, selección, cruce, cuadro, lazo, empujar, flecha, tiradores, escalar, ocultar, cuadrícula, guías, reglas, marcador de regla, línea de construcción, punto de construcción, discontinua, bloquear guía, color de guía, intersección, ajustar, medir, vistas, vista dividida, vista general, otro diseño, comparar, lado a lado, paneles, modo oscuro, dos diseños, ambos diseños, copiar a otro diseño, mover a otro diseño, arrastrar a una pestaña
---
# El lienzo y la selección

El lienzo muestra el bastidor y el diseño. La parte superior del lienzo es
la parte trasera de la máquina.

## Zoom y desplazamiento

- Gire la rueda del ratón para hacer zoom en el puntero.
- Arrastre con el botón central o el derecho del ratón para mover la
  vista. En un borde del lienzo, el puntero pasa al otro lado y la vista
  sigue moviéndose (**Desplazamiento sin fin** en Opciones). En Linux
  con Wayland, el puntero se detiene en el borde y la vista sigue
  moviéndose con el ratón.
- Haga doble clic con la rueda del ratón para ver todo el diseño, tan
  grande como quepa (**Ver > Zoom al diseño**).
- Pulse [Inicio](key:ZoomExtents) para ver el bastidor y todo el diseño (**Ver > Zoom a
  la extensión**).
- **+** y **-** acercan y alejan (**Ver > Acercar**, **Alejar**). Opciones
  define el paso del zoom.
- **Ver > Zoom** tiene también **Zoom 100 %** (el tamaño real; calibre la
  pantalla en Opciones), **Zoom al bastidor**, **Zoom a la selección**, la
  herramienta **Zoom** (arrastre un cuadro), una lista de factores de zoom,
  y ½× y 2×.
- **Vista anterior** vuelve a la vista de antes del último zoom.

## Más vistas

- **Ver > Vista general** muestra una ventana pequeña con todo el diseño.
  Arrastre en ella para mover la vista.
- **Ver > Zoom > Vistas** tiene:
  - **Vista dividida**: una segunda vista junto a la primera, con su propio
    zoom y su aspecto de hilo. Úsela para ver el tamaño real y un detalle
    a la vez.
  - **Vista nueva**: hasta tres vistas más del diseño.
  - **Otro diseño**: otro diseño abierto junto a este (vea más abajo).

## Dos diseños lado a lado

**Ver > Zoom > Vistas > Otro diseño** muestra un segundo diseño abierto, y puede
trabajar en los dos. El mismo comando, o la × sobre una vista, vuelve a una
sola vista.

- El diseño activo tiene un marco de color, un lápiz y su nombre en negrita.
  Los paneles, las ventanas, las teclas y Deshacer actúan solo sobre este
  diseño.
- Haga clic en la otra vista para activar su diseño. Este primer clic no hace
  nada más, pero arrastrar un objeto funciona enseguida. La rueda del ratón
  hace zoom en la vista que está bajo el puntero.
- Cada vista tiene su propio zoom, sus opciones de vista y su reproductor de
  puntadas, y cada diseño su propio bastidor y su máquina. La lista sobre una
  vista muestra allí otro diseño abierto. Para dos vistas de un diseño, use
  **Vista nueva**.
- Arrastre objetos a la otra vista: se **copian** allí. Mantenga **Mayús**
  para **moverlos**. Una marca junto al puntero dice qué ocurre. En una
  pantalla táctil, unos botones preguntan después de soltar. **Esc** termina
  el arrastre. Si los suelta fuera de las vistas, vuelven a su lugar.
- Arrastre objetos a la pestaña de un diseño: llegan allí al mismo lugar,
  también cuando solo se ve un diseño.
- Las copias conservan su tamaño, y sus colores de hilo van con ellas. Como
  al pegar, el enlace con un boceto y las formas originales de un aplique no
  van con ellas. El
  arrastre es un paso de deshacer en cada diseño que cambia. Para anular un
  movimiento, use Deshacer en los dos diseños.
- En una pantalla alta, una vista está encima de la otra. En una pantalla
  pequeña, cada vista es una pestaña. Arrastre la línea entre las vistas para
  cambiar su tamaño.

## Seleccionar objetos

- Haga clic en un objeto para seleccionarlo. **Ctrl+clic** añade o quita
  un objeto. **Mayús+clic** selecciona todos los objetos entre dos objetos
  del orden de bordado.
- Arrastre un cuadro hacia la **derecha**: selecciona los objetos que
  están del todo dentro del cuadro. Arrastre un cuadro hacia la
  **izquierda**: selecciona los objetos que toca.
- [Tab](key:SelectNext) y [Mayús+Tab](key:SelectPrev) seleccionan el objeto siguiente y el anterior
  del orden de bordado.
- [Ctrl+A](key:SelectAll) selecciona todos los objetos.
- **Lazo**, **Selección poligonal** y **Selección por línea** (Digitalizar
  > Seleccionar) seleccionan con una línea que usted dibuja: los objetos
  dentro de una línea a mano alzada, dentro de un polígono, o los objetos
  que cruza una línea.
- **Editar > Seleccionar** selecciona **Por color** o **Por tipo**, y **En
  el cursor de puntada**.
- Un clic en un objeto de un grupo selecciona todo el grupo.

## Mover y cambiar la selección

- Arrastre la selección para moverla. Los tiradores de las esquinas la
  escalan; el tirador redondo la gira. Al escalar, el centro se queda en su
  sitio (la pequeña cruz); **Propiedades del objeto > Posición y tamaño >
  Escalar desde** define otro punto. **Alt** mientras arrastra un tirador:
  desde el lado opuesto.
- Escriba la posición (**X**, **Y**) y el tamaño (**W**, **H**) en la barra
  bajo la cinta. El candado conserva las proporciones.
- Haga doble clic en un relleno, un satén o una línea para cambiar sus nodos
  (la herramienta Remodelar); **Esc** vuelve atrás. Haga doble clic en unas
  letras para cambiar el texto.
- Las teclas de flecha mueven un poco la selección. **Mayús** y una tecla
  de flecha la mueven más. Opciones define las distancias.
- **Propiedades del objeto > Posición y tamaño** define el lugar, el ancho
  y el alto como números. **Mantener proporciones** conserva la forma.
  **Inclinar** inclina la selección: ↔ mueve el borde superior a la
  derecha, ↕ mueve el lado derecho hacia abajo (grados).
- [H](key:MirrorH) y [V](key:MirrorV) reflejan la selección; [Ctrl+R](key:RotateCw) la gira 90°. Vea
  [Organizar y el orden de bordado](arranging) para todas las formas de
  girar, alinear y copiar.
- Haga clic derecho en la selección para un menú con los comandos de
  editar y organizar.

## Ocultar y mostrar

- [Alt+V](key:HideSelected) oculta en pantalla los objetos seleccionados, para ver lo que
  hay debajo. Se siguen bordando. [Alt+V](key:HideSelected) sin nada seleccionado muestra de
  nuevo todos los objetos. En el panel Secuencia, un objeto oculto tiene
  un ojo tachado: haga clic en el ojo, o seleccione el objeto y pulse
  [Alt+V](key:HideSelected), para mostrarlo de nuevo. Mientras haya objetos ocultos, el menú
  del objeto (clic derecho) tiene **Mostrar todo**.
- **Ver > Filtro** muestra solo algunos objetos: **Solo estos colores**,
  **Ocultar los demás** y **Mostrar colores** (una lista con una casilla
  para cada color). **Mostrar todo** muestra todo de nuevo.
- **Ver > Mostrar** activa y desactiva las partes de la imagen: los
  contornos de los objetos (**Arte**), las **Puntadas**, el **Aspecto de
  hilo**, los **Saltos**, las **Penetraciones de aguja**, los símbolos de
  **Cortes y colores**, la **Tela de aplique**, los **Vectores** y el
  **Mapa de densidad**.
  Estas opciones se conservan para el próximo inicio.

## Cuadrícula, reglas y guías

- **Ver > Cuadrícula** muestra una cuadrícula. Opciones define el espaciado
  y una línea principal.
- **Ver > Reglas** muestra reglas arriba y a la izquierda. Arrastre desde
  una regla para crear una guía. Cada guía tiene un marcador en su regla:
  arrastre el marcador para mover la guía, y arrástrelo fuera del lienzo
  para eliminar la guía. Con la herramienta Seleccionar también puede
  arrastrar una línea guía y soltarla en una regla para eliminarla. Haga
  clic derecho en una regla (en una pantalla táctil, manténgala pulsada)
  para su menú: **Añadir guía en** ese lugar, **Línea de construcción**,
  **Punto de construcción** y **Quitar guías**.
- Las reglas, la cuadrícula y los campos X e Y cuentan desde el centro del
  bastidor. **Ver > Cero en la selección** mueve este cero a los objetos
  seleccionados, o arrastre desde la esquina donde se unen las reglas hasta
  un lugar del lienzo. Un doble clic en la esquina devuelve el cero. El
  diseño guarda su cero.
- **Ver > Cruz de líneas** muestra dos líneas que pasan por el puntero.
  Al lado están **Ajustar solo en X**, **Ajustar solo en Y** y
  **Desplazar en el borde**.
- Haga doble clic en un marcador (o en una línea guía con la herramienta
  Seleccionar) para escribir el lugar de la guía, desde el centro del
  bastidor.
- Haga clic derecho en un marcador (o en una línea guía o una marca de
  construcción con la herramienta Seleccionar) para ver su menú:
  **Posición…**, **Mover al centro del bastidor**, **Color**,
  **Discontinua** (si no, continua), **Bloqueada** (arrastrar no la
  mueve), **Duplicar** (una copia a un paso de la cuadrícula) y
  **Eliminar**.
- **Ver > Línea de construcción** dibuja una línea de ayuda discontinua
  por dos puntos, en cualquier ángulo (Mayús: pasos de 15°). **Ver >
  Punto de construcción** pone un punto de ayuda. No se bordan.
- **Quitar guías** quita todas las guías, líneas de construcción y puntos
  de construcción.
- **Ajustar a la cuadrícula**, **Ajustar a las guías** y **Ajustar a los
  objetos** hacen que los puntos y los movimientos vayan a la cuadrícula,
  a las guías o a otros objetos. Con **Ajustar a las guías**, los puntos
  también van a las líneas y los puntos de construcción, y a los lugares
  donde cruzan las guías y se cruzan entre sí. Con **Ajustar a los
  objetos**, los puntos van a los nodos, los puntos medios, los centros y
  los bordes de otros objetos.
- **Ver > Medir** mide una distancia y un ángulo. Arrastre.

## Ventanas de comandos

Las ventanas de los comandos (por ejemplo Borde, Desplazamientos, Letras,
Monograma y Tela) se acoplan en una esquina del lienzo, como en los
programas de CAD:

- Una ventana de comando se abre acoplada en la esquina superior izquierda
  del lienzo.
- Arrástrela por su título, o por un lugar vacío de ella. Suéltela cerca
  de una esquina del lienzo: se acopla en esa esquina. Suéltela en otro
  lugar: se queda allí.
- Una ventana acoplada se queda en su esquina cuando el lienzo cambia de
  tamaño, por ejemplo cuando se abre un panel.
- Dos ventanas en una esquina se ponen una debajo de la otra.

## El espacio de trabajo

- **Secuencia** es una columna a la izquierda del lienzo, y **Propiedades
  del objeto** una columna a su derecha. Los otros paneles son iconos en las
  barras estrechas de los bordes izquierdo y derecho de la ventana. Haga
  clic en un icono para abrir su panel sobre el lienzo; haga clic otra vez
  en el icono, o en el lienzo, para cerrarlo. La chincheta de la parte de
  arriba del panel lo deja abierto como una pestaña de la columna de su
  lado, y la × de esa pestaña lo devuelve a su barra. Arrastre el borde
  interior de un panel abierto para hacerlo más ancho. Un clic derecho en
  una barra oculta o muestra los nombres bajo los iconos.
- **Ver > Paneles** abre y cierra cada panel: Propiedades del objeto,
  Estilos, Información del diseño, Cliparts, Secuencia, Hilos, Lista de
  puntadas, Exportaciones y Biblioteca. **Restablecer los paneles** (allí
  y en las Opciones) pone todos los paneles de nuevo en sus lugares y
  abre los cerrados.
- Arrastre la pestaña de un panel para ponerlo en otro lugar, o junto a
  otro panel.
- **Ver > Modo oscuro** cambia entre paneles claros y oscuros.
- **Ver > Opciones** tiene los demás ajustes del espacio de trabajo. Vea
  [Opciones](options).

## El reproductor de puntadas y el cursor de puntadas

Vea [Comprobar un diseño](checking): el reproductor muestra cómo borda la
máquina el diseño, y el cursor de puntadas marca una puntada.

## Pantallas táctiles

El programa funciona con los dedos en una pantalla táctil (una tableta, o
un ordenador con pantalla táctil). Después del primer toque:

- Toque para hacer clic. Mantenga pulsado para el menú de un clic
  derecho.
- Ponga dos dedos en el lienzo para mover la vista, y júntelos o
  sepárelos para hacer zoom. Mientras dos dedos están en el lienzo, las
  herramientas no hacen nada.
- Los tiradores de la selección son más grandes, y el tirador de girar
  está más arriba del cuadro. Un toque toma el punto, el tirador o la
  línea más cercanos al dedo.
- Una barra en la parte de abajo del lienzo tiene las teclas de las
  herramientas de dibujo: **Siguiente** o **Terminar**, **Quitar punto**,
  **Cancelar** y **Hecho**, que vuelve a **Seleccionar**. Después de un
  objeto, la herramienta vuelve a **Seleccionar**; las herramientas de
  línea siguen activas hasta que toque **Hecho**. En el modo de boceto la
  barra tiene **Longitud** y **Añadir cota** para la herramienta Cota, y
  **Hecho** y **Cancelar** mientras una línea o un spline tiene puntos.
- La línea entre dos paneles es más ancha para un dedo. El botón del
  borde derecho del lienzo (también con un ratón) oculta los paneles
  laterales y los muestra de nuevo.
- En una ventana más estrecha que 700 puntos y más alta que ancha, los
  paneles laterales están bajo el lienzo. Deslice la fila de las
  pestañas de la cinta para ver las otras pestañas.
