---
id: artwork
title: Gráficos vectoriales y formas
group: design
keywords: líneas paralelas, posición del borde, dentro, fuera, centrado, vector, arte, gráfico, svg, pdf, ai, emf, wmf, eps, dxf, plt, hpgl, cgm, svgz, degradado, degradado recto, degradado redondo, importar, dibujar arte, convertir, a relleno, a satén, a contorno, a vector, reconocer contornos, formas, soldar, intersecar, excluir, combinar, frente menos fondo, fondo menos frente, aplanar, dividir, quitar superposiciones, desvincular, vinculado, conservar originales, superposición, trazado de borde, desplazamientos, contornos, añadir borde, exportar contornos, plóter, línea central
---
# Gráficos vectoriales y formas

Los gráficos vectoriales son formas sin puntadas. Se ven en el lienzo,
pero no bordan nada, y los archivos de máquina los dejan fuera. Los usa
como guía, o los convierte en bordado.

## Importar arte

Haga clic en **Arte > Importar > Importar** y elija un archivo: SVG, SVGZ,
PDF, AI, EPS, PostScript, DXF, PLT (HPGL), CGM, EMF o WMF. El programa pregunta qué quiere hacer con él:

- **Objetos de bordado**: los trazados pasan a ser rellenos y líneas con
  puntadas al momento.
- **Arte sin puntadas**: los trazados pasan a ser gráficos vectoriales.
  Conviértalos después.
- **Solo líneas**: el contorno de cada forma y cada trazo pasa a ser una
  línea de puntada recta.
- Con un dibujo DXF, **Un boceto** crea un [boceto](sketch) con cotas.
- Con un archivo de máquina, **Añadirlo a este diseño** añade sus puntadas
  como objetos de puntadas, y **Abrirlo como diseño** lo abre en su propia
  pestaña.

El programa lee por sí mismo los archivos EPS y PostScript, también los
archivos AI del tipo antiguo (antes de que los archivos AI tuvieran un PDF
dentro): no hace falta otro programa. El texto y las imágenes de estos
archivos no se importan: convierta el texto en contornos antes de guardar
el archivo. Un archivo CDR no tiene una descripción pública, por eso el
programa no puede leerlo: en el programa que creó el archivo, guárdelo
como SVG, PDF o EPS.

Un archivo DXF y un archivo PLT tienen líneas y no áreas. Las líneas que se
tocan en sus extremos pasan a ser una forma. El tamaño viene de la unidad del
dibujo; si el archivo no dice su unidad, un mensaje le dice qué tamaño usó el
programa. El texto de estos archivos no se importa.

También puede arrastrar un archivo SVG o PDF a la ventana. Un archivo
SVG de Ink/Stitch se abre como un diseño nuevo con sus ajustes (vea
[Formatos de archivo](file-formats)).

## Dibujar arte

Active **Arte > Dibujar arte**. Las herramientas de dibujo (Forma rellena,
Línea, A mano alzada, Rectángulo, Elipse, Estrella) crean entonces
gráficos vectoriales en lugar de objetos de bordado. Desactívelo para
dibujar bordado de nuevo.

En las propiedades del objeto, un vector tiene un **Relleno** y un
**Contorno**. El relleno puede ser **Sólido**, **Recto** (un degradado a lo
largo de una línea) o **Redondo** (un degradado del centro al borde). En un
degradado:

- Cada color tiene un lugar del 0 % al 100 %. **Añadir un color** pone uno
  más en el hueco más ancho, y × quita uno. Un degradado tiene 16 colores
  como máximo.
- **Ángulo** es la dirección de un degradado recto. **Invertir** da la vuelta
  a los colores. **Ajustar a la forma** pone el degradado otra vez sobre toda
  la forma.

**Vectores** muestra u oculta el arte. **Atenuar vectores** lo muestra
pálido, para que las puntadas destaquen.

## Convertir

Seleccione vectores, y después:

- **A relleno**: cada forma cerrada pasa a ser un relleno, con sus
  agujeros.
- **A satén**: cada forma cerrada pasa a ser un satén. Una forma larga
  recibe una columna giratoria por su centro, y el anillo de una O recibe
  una columna en anillo. Una forma de varios trazos (una cinta con un
  lazo, un trazo con un gancho) recibe una columna para cada trazo, en un
  orden con pocos cortes. Las demás formas reciben un relleno con el tipo
  de puntada satén. Ninguna puntada sale de la forma ni pasa sobre otra
  parte de ella. Una línea pasa a ser una columna de satén a lo largo de
  ella. Cuando tarda más de un momento, una ventana muestra el progreso,
  con un botón **Parada** que deja los objetos como están.
- **A contorno**: todos los trazados pasan a ser una línea de puntada
  recta.

**A relleno** con un degradado recto crea un relleno para cada color, en un
grupo; de más de 6 colores, toma los 6 que más se notan. Las filas de cada relleno están más juntas donde su color es fuerte y
más abiertas donde pasa al color siguiente, así los hilos se mezclan. Un
degradado redondo pasa a ser un relleno de su color medio, y también con A
satén y A contorno; un mensaje se lo dice.

