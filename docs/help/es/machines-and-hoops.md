---
id: machines-and-hoops
title: Máquinas y bastidores
group: production
keywords: máquina, topaz, husqvarna, brother, tajima, varias agujas, agujas, aguja, secuencia de agujas, cambio de hilo, plan de agujas, formato, velocidad, tiempo de bordado, tiempo de cambio de color, tiempo de corte, cortes dst, saltos para un corte, bastidor, marco, campo, margen, mis bastidores, bastidor propio, bastidor automático, girar bastidor, girar diseño, ángulo del bastidor, opciones de bastidor, colocación, centrado automático, punto de inicio, punto final, plantilla del bastidor, imprimir, varias posiciones, biblioteca de máquinas, brother, baby lock, janome, elna, pfaff, singer, bernina, genérica, mis máquinas, añadir mi máquina, exportar máquina, importar máquina
---
# Máquinas y bastidores

## La máquina

La lista **Máquina** (Bastidor > Máquina y bastidor) define la máquina del
diseño. La máquina define:

- el formato de archivo de Exportar y Enviar a USB (por ejemplo VP3 para la
  Husqvarna Viking Designer Topaz 20, PES para Brother, DST para la mayoría
  de las máquinas de varias agujas);
- la puntada más larga, y los bastidores de la máquina;
- la velocidad y los tiempos para el tiempo de bordado.

El primer inicio le pregunta por su máquina y su bastidor. Los diseños
nuevos del inicio los usan; hasta que elija una, usan la máquina genérica
con un bastidor de 130 × 180 mm. La máquina o el bastidor que elija en
este panel se conservan también para el próximo inicio. Si elige una
máquina y el bastidor del diseño no es para ella, el bastidor cambia al
bastidor más pequeño de la máquina en el que cabe el diseño (un marco de
gorras a un marco de gorras); un mensaje junto al lienzo dice cuál.

Para encontrar una máquina, escriba una parte de su marca o de su nombre
en el campo **Buscar** arriba de la lista, por ejemplo PE800 o Tajima.
Sin texto de búsqueda, la lista muestra primero **Sus máquinas**: la
máquina genérica, la máquina del primer inicio, las máquinas que eligió
por última vez y sus propias máquinas. En **Todas las máquinas**, cada
marca tiene una sección con sus modelos. La información de una máquina
da sus formatos de archivo, su bastidor más grande y sus agujas:
compárelos con el manual de su máquina. El primer inicio pregunta
primero por la marca y después por el modelo.

**Ajustes de la máquina** (Bastidor > Máquina y bastidor) tiene:

- **Velocidad** (puntadas por minuto), y el tiempo de un **Cambio de
  color**, un **Corte** y una **Parada**. La información del diseño y la
  hoja de trabajo los usan para el tiempo de bordado.
- **Cortes en archivos DST y TAP**: estos formatos no tienen código de
  corte, por eso unos pocos saltos cortos le dicen a la máquina que corte
  el hilo. Cambie **Saltos para un corte** y **Longitud de cada salto**
  solo si su máquina no corta, o corta demasiadas veces.
- **Archivos de máquina** (cerrado al principio): lo que tienen los archivos
  de esta máquina. Cámbielo solo si su máquina lo necesita:
  - **Al inicio**: una parada antes de la primera puntada, **Saltos vacíos**
    (algunas máquinas los usan como orden) y **Puntadas vacías** (más
    penetraciones en el primer agujero).
  - **Al final**: **Saltos vacíos**, una parada antes del código de fin y,
    para DST, el byte 1A después del código de fin.
  - **Sin cortes de hilo**: para una máquina sin cortahilos. Usted corta los
    hilos a mano. **Pero un corte al final** conserva el último.
  - **Parada en el cambio de color** (TBF y U01): una parada en lugar del
    código que cambia la aguja.
  - **Sin códigos de lento y rápido** (U01).
  - **Puntada más corta**: el programa omite las más cortas en una línea. Las
    puntadas de remate reciben esta longitud. El satén estrecho y las líneas
    de corte conservan sus puntadas; la información del diseño le dice cuántas
    son más cortas.

  Las puntadas del lienzo, el tiempo, las hojas y todos los archivos los
  siguen. La ventana no muestra lo que el formato de la máquina no puede
  contener, y lo dice en su última línea: por ejemplo, la máquina de un
  archivo PES corta en cada salto.