Los tres comandos también crean de nuevo un relleno, una columna de satén
o una línea a partir de su forma, como otro tipo. El objeto nuevo recibe
el hilo y el lugar en el orden de bordado del objeto anterior, y los
ajustes actuales de su tipo:

- **A satén** con rellenos: cada relleno pasa a ser una columna de satén,
  como una forma cerrada. Un anillo pasa a ser una columna en anillo, con
  sus puntadas a través del anillo de borde a borde. Un relleno que
  ninguna columna de satén cose bien se queda como está. El tipo de puntada satén
  de un relleno borda todas sus puntadas en un solo ángulo: en
  Propiedades del objeto, un relleno con ese tipo también tiene un botón
  **A satén**.
- **A relleno** con columnas de satén y líneas: un relleno de la forma.
- **A contorno** con rellenos y columnas de satén: una línea de puntada
  recta alrededor de la forma.

Otros comandos del panel:

- **A vector**: los objetos de bordado seleccionados pasan a ser gráficos
  vectoriales (sus contornos, sin puntadas).
- **A línea central**: cada columna de satén, y cada línea que se borda como
  columna, pasa a ser una línea de puntada recta a lo largo de su centro.
- **Reconocer objetos**: los objetos de puntadas de un archivo de máquina
  pasan a ser objetos de puntada recta, columnas de satén y rellenos, con
  los ajustes que muestran sus puntadas (espaciado, ángulo, largo de
  puntada, base). Una ventana muestra las puntadas del archivo y los
  objetos uno al lado del otro, con el número de puntadas. Cada puntada
  tiene el color del tipo de objeto en que se convierte (azul puntada
  recta, naranja satén, verde relleno, gris puntadas), así ve las zonas
  del archivo antes de aceptar. El rojo marca los lugares donde los dos
  son diferentes. En la lista, desmarque la casilla de un objeto para
  mantener sus puntadas como están. **Crear objetos** hace el cambio; un
  deshacer lo quita. El menú contextual de un objeto de puntadas también
  tiene este comando. Abra **Límites** para definir dónde acaba un satén,
  un relleno o una línea: el satén más ancho (uno más ancho se convierte
  en relleno), la puntada más larga, la separación y el ángulo de las
  filas de relleno, la línea más corta y el mínimo de puntadas de un
  objeto. La imagen, la lista y los números siguen cada cambio. **Valores
  estándar** los devuelve. El programa guarda sus límites. Para hacerlo
  cada vez que abre un archivo de
  máquina, active **Reconocer objetos al abrir un archivo** en las
  opciones. Con **Contornos…**, abra los contornos del mismo diseño (un
  archivo vectorial que guardó el otro programa). Los contornos se colocan
  sobre las puntadas según sus tamaños; si no coinciden, haga clic en
  **Alinear por dos puntos** y luego en un punto de los contornos y en el
  mismo punto de las puntadas, dos veces. Cada contorno toma el tipo y los
  ajustes de las puntadas que hay dentro, así los objetos tienen las
  formas del diseño.
- **Reconocer contornos**: los objetos de puntadas (de un archivo de
  máquina o de una puntada fotográfica) pasan a ser rellenos del área que
  cubren sus puntadas, para que pueda escalarlos y conserven su densidad.
- **Letras desde formas**: las formas seleccionadas de un texto pasan a
  ser letras (vea [Letras desde formas](lettering-from-shapes)).

![El logotipo en puntadas](vector-stitches)

## Formas

Las operaciones de forma crean formas nuevas a partir de dos o más formas
seleccionadas (vectores, rellenos, apliques y otros objetos con área). La
forma del frente es la que se borda al final.

| Comando | Resultado |
|---|---|
| Soldar | Una forma con todas las formas seleccionadas. |
| Intersecar | Solo el área que cubren todas las formas seleccionadas. |
| Excluir | Las áreas que las formas no comparten. |
| Combinar | Un objeto con los vectores seleccionados, o con los objetos de aplique seleccionados. |
| Frente menos fondo | La forma del frente, con las demás recortadas de ella. |
| Fondo menos frente | La forma del fondo, con las demás recortadas de ella. |
| Aplanar | Cada forma sin las partes que ocultan las formas que tiene delante, para que nada se borde dos veces. |
| Dividir | Las formas cortadas en piezas donde se superponen; cada superposición va a la forma del frente. |
| Quitar superposiciones | Las formas seleccionadas recortadas de los objetos que tienen debajo. |

Las opciones del panel:

- **Conservar originales**: los objetos seleccionados se quedan; el
  resultado va después de ellos.
- **Mantener vinculado**: Aplanar, Dividir y Quitar superposiciones
  vuelven a cortar cuando sus objetos se mueven, y cuando un objeto que
  corta cambia de forma (por ejemplo con Remodelar). **Desvincular**
  termina los vínculos de la selección; los objetos se quedan como están.
- **Superposición**: cuánto entra una pieza cortada bajo la forma que la
  cortó, para que no se vea tela entre las piezas. Quitar superposiciones
  y la cuchilla también la usan.

Las letras siguen siendo letras en Aplanar y Quitar superposiciones. Las
letras de delante recortan los objetos que tienen debajo con sus letras.
Las letras debajo de otros objetos reciben un recorte: sus puntadas dejan
fuera el área de los objetos de delante, y el texto, la fuente y las
letras se pueden seguir cambiando. Los otros comandos de Formas no usan
letras.

## Borde vinculado

**Vinculado**, en la ventana **Arte > Bordes y desplazamientos > Borde**,
añade un borde alrededor de los objetos seleccionados, un hueco alrededor
de ellos, o ambos, recortados de los objetos que tienen debajo. En el
hueco se ve la tela.

- **Ancho del borde**, la **Puntada** (un tipo de columna, una recta o una
  recta triple) y el **Hilo**.
- **Posición del borde**: dónde se sitúa el borde respecto al filo de los
  objetos. **Fuera de la línea**: el borde rodea los objetos y cubre solo
  un poco de su filo (una columna pasa 0,4 mm sobre él, para que no se vea
  tela). **Centrado en la línea**: el centro del borde está en el filo.
  **Dentro de la línea**: el borde cubre el filo de los objetos, y el
  diseño no se hace más grande.
- **Orden de bordado**: **Objetos, luego borde** o **Borde, luego
  objetos**.
- **Ancho del hueco**: el espacio alrededor del borde (o alrededor de los
  objetos, sin borde) donde se ve la tela.

Un borde de columna mantiene su ancho en todo el contorno. Sus filos
quedan a la misma distancia del filo de los objetos, también en escalones
pequeños y curvas cerradas (el filo de una forma trazada desde una
imagen). Las puntadas empiezan a girar a cierta distancia antes de una
esquina y giran poco a poco, para que la densidad sea casi la misma
alrededor de la esquina. Una entrante más estrecha que el borde se rellena, y el
filo exterior termina allí en punta.

El borde sigue vinculado: se vuelve a hacer cuando sus objetos se mueven o
cambian de forma (con Remodelar, o con un cambio del boceto de un objeto
hecho de un boceto). Un objeto hecho de un boceto sigue vinculado a su
boceto. Cuando otro objeto queda bajo el borde (lo mueve, cambia su forma
o lo pone antes de los objetos trazados en el orden de bordado), el borde
lo corta enseguida. Un borde que mueve en el orden de bordado se queda
allí. Cambie el borde en la ventana mientras sus objetos están
seleccionados. **Quitar borde** devuelve los objetos cortados. Cuando
borra los objetos trazados, el borde se va y los objetos cortados vuelven.

Los objetos y su borde son un grupo, así un clic los selecciona todos.
Para cambiar las puntadas de uno de ellos (por ejemplo el tipo de
relleno), haga doble clic en él, o haga clic en su botón bajo **Objetos
del grupo** en el panel Propiedades. Separar y Unir no funcionan con
objetos vinculados: use primero **Arte > Desvincular**.

## Desplazamientos

**Arte > Desplazamientos** añade contornos a una distancia alrededor de
los objetos seleccionados (**Fuera**) o dentro de ellos (**Dentro**):

- **Distancia** del primer contorno, el número de **Contornos** y el
  **Espaciado** entre ellos.
- **Esquinas**: **Redondo**, **Agudo** o **Cortar**.
- **Crear**: una **Línea**, un **Vector** o un **Borde** de satén de un
  ancho.
- **Posición del borde** (para un borde): **Fuera de la línea** (lejos del
  centro de los objetos, para que un borde a distancia 0 no los cubra),
  **Centrado en la línea**, o **Dentro de la línea** (hacia el centro de
  los objetos). Fuera y dentro no cambian para los contornos dentro de los
  objetos.

Para poner un borde alrededor de los objetos, use **Digitalizar > Borde**:
un borde simple, un borde decorativo o un borde vinculado. Vea [Dibujar
objetos](digitizing).

Con más objetos, **Objetos** dice cómo van juntos sus contornos: **Juntos**
hace un contorno alrededor de los objetos que se tocan, **Separados** uno para
cada objeto en su propio hilo, y **Recortados** termina el contorno de un
objeto en el contorno de un objeto que está encima.

**Junto a líneas** añade líneas abiertas al lado de las líneas seleccionadas,
a la izquierda, a la derecha o en ambos lados, en la dirección de la línea.
Terminan donde termina la línea. Donde una línea gira más cerrado que la
distancia, la línea nueva corta la esquina. El lienzo muestra todas las líneas
antes de añadirlas.

## Exportar contornos

**Producción > Exportar contornos** escribe las formas de los objetos a tamaño
real, para programas vectoriales y cortadoras. Usted elige el tipo de archivo:
SVG, PDF, EPS, DXF o EMF. SVG, PDF y EPS conservan los degradados. EMF tiene el
color medio de un degradado. DXF tiene solo las líneas, con una capa para cada
color. Para las
piezas de aplique, use **Digitalizar > Archivo de plóter**.