- **Cabezales**, **Enmarcar una pieza**, **Cambio de bastidores** y
  **Enmarcar las siguientes piezas mientras la máquina borda**: para el
  tiempo de producción de un pedido. Vea [Pedidos, presupuestos y tiempos de
  producción](quotes).

![El grupo Máquina y bastidor](to-machine-machine-hoop)

## La biblioteca de máquinas y sus propias máquinas

La lista **Máquina** tiene máquinas de Brother, Baby Lock, Janome, Elna,
Husqvarna Viking, Pfaff, Singer, Bernina y bernette, y máquinas de varias
agujas. Cada una tiene su formato de archivo, su campo de bordado más
grande y los tamaños de bastidor estándar que caben en él, de los datos
públicos del fabricante. Algunos valores no están confirmados (por
ejemplo la velocidad, o el lado de un bastidor en la máquina): consulte
el manual de su máquina, y use **Girar diseño** si su máquina sujeta el
bastidor al revés.

Cuando su máquina no está en la lista, use una máquina **genérica** de su
formato de archivo (PES, JEF, VP3, EXP o DST), o añada su propia máquina:

1. Haga clic en **Bastidor > Mis máquinas** y después en **Añadir mi
   máquina…** (el primer inicio también tiene este botón).
2. Escriba el nombre y la marca. Seleccione los **Formatos de archivo**
   que lee la máquina y el **Formato para archivos nuevos**.
3. Ajuste las **Agujas**, la **Velocidad** y la **Puntada más larga**, y
   seleccione los bastidores. Un bastidor que no está en la lista:
   añádalo primero en **Bastidor > Mis bastidores**.
4. Haga clic en **Guardar**. La máquina ya está en la lista **Máquina**.

**Exportar…** escribe la máquina (con sus propios bastidores que usa) en
un archivo. **Importar…** añade las máquinas de un archivo así, por
ejemplo de una amiga con la misma máquina.

**Copiar una máquina de la biblioteca…** (Bastidor > Mis máquinas) empieza
su propia máquina con una máquina de la biblioteca: sus formatos,
bastidores, agujas y velocidad. Cambie lo que sea diferente en su
máquina y haga clic en **Guardar**.

## Agujas de una máquina de varias agujas

Una máquina de varias agujas tiene un hilo en cada aguja y va sola a la
aguja del color siguiente. **Agujas** (Bastidor > Máquina y bastidor)
muestra:

- **Agujas de la máquina**: el número de agujas. Lo define el perfil
  de la máquina; cámbielo si su máquina tiene otro número. **Restablecer**
  usa de nuevo el número del perfil. Una máquina de una aguja no tiene plan
  de agujas.
- **Colores en orden de bordado**: la aguja de cada color. **Auto** deja un
  hilo en la aguja que lo tiene (un color que se borda dos veces usa una
  aguja) y pone un hilo nuevo en una aguja libre. Seleccione un número de
  aguja para dar al hilo su propia aguja; deshacer lo devuelve.
- **Agujas al inicio**: el hilo que debe tener cada aguja antes de empezar,
  y el hilo que hay ahora en la máquina. **poner** muestra los hilos que
  hay que cambiar.
- **Secuencia de agujas**: la aguja de cada color en el orden de bordado.
  Escríbala en la máquina para los archivos DST, TAP y EXP; los archivos
  TBF y U01 tienen las agujas. En los archivos DST, TAP y EXP una parada tiene
  el código de un cambio de color, así que también tiene una entrada: escriba
  otra vez su aguja.
- **Dejar estos hilos en la máquina**: después de bordar el diseño, sus
  hilos están en las agujas. El diseño siguiente los usa donde puede, así
  cambia menos hilos. **Borrar los hilos de la máquina** los olvida.

Si el diseño tiene más hilos que agujas la máquina, una aguja recibe un
hilo nuevo durante el diseño: un **cambio de hilo** (*). Los archivos TBF
y U01 detienen allí la máquina, la hoja de trabajo dice qué hilo va en qué
aguja, y el tiempo de bordado cuenta una parada. La información del diseño
muestra una advertencia.

La hoja de trabajo de producción tiene una columna **Aguja**, las
**Agujas al inicio**, la secuencia de agujas y los cambios de hilo. Un
archivo TBF o U01 abierto conserva sus agujas.

![La ventana Agujas](multi-needle-needles)

## El bastidor

La lista **Bastidor** define el bastidor. El lienzo muestra el campo del
bastidor (adonde puede ir la aguja) y el margen de seguridad.

- **Mis bastidores** van primero en la lista, después los bastidores de
  la máquina y después los otros bastidores. Un bastidor que la máquina no
  puede usar muestra una advertencia.
- **Campo abierto** no tiene bastidor.
- **Bastidor automático** selecciona el bastidor más pequeño en el que cabe
  el diseño, de Mis bastidores (si no, de los bastidores de la máquina). El
  diseño gira 90° si así cabe en un bastidor más pequeño.
- **Mostrar bastidor** muestra u oculta el bastidor en el lienzo.
- El **margen de seguridad del bastidor** (Opciones) es una distancia
  dentro del campo. Las puntadas fuera del margen reciben una advertencia
  en la información del diseño; las puntadas fuera del campo son un error.

La parte superior del lienzo es la parte trasera de la máquina, y el ancho
del bastidor va de izquierda a derecha en la máquina.

## Girar el diseño o el bastidor

- **Girar diseño** gira todo el diseño 90° en sentido horario dentro del
  bastidor.
- **Girar bastidor a la izquierda** y **Girar bastidor a la derecha** giran
  el bastidor 15°. El diseño gira con el bastidor y conserva su posición
  en él, así que el archivo de máquina no cambia. La imagen detrás del
  diseño no gira.
- **Opciones de bastidor > Ángulo del bastidor** define el ángulo como un
  número. Desactive **Girar el diseño con el bastidor** para girar solo
  el bastidor, para que quepa un diseño inclinado: entonces el archivo de
  máquina gira de vuelta las puntadas, así el diseño se borda como lo ve.

## Mis bastidores

**Bastidor > Mis bastidores** lista los bastidores. Marque **Lo tengo** en
los bastidores que tiene: Bastidor automático y la lista de bastidores los
usan primero.

**Bastidor nuevo…** añade un bastidor propio: el **Nombre**, la **Forma**
(rectángulo, rectángulo redondeado, óvalo o círculo), el **Ancho** y la
**Altura** del campo, y el **Radio de esquina**. El tamaño es el campo que
se puede bordar, no el marco. Un bastidor de varias posiciones tiene
**posiciones**: el centro de cada posición a partir del centro del
bastidor. **Media vuelta** es para un bastidor que en esa posición va en
la máquina girado media vuelta. **Añadir posición girada** crea el segundo
lado de ese bastidor a partir del primero. **Editar** y **Eliminar**
cambian sus bastidores.

## Opciones de bastidor

**Bastidor > Opciones de bastidor** tiene:

- **Colocación**: **Manual** (el bastidor se queda donde usted lo pone) o
  **Centrado automático** (el centro del bastidor sigue el centro del
  diseño).
- **Mostrar el bastidor**, y el **Ángulo del bastidor**.
- **Inicio y fin automáticos**: la aguja va al punto de inicio antes de la
  primera puntada, y al punto final después del último corte. Elija el
  centro del bastidor, un lugar del cuadro del diseño (por ejemplo **Arriba
  a la izquierda**) o **Desactivado**. Allí no se borda ninguna puntada.
  Los archivos VP3 no tienen saltos, así que allí el punto de inicio solo
  define dónde empieza el primer objeto.

## La plantilla del bastidor

**Bastidor > Plantilla del bastidor** guarda el campo del bastidor a tamaño
real como PDF, con las líneas de centro y el diseño. Imprímala al 100 % y
póngala sobre la tela, para poner el diseño en el lugar correcto. Un
bastidor grande se imprime en más hojas.

## Diseños más grandes que el bastidor

Vea [Diseños más grandes que el bastidor](hooping).
